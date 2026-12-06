// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The real-time half of `SoundFont` playback (C04-T04): one rustysynth synthesizer per
//! track, driven MPE-style so every note keeps a continuous pitch (SDR-10).
//!
//! **Continuous pitch.** A `SoundFont` plays integer MIDI keys. Each sounding note has a
//! MIDI channel to itself (one of the 15 channels other than 10, General MIDI percussion),
//! so the fractional part of its pitch goes out as that channel's pitch bend, within
//! ±[`BEND_RANGE_SEMITONES`] set through RPN 0. A move beyond the range retriggers the note
//! at the nearest key.
//!
//! **Release tails.** Channel controllers act on every voice of the channel, releasing ones
//! included. So a new note never reuses the channel of a note still releasing if another is
//! free: it takes the free channel released longest ago (ties: the lowest). With at most
//! [`POLYPHONY`] held notes on 15 channels a free channel always exists.
//!
//! **Loudness.** Every note uses the same [`VELOCITY`], so a preset's velocity layers
//! never change its timbre or level with the data (SDR-23). The note's gain goes out as
//! channel volume (CC 7 and 39, 14 bits) and its position as pan (CC 10 and 42).
//!
//! **Ramps.** Onsets and releases follow the `SoundFont`'s own volume envelopes, so SDR-22's
//! ramps (never zero) hold only as far as the file's envelopes give them. TODO(verify):
//! whether a minimum attack and release should be enforced for user files (HP-21).
//!
//! **Real time.** After construction no method allocates, locks or panics: rustysynth
//! 1.3.8 preallocates its voices and blocks (checked by the C04-T04 spike and by this
//! crate's `allocation-counter` test), and [`SoundFontVoices::render`] reaches it through
//! fixed scratch buffers. rustysynth renders lazily in 64-frame blocks counted from its
//! creation or last reset, so a note starts at the next such boundary (at most 63 frames,
//! 1.3 ms at 48 kHz, late), the same boundary however the render calls are cut: any block
//! size gives the same output.

use std::fmt;
use std::sync::Arc;

use rustysynth::{SoundFont, Synthesizer, SynthesizerSettings};
use sonarithm_core::engine::InstrumentVoices;
use sonarithm_core::math;

use super::POLYPHONY;

/// The pitch-bend range set on every channel through RPN 0, in semitones each way. Two is
/// the General MIDI default, so a bend keeps 14-bit resolution (about 0.05 cents per step);
/// a note that moves further is retriggered at its new key.
pub const BEND_RANGE_SEMITONES: f64 = 2.0;

/// The fixed MIDI velocity of every note (SDR-23: loudness follows the note's gain, not
/// velocity layers). TODO(verify): a provisional value; the level match against the
/// built-in presets is checked with the golden case.
pub const VELOCITY: i32 = 100;

/// The MIDI channels notes play on: every channel but 9 (percussion).
const CHANNELS: [i32; POLYPHONY] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15];

/// rustysynth's internal block, in frames (its default).
const SYNTH_BLOCK: usize = 64;

/// rustysynth's voice pool: at least [`POLYPHONY`], with room for layered presets and
/// release tails. TODO(verify): provisional; a preset with more than eight voices per
/// note can still exhaust it, and rustysynth then steals its lowest-priority voice.
const SYNTH_VOICES: usize = 128;

/// The scratch buffers' length: [`SoundFontVoices::render`] handles any length in pieces
/// of at most this many frames.
const SCRATCH: usize = 1024;

/// MIDI status bytes and controllers.
const CONTROL: i32 = 0xB0;
const PROGRAM: i32 = 0xC0;
const PITCH_BEND: i32 = 0xE0;
const BANK_SELECT: i32 = 0x00;
const DATA_ENTRY: i32 = 0x06;
const VOLUME: i32 = 0x07;
const PAN: i32 = 0x0A;
const DATA_ENTRY_FINE: i32 = 0x26;
const VOLUME_FINE: i32 = 0x27;
const PAN_FINE: i32 = 0x2A;
const RPN_FINE: i32 = 0x64;
const RPN_COARSE: i32 = 0x65;

