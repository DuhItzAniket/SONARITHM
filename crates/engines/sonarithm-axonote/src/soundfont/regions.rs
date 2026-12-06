// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The play-safety check of a parsed `SoundFont` (C04-T04): every region the chosen preset
//! can play must keep rustysynth 1.3.8's oscillator inside the sample data, or the audio
//! thread would panic on an out-of-bounds read. Found by the `sf2_prepare` fuzz target
//! (F-284): rustysynth checks no region's sample and loop points against the data, and its
//! looping reader steps back by one loop length at most per sample.
//!
//! For each preset region and each instrument region it reaches, with `len` the number of
//! sample frames, the check requires:
//!
//! - `0 ≤ start < end ≤ len − 1`: the reader interpolates `data[i]` and `data[i + 1]` for
//!   every `i < end`;
//! - for a looping region (rustysynth loops only when `start_loop < end_loop`): `0 ≤
//!   start_loop < end_loop ≤ end` (so the loop lies inside the sample) and `start <
//!   end_loop`, so the first wrap lands inside the loop; and a loop longer than the largest
//!   step the reader can take per sample plus one, so one wrap per sample always suffices.
//!
//! Keys need no clamping for safety: rustysynth starts only the regions whose key range
//! contains the key played, and the bound uses each region's own range.
//!
//! The largest step is the region's pitch ratio at its highest pitch: the top of its key
//! range, plus [`BEND_RANGE_SEMITONES`], plus the depths of its vibrato LFO, modulation LFO
//! and modulation envelope, through its scale tuning, tunings and root key, times the
//! sample's rate over the lowest output rate SONARITHM plays `SoundFont`s at,
//! [`MIN_OUTPUT_RATE`]. These mirror rustysynth's `Oscillator::process` and `RegionPair`.

use rustysynth::{LoopMode, SoundFont};
use sonarithm_core::math;

use super::voices::BEND_RANGE_SEMITONES;

/// The lowest output rate `SoundFont` voices play at; below it the voices are silent,
/// because the region check's step bound assumes at least this rate. 22.05 kHz is half the
/// CD rate and below every rate the app and exports use (48 kHz by default).
pub const MIN_OUTPUT_RATE: u32 = 22_050;

/// The largest per-sample step accepted, in samples: far below where the reader's 40-bit
/// integer position (a 64-bit fixed-point number with 24 fraction bits) could overflow in
/// a long render, and above any real instrument's (a 192 kHz sample at the top key).
const MAX_STEP: f64 = 1_048_576.0;

/// Why a region cannot be played safely, for `SNR-ENG-521`.
pub(crate) fn check(font: &SoundFont, bank: i32, program: i32) -> Result<(), String> {
    let len = i64::try_from(font.get_wave_data().len()).unwrap_or(i64::MAX);
    let headers = font.get_sample_headers();
    let instruments = font.get_instruments();
    let presets = font
        .get_presets()
        .iter()
        .filter(|preset| preset.get_bank_number() == bank && preset.get_patch_number() == program);
    for preset in presets {
        for preset_region in preset.get_regions() {
            let Some(instrument) = instruments.get(preset_region.get_instrument_id()) else {
                return Err("a preset zone names an instrument that does not exist".to_owned());
            };
            for (index, region) in instrument.get_regions().iter().enumerate() {
                let Some(header) = headers.get(region.get_sample_id()) else {
                    return Err(format!(
                        "zone {index} of instrument `{}` names a sample that does not exist",
                        instrument.get_name()
                    ));
                };
                let place = || format!("zone {index} of instrument `{}`", instrument.get_name());
                // rustysynth reads the rate as i32: a stored rate of 2^31 or more is negative,
                // and a negative step would walk the reader below the data (maint review).
                if header.get_sample_rate() <= 0 {
                    return Err(format!(
                        "{}'s sample has no valid sample rate ({})",
                        place(),
                        header.get_sample_rate()
                    ));
                }
                // Even without a loop the step must stay far from the fixed-point limit, or
                // the reader's position would overflow.
                let step = largest_step(preset_region, region, header.get_sample_rate());
                if !(step.is_finite() && step <= MAX_STEP) {
                    return Err(format!(
                        "{}'s highest pitch steps {step:.0} samples at a time, more than the reader handles",
                        place()
                    ));
                }
                let (start, end) = (
                    i64::from(region.get_sample_start()),
                    i64::from(region.get_sample_end()),
                );
                if !(0 <= start && start < end && end < len) {
                    return Err(format!(
                        "{} reads samples {start} to {end}, outside the file's {len} samples",
                        place()
                    ));
                }
                let (start_loop, end_loop) = (
                    i64::from(region.get_sample_start_loop()),
                    i64::from(region.get_sample_end_loop()),
                );
                let looping =
                    region.get_sample_modes() != LoopMode::NoLoop && start_loop < end_loop;
                if !looping {
                    continue;
                }
                if !(0 <= start_loop && end_loop <= end && start < end_loop) {
                    return Err(format!(
                        "{} loops over samples {start_loop} to {end_loop}, outside its sample data",
                        place()
                    ));
                }
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a loop length below 2^53 frames is exact in f64"
                )]
                let loop_length = (end_loop - start_loop) as f64;
                if loop_length < step + 1.0 {
                    return Err(format!(
                        "{}'s loop is {loop_length} samples long, shorter than the {step:.0}-sample step its highest pitch takes",
                        place()
                    ));
                }
            }
        }
    }
    Ok(())
}

/// The largest per-sample step of a region's oscillator, in samples.
fn largest_step(
    preset: &rustysynth::PresetRegion,
    region: &rustysynth::InstrumentRegion,
    sample_rate: i32,
) -> f64 {
    let cents = |a: i32, b: i32| f64::from(a) + f64::from(b);
    let depth = 0.01
        * (cents(
            preset.get_vibrato_lfo_to_pitch(),
            region.get_vibrato_lfo_to_pitch(),
        )
        .abs()
            + cents(
                preset.get_modulation_lfo_to_pitch(),
                region.get_modulation_lfo_to_pitch(),
            )
            .abs()
            + cents(
                preset.get_modulation_envelope_to_pitch(),
                region.get_modulation_envelope_to_pitch(),
            )
            .abs());
    let top = f64::from(
        preset
            .get_key_range_end()
            .min(region.get_key_range_end())
            .clamp(0, 127),
    );
    let bottom = f64::from(
        preset
            .get_key_range_start()
            .max(region.get_key_range_start())
            .clamp(0, 127),
    );
    let scale = 0.01 * cents(preset.get_scale_tuning(), region.get_scale_tuning());
    // The instrument region's fine tune includes its sample's pitch correction, as
    // rustysynth's region pair does.
    let tune = cents(preset.get_coarse_tune(), region.get_coarse_tune())
        + 0.01 * cents(preset.get_fine_tune(), region.get_fine_tune());
    let root = f64::from(region.get_root_key());
    let reach = BEND_RANGE_SEMITONES + depth;
    // The pitch change is linear in the pitch, so its maximum is at one end of the range.
    let change = (scale * (top + reach - root)).max(scale * (bottom - reach - root)) + tune;
    let ratio = f64::from(sample_rate) / f64::from(MIN_OUTPUT_RATE);
    ratio * math::exp2(change / 12.0)
}
