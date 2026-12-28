// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! MPE-style MIDI encoding shared by the `SoundFont` voices (C04-T04) and live MIDI
//! output (C04-T06): one MIDI channel per sounding note, so each keeps a continuous pitch
//! through its own pitch bend (SDR-10), a fixed velocity (SDR-23), and gain and pan as
//! 14-bit channel volume and pan. Factored out of `soundfont/voices.rs` unchanged, so the
//! `SoundFont` voices' output stays byte-identical.

use sonarithm_core::math;

use crate::soundfont::POLYPHONY;

/// The pitch-bend range set on every channel through RPN 0, in semitones each way. Two is
/// the General MIDI default, so a bend keeps 14-bit resolution (about 0.05 cents per step);
/// a note that moves further is retriggered at its new key.
pub const BEND_RANGE_SEMITONES: f64 = 2.0;

/// The widest pitch-bend range a `SoundFont` glide sets on its channel, in semitones each way
/// (C04-T11). **An engineering limit, not a research value:** it reaches four octaves each way
/// from the glide's first key, and keeps a bend step at 0.6 cents or less. Only the
/// `SoundFont` voices widen the range, and only as far as the font's samples allow
/// (`soundfont/regions.rs`). Live MIDI keeps [`BEND_RANGE_SEMITONES`], because the synthesizer
/// at the other end is unknown.
pub const MAX_GLIDE_BEND_SEMITONES: i32 = 48;

/// The fixed MIDI velocity of every note (SDR-23: loudness follows the note's gain, not
/// velocity layers). TODO(verify): a provisional value; the level match against the
/// built-in presets is checked with the golden case.
pub const VELOCITY: i32 = 100;

/// The MIDI channels notes play on: every channel but 9 (percussion).
pub const CHANNELS: [i32; POLYPHONY] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15];

/// MIDI: control.
pub const CONTROL: i32 = 0xB0;
/// MIDI: program.
pub const PROGRAM: i32 = 0xC0;
/// MIDI: pitch bend.
pub const PITCH_BEND: i32 = 0xE0;
/// MIDI: bank select.
pub const BANK_SELECT: i32 = 0x00;
/// MIDI: data entry.
pub const DATA_ENTRY: i32 = 0x06;
/// MIDI: volume.
pub const VOLUME: i32 = 0x07;
/// MIDI: pan.
pub const PAN: i32 = 0x0A;
/// MIDI: data entry fine.
pub const DATA_ENTRY_FINE: i32 = 0x26;
/// MIDI: volume fine.
pub const VOLUME_FINE: i32 = 0x27;
/// MIDI: pan fine.
pub const PAN_FINE: i32 = 0x2A;
/// MIDI: rpn fine.
pub const RPN_FINE: i32 = 0x64;
/// MIDI: rpn coarse.
pub const RPN_COARSE: i32 = 0x65;

/// The fractional MIDI note of `frequency` hertz (A4 = 440 Hz = 69), through
/// [`sonarithm_core::math`] so it is the same on every platform; `None` unless the
/// frequency is finite and positive.
#[must_use]
pub fn midi_note(frequency: f64) -> Option<f64> {
    (frequency.is_finite() && frequency > 0.0).then(|| 69.0 + 12.0 * math::log2(frequency / 440.0))
}

/// The key nearest `note`, in 0 ..= 127.
#[must_use]
pub fn key_for(note: f64) -> i32 {
    to_i32(note.round().clamp(0.0, 127.0))
}

/// The 14-bit pitch-bend value for `offset` semitones (8192 is none), clamped, on a channel
/// with the range [`BEND_RANGE_SEMITONES`].
#[must_use]
pub fn bend_value(offset: f64) -> i32 {
    bend_value_in(offset, BEND_RANGE_SEMITONES)
}

/// The 14-bit pitch-bend value for `offset` semitones (8192 is none), clamped, on a channel
/// whose bend range is `range` semitones each way.
#[must_use]
pub fn bend_value_in(offset: f64, range: f64) -> i32 {
    to_i32(
        (offset / range * 8192.0 + 8192.0)
            .round()
            .clamp(0.0, 16_383.0),
    )
}

/// RPN 0's coarse data entry: the bend range in whole semitones.
#[must_use]
pub fn bend_range_coarse() -> i32 {
    to_i32(BEND_RANGE_SEMITONES)
}

/// The 14-bit channel volume for linear `gain`. rustysynth squares channel volume (as
/// General MIDI specifies), so `16383 · √gain` gives the channel a gain of `gain`; gains
/// above 1 are clamped to 1 and NaN is silence. TODO(verify): whether gains above unity
/// need a post-synthesizer stage.
#[must_use]
pub fn volume_value(gain: f32) -> i32 {
    let gain = if gain.is_nan() {
        0.0
    } else {
        f64::from(gain).clamp(0.0, 1.0)
    };
    to_i32((gain.sqrt() * 16_383.0).round())
}

/// The 14-bit pan for `pan` in [−1, 1]: 0 is hard left, 8192 the centre, 16383 hard right.
#[must_use]
pub fn pan_value(pan: f32) -> i32 {
    let pan = if pan.is_nan() {
        0.0
    } else {
        f64::from(pan).clamp(-1.0, 1.0)
    };
    to_i32(((pan + 1.0) * 8192.0).round().min(16_383.0))
}

/// `x`, already a whole number in `i32`'s range, as an `i32`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "every caller clamps to a 14-bit or 7-bit range first"
)]
pub(crate) fn to_i32(x: f64) -> i32 {
    x as i32
}
