// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The real-time half of `SoundFont` playback (C04-T04): one rustysynth synthesizer per
//! track, driven MPE-style so every note keeps a continuous pitch (SDR-10).
//!
//! **Continuous pitch.** A `SoundFont` plays integer MIDI keys. Each sounding note has a
//! MIDI channel to itself (one of the 15 channels other than 10, General MIDI percussion),
//! so the fractional part of its pitch goes out as that channel's pitch bend, within
//! ±[`BEND_RANGE_SEMITONES`] set through RPN 0.
//!
//! **Glides (C04-T11).** A note that moves further keeps sounding: its channel's bend range
//! widens with it, up to the widest at which the font's regions still read inside their data
//! (F-284), at most ±[`MAX_GLIDE_BEND_SEMITONES`](crate::mpe::MAX_GLIDE_BEND_SEMITONES), an
//! engineering limit. The new range and the bend that belongs to it go out together, and
//! rustysynth reads both only at its next block, so the pitch does not jump. Only past the
//! widest range does the note start again at the nearest key: an onset the data does not have,
//! which is why it is the last resort. The whole glide plays the sample of its first key, so a
//! realistic instrument sounds less like itself far from it.
//!
//! **Release tails.** Channel controllers act on every voice of the channel, releasing ones
//! included. So a new note never reuses the channel of a note still releasing if another is
//! free: it takes the free channel released longest ago (ties: the lowest). With at most
//! [`POLYPHONY`] held notes on 15 channels a free channel always exists.
//!
//! **Loudness.** Every note uses the same [`VELOCITY`], so a preset's velocity layers
//! never change its timbre or level with the data (SDR-23). The note's gain goes out as
//! channel volume (CC 7 and 39, 14 bits) and its position as pan (CC 10 and 42). rustysynth
//! ramps a voice's gain over the block after a change, so a glide's level moves without a
//! click.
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

use super::POLYPHONY;
use crate::mpe::{
    BANK_SELECT, BEND_RANGE_SEMITONES, CHANNELS, CONTROL, DATA_ENTRY, DATA_ENTRY_FINE, PAN,
    PAN_FINE, PITCH_BEND, PROGRAM, RPN_COARSE, RPN_FINE, VELOCITY, VOLUME, VOLUME_FINE,
    bend_range_coarse, bend_value_in, key_for, midi_note, pan_value, to_i32, volume_value,
};

/// rustysynth's internal block, in frames (its default).
const SYNTH_BLOCK: usize = 64;

/// rustysynth's voice pool: at least [`POLYPHONY`], with room for layered presets and
/// release tails. TODO(verify): provisional; a preset with more than eight voices per
/// note can still exhaust it, and rustysynth then steals its lowest-priority voice.
const SYNTH_VOICES: usize = 128;

/// The scratch buffers' length: [`SoundFontVoices::render`] handles any length in pieces
/// of at most this many frames.
const SCRATCH: usize = 1024;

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
    /// Each channel's pitch-bend range, in whole semitones each way.
    ranges: [i32; POLYPHONY],
    /// The widest range a glide may set: what the region check found safe for the preset.
    widest: i32,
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
    /// off (dry and deterministic). A glide bends at most `widest` semitones each way, which
    /// the region check must have found safe. Allocates: call it off the audio thread.
    pub(crate) fn new(
        font: &Arc<SoundFont>,
        sample_rate: u32,
        (bank, program): (u16, u16),
        widest: i32,
    ) -> Self {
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
            ranges: [bend_range_coarse(); POLYPHONY],
            widest: widest.max(bend_range_coarse()),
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
            bend_range(synth, channel, bend_range_coarse());
        }
        self.ranges = [bend_range_coarse(); POLYPHONY];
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

/// Sends a 14-bit controller pair (coarse then fine).
fn controller(synth: &mut Synthesizer, channel: i32, coarse: i32, fine: i32, value: i32) {
    synth.process_midi_message(channel, CONTROL, coarse, value >> 7);
    synth.process_midi_message(channel, CONTROL, fine, value & 0x7F);
}

/// Sets the channel's pitch-bend range (RPN 0) to `semitones` each way.
fn bend_range(synth: &mut Synthesizer, channel: i32, semitones: i32) {
    synth.process_midi_message(channel, CONTROL, RPN_COARSE, 0);
    synth.process_midi_message(channel, CONTROL, RPN_FINE, 0);
    synth.process_midi_message(channel, CONTROL, DATA_ENTRY, semitones);
    synth.process_midi_message(channel, CONTROL, DATA_ENTRY_FINE, 0);
    // RPN null, so a stray data entry changes nothing.
    synth.process_midi_message(channel, CONTROL, RPN_COARSE, 127);
    synth.process_midi_message(channel, CONTROL, RPN_FINE, 127);
}

/// Sends the pitch bend for `offset` semitones on a channel with the bend range `range`.
fn bend(synth: &mut Synthesizer, channel: i32, offset: f64, range: i32) {
    let value = bend_value_in(offset, f64::from(range));
    synth.process_midi_message(channel, PITCH_BEND, value & 0x7F, value >> 7);
}