/// One track's `SoundFont` player ([`InstrumentVoices`]). Made by the prepared
/// instrument's `voices`, off the audio thread; every method after that is real-time safe.
pub struct SoundFontVoices {
    /// `None` below [`MIN_OUTPUT_RATE`](super::MIN_OUTPUT_RATE) or when rustysynth refused
    /// the sample rate (outside 16–192 kHz): the voices are then silent.
    synth: Option<Synthesizer>,
    bank: i32,
    program: i32,
    /// The note sounding in each slot: its channel (an index into `CHANNELS`) and key.
    notes: [Option<(usize, i32)>; POLYPHONY],
    /// Each slot's channel volume and pan, for a retrigger.
    levels: [(i32, i32); POLYPHONY],
    /// Whether each channel holds a note.
    held: [bool; POLYPHONY],
    /// When each channel was last released, by `tick`; 0 for never, so an unused channel
    /// is always preferred to a released one.
    released: [u64; POLYPHONY],
    /// The next release's number, from 1.
    tick: u64,
    left: Box<[f32]>,
    right: Box<[f32]>,
}

impl SoundFontVoices {
    /// Voices playing `bank` and `program` of `font` at `sample_rate`, reverb and chorus
    /// off (dry and deterministic). Allocates: call it off the audio thread.
    pub(crate) fn new(font: &Arc<SoundFont>, sample_rate: u32, bank: u16, program: u16) -> Self {
        // Below the region check's lowest rate its step bound does not hold: silent.
        let playable = sample_rate >= super::MIN_OUTPUT_RATE;
        let synth = i32::try_from(sample_rate)
            .ok()
            .filter(|_| playable)
            .and_then(|rate| {
                let mut settings = SynthesizerSettings::new(rate);
                settings.block_size = SYNTH_BLOCK;
                settings.maximum_polyphony = SYNTH_VOICES;
                settings.enable_reverb_and_chorus = false;
                Synthesizer::new(font, &settings).ok()
            });
        let mut voices = Self {
            synth,
            bank: i32::from(bank),
            program: i32::from(program),
            notes: [None; POLYPHONY],
            levels: [(0, 8192); POLYPHONY],
            held: [false; POLYPHONY],
            released: [0; POLYPHONY],
            tick: 1,
            left: vec![0.0; SCRATCH].into_boxed_slice(),
            right: vec![0.0; SCRATCH].into_boxed_slice(),
        };
        voices.configure();
        voices
    }

    /// Selects the preset and sets the bend range on every channel used. rustysynth takes
    /// the whole bank number from CC 0 (it neither masks it to 7 bits nor reads CC 32).
    fn configure(&mut self) {
        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        for channel in CHANNELS {
            synth.process_midi_message(channel, CONTROL, BANK_SELECT, self.bank);
            synth.process_midi_message(channel, PROGRAM, self.program, 0);
            synth.process_midi_message(channel, CONTROL, RPN_COARSE, 0);
            synth.process_midi_message(channel, CONTROL, RPN_FINE, 0);
            synth.process_midi_message(channel, CONTROL, DATA_ENTRY, bend_range_coarse());
            synth.process_midi_message(channel, CONTROL, DATA_ENTRY_FINE, 0);
            // RPN null, so a stray data entry changes nothing.
            synth.process_midi_message(channel, CONTROL, RPN_COARSE, 127);
            synth.process_midi_message(channel, CONTROL, RPN_FINE, 127);
        }
    }
}

impl fmt::Debug for SoundFontVoices {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SoundFontVoices")
            .field("playing", &self.synth.is_some())
            .field("bank", &self.bank)
            .field("program", &self.program)
            .field("notes", &self.notes)
            .finish_non_exhaustive()
    }
}

/// The fractional MIDI note of `frequency` hertz (A4 = 440 Hz = 69), through
/// [`sonarithm_core::math`] so it is the same on every platform; `None` unless the
/// frequency is finite and positive.
fn midi_note(frequency: f64) -> Option<f64> {
    (frequency.is_finite() && frequency > 0.0).then(|| 69.0 + 12.0 * math::log2(frequency / 440.0))
}

/// The key nearest `note`, in 0 ..= 127.
fn key_for(note: f64) -> i32 {
    to_i32(note.round().clamp(0.0, 127.0))
}

/// The 14-bit pitch-bend value for `offset` semitones (8192 is none), clamped.
fn bend_value(offset: f64) -> i32 {
    to_i32(
        (offset / BEND_RANGE_SEMITONES * 8192.0 + 8192.0)
            .round()
            .clamp(0.0, 16_383.0),
    )
}

/// RPN 0's coarse data entry: the bend range in whole semitones.
fn bend_range_coarse() -> i32 {
    to_i32(BEND_RANGE_SEMITONES)
}

