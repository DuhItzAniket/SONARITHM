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
//! range, plus the bend range, plus the depths of its vibrato LFO, modulation LFO
//! and modulation envelope, through its scale tuning, tunings and root key, times the
//! sample's rate over the lowest output rate SONARITHM plays `SoundFont`s at,
//! [`MIN_OUTPUT_RATE`]. These mirror rustysynth's `Oscillator::process` and `RegionPair`.
//!
//! **Glides (C04-T11).** A font must be safe at [`BEND_RANGE_SEMITONES`] to load at all. A
//! glide bends further, so the check also finds how far every region can bend safely, up to
//! [`MAX_GLIDE_BEND_SEMITONES`]. The voices never set a wider range than that.

use rustysynth::{LoopMode, SoundFont};
use sonarithm_core::math;

use crate::mpe::{BEND_RANGE_SEMITONES, MAX_GLIDE_BEND_SEMITONES, VELOCITY, bend_range_coarse};

/// The lowest output rate `SoundFont` voices play at; below it the voices are silent,
/// because the region check's step bound assumes at least this rate. 22.05 kHz is half the
/// CD rate and below every rate the app and exports use (48 kHz by default).
pub const MIN_OUTPUT_RATE: u32 = 22_050;

/// The largest per-sample step accepted, in samples: far below where the reader's 40-bit
/// integer position (a 64-bit fixed-point number with 24 fraction bits) could overflow in
/// a long render, and above any real instrument's (a 192 kHz sample at the top key).
const MAX_STEP: f64 = 1_048_576.0;

/// The sustain level, in decibels below the peak, at which rustysynth drops a held voice (its
/// `NON_AUDIBLE`, a gain of 0.001).
const DROPPED_DB: f32 = 60.0;

/// What the check learned about a preset that can be played safely.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Playable {
    /// The widest bend range, in whole semitones each way, at which every region still reads
    /// inside its data: from [`BEND_RANGE_SEMITONES`] to [`MAX_GLIDE_BEND_SEMITONES`].
    pub(crate) bend: i32,
    /// Whether a held note goes on sounding until it is released: on every key the preset
    /// plays, at least one region loops and does not decay to where rustysynth drops it.
    pub(crate) holds: bool,
}

/// Which keys sound, and on which of them something holds.
struct Keys {
    sounding: [bool; 128],
    holding: [bool; 128],
}

impl Keys {
    /// Adds a pair of regions, `looping` or not. The volume envelope's sustain adds up over
    /// the two, as in rustysynth's region pair.
    fn add(
        &mut self,
        preset: &rustysynth::PresetRegion,
        region: &rustysynth::InstrumentRegion,
        looping: bool,
    ) {
        let sustain = preset.get_sustain_volume_envelope() + region.get_sustain_volume_envelope();
        let holds = looping && sustain < DROPPED_DB;
        for ((key, sounding), holding) in (0..)
            .zip(self.sounding.iter_mut())
            .zip(self.holding.iter_mut())
        {
            if preset.contains(key, VELOCITY) && region.contains(key, VELOCITY) {
                *sounding = true;
                *holding |= holds;
            }
        }
    }

    /// Whether every key that sounds holds.
    fn hold(&self) -> bool {
        self.sounding
            .iter()
            .zip(&self.holding)
            .all(|(sounding, holding)| *holding || !*sounding)
    }
}

/// Checks every region that the preset at `bank` and `program` can play.
///
/// # Errors
///
/// Why a region cannot be played safely, for `SNR-ENG-521`.
pub(crate) fn check(font: &SoundFont, bank: i32, program: i32) -> Result<Playable, String> {
    let mut bend = MAX_GLIDE_BEND_SEMITONES;
    let mut keys = Keys {
        sounding: [false; 128],
        holding: [false; 128],
    };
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
                let step_at =
                    |bend: f64| largest_step(preset_region, region, header.get_sample_rate(), bend);
                let step = step_at(BEND_RANGE_SEMITONES);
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
                keys.add(preset_region, region, looping);
                if !looping {
                    bend = widest(bend, |bend| step_at(bend) <= MAX_STEP);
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
                bend = widest(bend, |bend| {
                    let step = step_at(bend);
                    step <= MAX_STEP && loop_length >= step + 1.0
                });
            }
        }
    }
    Ok(Playable {
        bend,
        holds: keys.hold(),
    })
}