/// The narrowest whole-semitone range, at least [`BEND_RANGE_SEMITONES`] and at most `widest`,
/// that holds `offset`. The next whole semitone above it, because the highest bend value is one
/// step short of the range.
fn range_for(offset: f64, widest: i32) -> i32 {
    let above = offset.abs().floor().min(f64::from(widest)) + 1.0;
    to_i32(above.max(BEND_RANGE_SEMITONES)).min(widest)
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
        let (Some(synth), Some(&channel), Some(entry), Some(held), Some(range)) = (
            self.synth.as_mut(),
            CHANNELS.get(index),
            self.notes.get_mut(slot),
            self.held.get_mut(index),
            self.ranges.get_mut(index),
        ) else {
            return;
        };
        let key = key_for(note);
        controller(synth, channel, VOLUME, VOLUME_FINE, volume);
        controller(synth, channel, PAN, PAN_FINE, pan);
        // Narrow again after a glide, so a note keeps the finest bend steps.
        if *range != bend_range_coarse() {
            *range = bend_range_coarse();
            bend_range(synth, channel, *range);
        }
        bend(synth, channel, note - f64::from(key), *range);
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
        // Past the highest or lowest key the nearest key is the one that sounds: starting it
        // again would bring the pitch no closer, so it stays at the end of its range.
        if offset.abs() <= f64::from(self.widest) || key_for(note) == key {
            if let (Some(synth), Some(&channel), Some(range)) = (
                self.synth.as_mut(),
                CHANNELS.get(index),
                self.ranges.get_mut(index),
            ) {
                // Only ever wider while the note sounds: a glide that comes back sends no more
                // than its bends.
                let needed = range_for(offset, self.widest);
                if needed > *range {
                    *range = needed;
                    bend_range(synth, channel, needed);
                }
                bend(synth, channel, offset, *range);
            }
        } else {
            // A retrigger moves to a fresh channel too, so the old key's tail keeps its pitch.
            self.release(slot);
            self.start(slot, note);
        }
    }

    /// rustysynth ramps the voice's gains over its next block, so the change does not click.
    fn set_level(&mut self, slot: usize, gain: f32, pan: f32) {
        let (Some(&Some((index, _))), Some(levels)) =
            (self.notes.get(slot), self.levels.get_mut(slot))
        else {
            return;
        };
        let wanted = (volume_value(gain), pan_value(pan));
        let before = std::mem::replace(levels, wanted);
        if let (Some(synth), Some(&channel)) = (self.synth.as_mut(), CHANNELS.get(index)) {
            if wanted.0 != before.0 {
                controller(synth, channel, VOLUME, VOLUME_FINE, wanted.0);
            }
            if wanted.1 != before.1 {
                controller(synth, channel, PAN, PAN_FINE, wanted.1);
            }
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
    use sonarithm_core::math;

    use super::*;
    use crate::mpe::{MAX_GLIDE_BEND_SEMITONES, bend_value};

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
        let mut voices = SoundFontVoices::new(&font, 48_000, (0, 0), bend_range_coarse());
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

    /// C04-T11: the range holds every offset short of itself, starts at ±2 and never passes
    /// the widest.
    #[test]
    fn sdr_10_the_bend_range_grows_with_the_offset() {
        for (offset, widest, range) in [
            (0.0, 48, 2),
            (1.99, 48, 2),
            (2.0, 48, 3),
            (-7.5, 48, 8),
            (47.2, 48, 48),
            (48.0, 48, 48),
            (300.0, 48, 48),
            (5.0, 4, 4),
        ] {
            assert_eq!(range_for(offset, widest), range, "{offset} in {widest}");
        }
        // Half a bend step at the widest range: 0.3 cents.
        let widest = f64::from(MAX_GLIDE_BEND_SEMITONES);
        for cents in (-4_700..4_700).step_by(37) {
            let offset = f64::from(cents) / 100.0;
            let sent = f64::from(bend_value_in(offset, widest) - 8192) / 8192.0 * widest;
            assert!((sent - offset).abs() * 100.0 <= 0.3, "{offset}: {sent}");
        }
    }

    /// C04-T11: a glide widens the range on its own channel and keeps its key; the next note
    /// on that channel starts at ±2 again. Past the top key nothing starts again.
    #[test]
    fn a_glide_widens_the_range_and_the_next_note_narrows_it() {
        let font = Arc::new(
            SoundFont::new(&mut std::io::Cursor::new(crate::sf2::sine_sf2(
                48_000, 440.0, 11,
            )))
            .unwrap(),
        );
        let mut voices = SoundFontVoices::new(&font, 48_000, (0, 0), 48);
        voices.note_on(0, 440.0, 0.5, 0.0);
        voices.set_frequency(0, 440.0 * math::exp2(30.5 / 12.0));
        assert_eq!(voices.notes[0], Some((0, 69)), "the same note sounds on");
        assert_eq!(voices.ranges[0], 31);
        voices.set_frequency(0, 440.0);
        assert_eq!(voices.ranges[0], 31, "it does not narrow while it sounds");
        assert_eq!(voices.ranges[1], 2, "the other channels keep theirs");
        // 15 notes later the first channel is the one released longest ago.
        for _ in 0..POLYPHONY {
            voices.note_on(0, 440.0, 0.5, 0.0);
        }
        assert_eq!(voices.notes[0], Some((0, 69)));
        assert_eq!(voices.ranges[0], 2);
        // Key 127 is the highest: a pitch above its range changes nothing but the bend.
        voices.note_on(1, 440.0 * math::exp2(58.0 / 12.0), 0.5, 0.0);
        let top = voices.notes[1];
        assert_eq!(top.map(|(_, key)| key), Some(127));
        voices.set_frequency(1, 440.0 * math::exp2(150.0 / 12.0));
        assert_eq!(voices.notes[1], top);
    }

    #[test]
    fn channel_10_is_never_used() {
        assert!(!CHANNELS.contains(&9));
        let mut sorted = CHANNELS.to_vec();
        sorted.dedup();
        assert_eq!(sorted.len(), POLYPHONY);
    }
}