/// The 14-bit channel volume for linear `gain`. rustysynth squares channel volume (as
/// General MIDI specifies), so `16383 · √gain` gives the channel a gain of `gain`; gains
/// above 1 are clamped to 1 and NaN is silence. TODO(verify): whether gains above unity
/// need a post-synthesizer stage.
fn volume_value(gain: f32) -> i32 {
    let gain = if gain.is_nan() {
        0.0
    } else {
        f64::from(gain).clamp(0.0, 1.0)
    };
    to_i32((gain.sqrt() * 16_383.0).round())
}

/// The 14-bit pan for `pan` in [−1, 1]: 0 is hard left, 8192 the centre, 16383 hard right.
fn pan_value(pan: f32) -> i32 {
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
fn to_i32(x: f64) -> i32 {
    x as i32
}

/// Sends a 14-bit controller pair (coarse then fine).
fn controller(synth: &mut Synthesizer, channel: i32, coarse: i32, fine: i32, value: i32) {
    synth.process_midi_message(channel, CONTROL, coarse, value >> 7);
    synth.process_midi_message(channel, CONTROL, fine, value & 0x7F);
}

/// Sends the pitch bend for `offset` semitones.
fn bend(synth: &mut Synthesizer, channel: i32, offset: f64) {
    let value = bend_value(offset);
    synth.process_midi_message(channel, PITCH_BEND, value & 0x7F, value >> 7);
}

impl SoundFontVoices {
    /// Releases the note in `slot`, if any, and marks its channel released now.
    fn release(&mut self, slot: usize) {
        let Some(entry) = self.notes.get_mut(slot) else {
            return;
        };
        let Some((index, key)) = entry.take() else {
            return;
        };
        if let (Some(synth), Some(&channel)) = (self.synth.as_mut(), CHANNELS.get(index)) {
            synth.note_off(channel, key);
        }
        if let (Some(held), Some(released)) =
            (self.held.get_mut(index), self.released.get_mut(index))
        {
            *held = false;
            *released = self.tick;
        }
        self.tick += 1;
    }

    /// The free channel released longest ago (ties: the lowest index), as an index into
    /// `CHANNELS`.
    fn free_channel(&self) -> Option<usize> {
        self.held
            .iter()
            .zip(self.released.iter())
            .enumerate()
            .filter(|(_, (held, _))| !**held)
            .min_by_key(|(index, (_, released))| (**released, *index))
            .map(|(index, _)| index)
    }

    /// Starts `note` in `slot` on a free channel, with the slot's levels.
    fn start(&mut self, slot: usize, note: f64) {
        let (Some(index), Some(&(volume, pan))) = (self.free_channel(), self.levels.get(slot))
        else {
            return;
        };
        let (Some(synth), Some(&channel), Some(entry), Some(held)) = (
            self.synth.as_mut(),
            CHANNELS.get(index),
            self.notes.get_mut(slot),
            self.held.get_mut(index),
        ) else {
            return;
        };
        let key = key_for(note);
        controller(synth, channel, VOLUME, VOLUME_FINE, volume);
        controller(synth, channel, PAN, PAN_FINE, pan);
        bend(synth, channel, note - f64::from(key));
        synth.note_on(channel, key, VELOCITY);
        *entry = Some((index, key));
        *held = true;
    }
}

impl InstrumentVoices for SoundFontVoices {
    fn note_on(&mut self, slot: usize, frequency: f64, gain: f32, pan: f32) {
        if slot >= POLYPHONY {
            return;
        }
        self.release(slot);
        let Some(note) = midi_note(frequency) else {
            return;
        };
        if let Some(levels) = self.levels.get_mut(slot) {
            *levels = (volume_value(gain), pan_value(pan));
        }
        self.start(slot, note);
    }

    fn set_frequency(&mut self, slot: usize, frequency: f64) {
        let (Some(&Some((index, key))), Some(note)) = (self.notes.get(slot), midi_note(frequency))
        else {
            return;
        };
        let offset = note - f64::from(key);
        if offset.abs() <= BEND_RANGE_SEMITONES {
            if let (Some(synth), Some(&channel)) = (self.synth.as_mut(), CHANNELS.get(index)) {
                bend(synth, channel, offset);
            }
        } else {
            // A retrigger moves to a fresh channel too, so the old key's tail keeps its pitch.
            self.release(slot);
            self.start(slot, note);
        }
    }

    fn note_off(&mut self, slot: usize) {
        self.release(slot);
    }

    /// Adds the synthesizer's output into `left` and `right` (it overwrites its own
    /// buffers, so it renders into the scratch buffers first), in pieces of at most 1024
    /// frames.
    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        let frames = left.len().min(right.len());
        let mut done = 0;
        while done < frames {
            let n = (frames - done).min(SCRATCH);
            let (Some(from_left), Some(from_right)) =
                (self.left.get_mut(..n), self.right.get_mut(..n))
            else {
                return;
            };
            synth.render(from_left, from_right);
            if let (Some(to_left), Some(to_right)) =
                (left.get_mut(done..done + n), right.get_mut(done..done + n))
            {
                for (out, sample) in to_left.iter_mut().zip(from_left.iter()) {
                    *out += *sample;
                }
                for (out, sample) in to_right.iter_mut().zip(from_right.iter()) {
                    *out += *sample;
                }
            }
            done += n;
        }
    }

    /// Silences every note at once, drops the synthesizer's buffered block and restores
    /// the channel set-up, so the voices sound as if newly made.
    fn reset(&mut self) {
        if let Some(synth) = self.synth.as_mut() {
            synth.reset();
        }
        self.notes = [None; POLYPHONY];
        self.held = [false; POLYPHONY];
        self.released = [0; POLYPHONY];
        self.tick = 1;
        self.configure();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdr_10_a4_is_key_69_with_no_bend() {
        let note = midi_note(440.0).unwrap_or_default();
        assert_eq!(key_for(note), 69);
        assert_eq!(bend_value(note - 69.0), 8192);
    }

    #[test]
    fn sdr_10_37_cents_bend_up_by_37_hundredths_of_a_semitone() {
        let note = midi_note(440.0 * math::exp2(37.0 / 1200.0)).unwrap_or_default();
        assert_eq!(key_for(note), 69);
        // 0.37 / 2 × 8192 = 1515.5 steps above the centre.
        assert!((bend_value(note - 69.0) - (8192 + 1516)).abs() <= 1);
    }

    #[test]
    fn bend_and_controllers_stay_in_range() {
        assert_eq!(bend_value(5.0), 16_383);
        assert_eq!(bend_value(-5.0), 0);
        assert_eq!(volume_value(1.0), 16_383);
        assert_eq!(volume_value(4.0), 16_383);
        assert_eq!(volume_value(f32::NAN), 0);
        assert_eq!(volume_value(0.25), 8192);
        assert_eq!(pan_value(0.0), 8192);
        assert_eq!(pan_value(-1.0), 0);
        assert_eq!(pan_value(1.0), 16_383);
        assert_eq!(midi_note(0.0), None);
        assert_eq!(midi_note(f64::INFINITY), None);
    }

    /// A new note never takes the channel of a note still releasing while another channel
    /// is free, so a release tail keeps its pitch, level and pan.
    #[test]
    fn a_new_note_takes_the_channel_released_longest_ago() {
        let font = Arc::new(
            SoundFont::new(&mut std::io::Cursor::new(crate::sf2::sine_sf2(
                48_000, 440.0, 11,
            )))
            .unwrap(),
        );
        let mut voices = SoundFontVoices::new(&font, 48_000, 0, 0);
        voices.note_on(0, 440.0, 0.5, 0.0);
        assert_eq!(voices.notes[0].map(|(index, _)| index), Some(0));
        voices.note_off(0);
        voices.note_on(0, 466.0, 0.5, 0.0);
        assert_eq!(
            voices.notes[0].map(|(index, _)| index),
            Some(1),
            "channel 0 still releases"
        );
        voices.note_on(1, 300.0, 0.5, 0.0);
        assert_eq!(voices.notes[1].map(|(index, _)| index), Some(2));
        // A retrigger past the bend range moves to a fresh channel too.
        voices.set_frequency(0, 466.0 * 2.0);
        assert_eq!(voices.notes[0].map(|(index, _)| index), Some(3));
        voices.reset();
        assert!(voices.notes.iter().all(Option::is_none));
    }

    #[test]
    fn channel_10_is_never_used() {
        assert!(!CHANNELS.contains(&9));
        let mut sorted = CHANNELS.to_vec();
        sorted.dedup();
        assert_eq!(sorted.len(), POLYPHONY);
    }
}