/// The widest whole-semitone range from `most` down that is `safe`. The step only grows with
/// the range, so the narrower ones are safe too. Never under [`BEND_RANGE_SEMITONES`], which
/// the caller has checked.
fn widest(most: i32, safe: impl Fn(f64) -> bool) -> i32 {
    let least = bend_range_coarse();
    let mut bend = most;
    while bend > least && !safe(f64::from(bend)) {
        bend -= 1;
    }
    bend
}

/// The largest per-sample step of a region's oscillator, in samples, on a channel whose bend
/// range is `bend` semitones each way.
fn largest_step(
    preset: &rustysynth::PresetRegion,
    region: &rustysynth::InstrumentRegion,
    sample_rate: i32,
    bend: f64,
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
    let reach = bend + depth;
    // The pitch change is linear in the pitch, so its maximum is at one end of the range.
    let change = (scale * (top + reach - root)).max(scale * (bottom - reach - root)) + tune;
    let ratio = f64::from(sample_rate) / f64::from(MIN_OUTPUT_RATE);
    ratio * math::exp2(change / 12.0)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::sf2::{LOOPS, sine_sf2, sine_sf2_with};

    fn playable(bytes: &[u8]) -> Result<Playable, String> {
        check(&SoundFont::new(&mut Cursor::new(bytes)).unwrap(), 0, 0)
    }

    /// The fixture with a loop of `frames` samples.
    fn with_loop_of(frames: u32) -> Vec<u8> {
        let mut bytes = sine_sf2(48_000, 440.0, 11);
        let at = bytes.windows(4).position(|w| w == b"shdr").unwrap() + 8;
        bytes[at + 28..at + 32].copy_from_slice(&100_u32.to_le_bytes());
        bytes[at + 32..at + 36].copy_from_slice(&(100 + frames).to_le_bytes());
        bytes
    }

    /// F-284, C04-T11: how far a glide may bend follows from the shortest loop. At the top
    /// key the fixture steps 2^(58/12) samples times 48 000 / 22 050, or 62.1; a loop must be
    /// one sample longer than the step at the end of the bend.
    #[test]
    fn f_284_the_safe_bend_follows_from_the_loop_length() {
        assert_eq!(playable(&with_loop_of(950)).unwrap().bend, 47);
        assert_eq!(playable(&sine_sf2(48_000, 440.0, 11)).unwrap().bend, 48);
        assert_eq!(playable(&sine_sf2(48_000, 440.0, 1)).unwrap().bend, 9);
        assert_eq!(playable(&with_loop_of(71)).unwrap().bend, 2);
        assert!(playable(&with_loop_of(70)).is_err(), "unsafe for notes too");
        // Without a loop only the reader's own limit counts.
        let once = sine_sf2_with(48_000, 440.0, 1, &[]);
        assert_eq!(playable(&once).unwrap().bend, 48);
    }

    /// C04-T11: what holds is a loop whose sustain level stays above where rustysynth drops
    /// the voice.
    #[test]
    fn c04_t11_a_preset_holds_when_it_loops_and_sustains() {
        let holds = |generators: &[(u16, i16)]| {
            playable(&sine_sf2_with(48_000, 440.0, 11, generators))
                .unwrap()
                .holds
        };
        assert!(holds(&[LOOPS]));
        assert!(holds(&[(54, 3)]), "it loops until the release");
        assert!(!holds(&[]), "the sample plays once");
        // sustainVolEnv (37), in centibels below the peak.
        assert!(holds(&[LOOPS, (37, 200)]));
        assert!(!holds(&[LOOPS, (37, 600)]), "as low as rustysynth goes");
        assert!(!holds(&[LOOPS, (37, 1_000)]), "a piano-like preset");
    }
}
