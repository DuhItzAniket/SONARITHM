// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What sounds at a receiver of live output, and what of a Score is still to come (C04-T12).
//!
//! [`MidiVoices`] and [`OscVoices`] go through a Score step by step and remember which note or
//! glide has which channel or slot. A schedule of the whole Score is the same walk, made at
//! once ([`midi_schedule`](super::midi_schedule), [`osc_schedule`](super::osc_schedule)), so
//! there is one encoder.

use std::collections::BTreeSet;

use sonarithm_core::diagnostic::{Diagnostic, SpecPointer};
use sonarithm_core::ids::TrackId;
use sonarithm_core::score::{Score, ScoreEvent, ScoreTrack};
use sonarithm_core::units::{Cents, Db, Pan, Seconds};

use super::{Timed, f, midi, osc_address, packet, slot_arg};
use crate::codes;
use crate::mpe::{
    BEND_RANGE_SEMITONES, CHANNELS, CONTROL, PAN, PAN_FINE, PITCH_BEND, VELOCITY, VOLUME,
    VOLUME_FINE, bend_value, key_for, midi_note, pan_value, volume_value,
};
use crate::soundfont::POLYPHONY;

/// A voice's pitch and levels from one time on.
#[derive(Clone, Copy, Debug)]
struct Point {
    at: f64,
    hz: f64,
    gain: f64,
    pan: f64,
    brightness: f64,
}

/// One sounding voice of a track: a note, or a glide's contour.
#[derive(Clone, Debug)]
struct Voice {
    track: usize,
    start: f64,
    end: f64,
    /// At the start.
    first: Point,
    /// A glide's breakpoints after the start.
    moves: Vec<Point>,
    /// A note's duration, for OSC `note`; `None` for a glide.
    duration: Option<f64>,
}

impl Voice {
    /// The values at `at`: those of the last point until then, which is what was sent last.
    fn point_at(&self, at: f64) -> Point {
        let passed = self.moves.partition_point(|point| point.at <= at);
        passed
            .checked_sub(1)
            .and_then(|last| self.moves.get(last))
            .copied()
            .unwrap_or(self.first)
    }

    /// Whether it goes on sounding at `at`, and is started again there after Play or a seek
    /// (F-334). A glide is: a line chart is often one glide, and would else stay silent. A note
    /// that began earlier is not, as with a `SoundFont`.
    fn resumes(&self, at: f64) -> bool {
        self.duration.is_none() && self.end > at
    }
}

/// The voices of one track, in the order of its events.
fn voices(track_index: usize, track: &ScoreTrack) -> Vec<Voice> {
    let point = |at: Seconds, pitch: Cents, gain: Db, pan: Pan, brightness: f64| Point {
        at: at.0,
        hz: pitch.to_hz().0,
        gain: Db(track.gain.0 + gain.0).to_gain(),
        pan: Pan::clamped(track.pan.0 + pan.0).0,
        brightness,
    };
    let mut out = Vec::new();
    for event in &track.events {
        match event {
            ScoreEvent::Note(note) => out.push(Voice {
                track: track_index,
                start: note.t.0,
                end: note.t.0 + note.dur.0,
                first: point(
                    note.t,
                    note.pitch,
                    note.gain,
                    note.pan,
                    note.timbre.brightness,
                ),
                moves: Vec::new(),
                duration: Some(note.dur.0),
            }),
            ScoreEvent::Glide(glide) => {
                let mut points = glide
                    .curve
                    .iter()
                    .map(|p| point(p.t, p.pitch, p.gain, p.pan, p.brightness));
                let Some(first) = points.next() else {
                    continue;
                };
                out.push(Voice {
                    track: track_index,
                    start: glide.t0.0,
                    end: glide.t1.0,
                    first,
                    moves: points.collect(),
                    duration: None,
                });
            }
            _ => {}
        }
    }
    out
}

/// What happens to a voice at one time. Ends come before starts at equal times, so that
/// back-to-back notes share no instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    End,
    Start,
    Move(usize),
}

/// A voice holding a channel.
#[derive(Clone, Debug)]
struct Held {
    voice: usize,
    /// An index into [`CHANNELS`].
    channel: usize,
    key: i32,
    start: f64,
}

/// The channels' state: what each holds and when each was released.
#[derive(Clone, Debug)]
struct Channels {
    held: Vec<Held>,
    /// When each channel was last released, by `tick`; 0 for never.
    released: [u64; POLYPHONY],
    tick: u64,
    /// The volume and pan that each channel was sent last, in 14 bits.
    levels: [Option<(i32, i32)>; POLYPHONY],
}

impl Channels {
    /// The messages that start a note on `channel`, an index into [`CHANNELS`]: volume, pan,
    /// bend, note on. Returns the key.
    fn note_on(&mut self, channel: usize, point: Point, out: &mut Vec<[u8; 3]>) -> Option<i32> {
        let number = *CHANNELS.get(channel)?;
        let note = midi_note(point.hz)?;
        let key = key_for(note);
        if let Some(levels) = self.levels.get_mut(channel) {
            *levels = None;
        }
        self.set_levels(channel, point, out);
        bend(out, number, note - f64::from(key));
        out.push(midi(0x90 | number, key, VELOCITY));
        Some(key)
    }

    /// Volume and pan of `channel`, each if it is not what the channel was sent last (F-331).
    fn set_levels(&mut self, channel: usize, point: Point, out: &mut Vec<[u8; 3]>) {
        let (Some(&number), Some(sent)) = (CHANNELS.get(channel), self.levels.get_mut(channel))
        else {
            return;
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "gains and pans are f32 in the encoders"
        )]
        let (volume, pan) = (volume_value(point.gain as f32), pan_value(point.pan as f32));
        if sent.is_none_or(|(last, _)| last != volume) {
            out.push(midi(CONTROL | number, VOLUME, volume >> 7));
            out.push(midi(CONTROL | number, VOLUME_FINE, volume & 0x7F));
        }
        if sent.is_none_or(|(_, last)| last != pan) {
            out.push(midi(CONTROL | number, PAN, pan >> 7));
            out.push(midi(CONTROL | number, PAN_FINE, pan & 0x7F));
        }
        *sent = Some((volume, pan));
    }

    /// Releases the voice at `position`, sending its note off.
    fn release(&mut self, position: usize, out: &mut Vec<[u8; 3]>) {
        if position >= self.held.len() {
            return;
        }
        let gone = self.held.remove(position);
        if let Some(&channel) = CHANNELS.get(gone.channel) {
            out.push(midi(0x80 | channel, gone.key, 0));
        }
        if let Some(slot) = self.released.get_mut(gone.channel) {
            *slot = self.tick;
        }
        self.tick += 1;
    }

    /// The free channel released longest ago (ties: the lowest), so a release tail keeps
    /// its pitch while another channel is free (as the `SoundFont` voices do).
    fn free(&self) -> Option<usize> {
        (0..POLYPHONY)
            .filter(|c| !self.held.iter().any(|h| h.channel == *c))
            .min_by(|a, b| {
                self.released
                    .get(*a)
                    .cmp(&self.released.get(*b))
                    .then(a.cmp(b))
            })
    }
}

/// The pitch bend to `offset` semitones from the channel's key.
fn bend(out: &mut Vec<[u8; 3]>, channel: i32, offset: f64) {
    let bend = bend_value(offset);
    out.push(midi(PITCH_BEND | channel, bend & 0x7F, bend >> 7));
}

/// A Score on its way to one MIDI port: which note or glide has which channel, and what is
/// still to come. One channel per sounding note (MPE-style, SDR-10). Earcons, speech and
/// audification are not sent.
#[derive(Clone, Debug)]
pub struct MidiVoices {
    tracks: Vec<TrackId>,
    voices: Vec<Voice>,
    /// Time, step and voice, in that order.
    steps: Vec<(f64, Step, usize)>,
    /// The first step that is still to come.
    next: usize,
    channels: Channels,
    stolen: BTreeSet<TrackId>,
}

impl MidiVoices {
    /// A compiled Score, which is checked before anything is sent.
    ///
    /// # Errors
    ///
    /// The `SNR-ENG-520` diagnostic when more than 15 notes sound at once across the Score's
    /// tracks.
    pub fn for_score(score: &Score) -> Result<Self, Box<Diagnostic>> {
        let this = Self::for_stream(score);
        match this.first_overflow() {
            None => Ok(this),
            Some(at) => Err(Box::new(
                Diagnostic::new(
                    &codes::SOUNDFONT_POLYPHONY,
                    format!(
                        "More than {POLYPHONY} notes sound at once at {at:.3} s across the Score's tracks, more than one MIDI port has channels for."
                    ),
                )
                .at(SpecPointer::root().key("tracks")),
            )),
        }
    }

    /// The Score of a live stream, which cannot be checked ahead: past 15 notes at once the
    /// oldest is released ([`Self::stolen`]).
    #[must_use]
    pub fn for_stream(score: &Score) -> Self {
        let voices: Vec<Voice> = score
            .tracks
            .iter()
            .enumerate()
            .flat_map(|(index, track)| voices(index, track))
            .collect();
        let mut steps = Vec::new();
        for (index, voice) in voices.iter().enumerate() {
            steps.push((voice.start, Step::Start, index));
            for (n, point) in voice.moves.iter().enumerate() {
                steps.push((point.at, Step::Move(n), index));
            }
            steps.push((voice.end, Step::End, index));
        }
        // All moves of one time in the order of the voices, whatever their number.
        let rank = |step: Step| match step {
            Step::End => 0,
            Step::Start => 1,
            Step::Move(_) => 2,
        };
        steps.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then(rank(a.1).cmp(&rank(b.1)))
                .then(a.2.cmp(&b.2))
        });
        Self {
            tracks: score.tracks.iter().map(|track| track.id.clone()).collect(),
            voices,
            steps,
            next: 0,
            channels: Channels {
                held: Vec::new(),
                released: [0; POLYPHONY],
                tick: 1,
                levels: [None; POLYPHONY],
            },
            stolen: BTreeSet::new(),
        }
    }

    /// When the first note starts that finds no free channel.
    fn first_overflow(&self) -> Option<f64> {
        let mut sounding = BTreeSet::new();
        for &(at, step, voice) in &self.steps {
            match step {
                Step::Start if sounding.len() >= POLYPHONY => return Some(at),
                Step::Start => {
                    sounding.insert(voice);
                }
                Step::End => {
                    sounding.remove(&voice);
                }
                Step::Move(_) => {}
            }
        }
        None
    }

    /// Every message that is due up to `to` and was not taken yet, in time order.
    pub fn due(&mut self, to: Seconds) -> Vec<Timed<[u8; 3]>> {
        let mut out = Vec::new();
        let mut messages = Vec::new();
        while let Some(&(at, step, voice)) = self.steps.get(self.next).filter(|s| s.0 <= to.0) {
            self.next += 1;
            match step {
                Step::End => {
                    if let Some(position) = self.held(voice) {
                        self.channels.release(position, &mut messages);
                    }
                }
                Step::Start => {
                    if let Some(point) = self.voices.get(voice).map(|v| v.first) {
                        self.start(voice, point, at, &mut messages);
                    }
                }
                Step::Move(n) => self.move_to(voice, n, &mut messages),
            }
            out.extend(messages.drain(..).map(|message| Timed {
                at: Seconds(at),
                message,
            }));
        }
        out
    }

    /// Tracks that had a note released early to make room.
    #[must_use]
    pub fn stolen(&self) -> &BTreeSet<TrackId> {
        &self.stolen
    }

    fn held(&self, voice: usize) -> Option<usize> {
        self.channels.held.iter().position(|h| h.voice == voice)
    }

    fn start(&mut self, voice: usize, point: Point, at: f64, out: &mut Vec<[u8; 3]>) {
        if self.channels.held.len() >= POLYPHONY {
            self.steal(out);
        }
        let Some(channel) = self.channels.free() else {
            return;
        };
        if let Some(key) = self.channels.note_on(channel, point, out) {
            self.channels.held.push(Held {
                voice,
                channel,
                key,
                start: at,
            });
        }
    }

    /// Releases the oldest sounding note and lists its track.
    fn steal(&mut self, out: &mut Vec<[u8; 3]>) {
        let oldest = self
            .channels
            .held
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.start.total_cmp(&b.1.start).then(a.0.cmp(&b.0)))
            .map(|(position, held)| (position, held.voice));
        let Some((position, voice)) = oldest else {
            return;
        };
        if let Some(track) = self
            .voices
            .get(voice)
            .and_then(|v| self.tracks.get(v.track))
        {
            self.stolen.insert(track.clone());
        }
        self.channels.release(position, out);
    }

    /// The glide `voice` comes to its breakpoint `n`: its loudness and position where they
    /// changed, and a pitch bend, or a new onset when it has gone past the bend range.
    fn move_to(&mut self, voice: usize, n: usize, out: &mut Vec<[u8; 3]>) {
        let (Some(position), Some(&point)) = (
            self.held(voice),
            self.voices.get(voice).and_then(|v| v.moves.get(n)),
        ) else {
            return;
        };
        let Some((channel, key)) = self
            .channels
            .held
            .get(position)
            .map(|held| (held.channel, held.key))
        else {
            return;
        };
        let (Some(note), Some(&number)) = (midi_note(point.hz), CHANNELS.get(channel)) else {
            return;
        };
        let offset = note - f64::from(key);
        if offset.abs() <= BEND_RANGE_SEMITONES {
            self.channels.set_levels(channel, point, out);
            bend(out, number, offset);
        } else {
            out.push(midi(0x80 | number, key, 0));
            if let Some(key) = self.channels.note_on(channel, point, out)
                && let Some(held) = self.channels.held.get_mut(position)
            {
                held.key = key;
            }
        }
    }

    /// The receiver was told to end every note, as on Pause, Stop and a seek.
    pub fn silence(&mut self) {
        for held in self.channels.held.drain(..) {
            if let Some(released) = self.channels.released.get_mut(held.channel) {
                *released = self.channels.tick;
            }
            self.channels.tick += 1;
        }
    }

    /// Goes to `to`: what begins there or later is still to come. After [`Self::silence`].
    pub fn seek(&mut self, to: Seconds) {
        self.next = self.steps.partition_point(|step| step.0 < to.0);
    }

    /// The messages that start the glides again that go on at `at`, after Play or a seek.
    pub fn resume(&mut self, at: Seconds) -> Vec<[u8; 3]> {
        let mut out = Vec::new();
        for voice in self.going_on(at.0) {
            if let Some(point) = self.voices.get(voice).map(|v| v.point_at(at.0)) {
                self.start(voice, point, at.0, &mut out);
            }
        }
        out
    }

    /// The glides that began before the next step and go on at `at`, without those that sound.
    fn going_on(&self, at: f64) -> Vec<usize> {
        let begun = self.steps.get(..self.next).unwrap_or_default();
        begun
            .iter()
            .filter(|(_, step, _)| *step == Step::Start)
            .map(|(_, _, voice)| *voice)
            .filter(|voice| self.held(*voice).is_none())
            .filter(|voice| self.voices.get(*voice).is_some_and(|v| v.resumes(at)))
            .collect()
    }
}

/// What an OSC receiver is told at one time.
#[derive(Clone, Copy, Debug)]
enum OscStep {
    Start(usize),
    Move(usize, usize),
    End(usize),
    Earcon(usize),
}

/// A Score on its way to an OSC receiver (interface version 1): which note or glide has which
/// slot, and what is still to come. There is no limit to the notes that sound at once.
#[derive(Clone, Debug)]
pub struct OscVoices {
    tracks: Vec<TrackId>,
    voices: Vec<Voice>,
    /// The packets of the earcons.
    earcons: Vec<Vec<u8>>,
    /// In time order.
    steps: Vec<(f64, OscStep)>,
    /// The first step that is still to come.
    next: usize,
    /// Voices and their slots.
    held: Vec<(usize, usize)>,
}

impl OscVoices {
    /// The packets of `score`: notes, their ends, glide breakpoints and earcons, per track.
    /// Transport packets come from the host ([`osc_transport`](super::osc_transport)).
    #[must_use]
    pub fn new(score: &Score) -> Self {
        let mut this = Self {
            tracks: score.tracks.iter().map(|track| track.id.clone()).collect(),
            voices: Vec::new(),
            earcons: Vec::new(),
            steps: Vec::new(),
            next: 0,
            held: Vec::new(),
        };
        for (index, track) in score.tracks.iter().enumerate() {
            // By start time, so that an end at the time of a start comes first and frees its
            // slot.
            let mut voices = voices(index, track);
            voices.sort_by(|a, b| a.start.total_cmp(&b.start));
            for voice in voices {
                let id = this.voices.len();
                this.steps.push((voice.start, OscStep::Start(id)));
                for (n, point) in voice.moves.iter().enumerate() {
                    this.steps.push((point.at, OscStep::Move(id, n)));
                }
                this.steps.push((voice.end, OscStep::End(id)));
                this.voices.push(voice);
            }
            for event in &track.events {
                if let ScoreEvent::Earcon(earcon) = event {
                    let kind = format!("{:?}", earcon.kind).to_lowercase();
                    if let Some(bytes) = packet(
                        osc_address(&track.id, "earcon"),
                        vec![rosc::OscType::String(kind)],
                    ) {
                        this.steps
                            .push((earcon.t.0, OscStep::Earcon(this.earcons.len())));
                        this.earcons.push(bytes);
                    }
                }
            }
        }
        // Stable: at equal times track by track, and each voice's own messages in order.
        this.steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        this
    }

    /// Every packet that is due up to `to` and was not taken yet, in time order.
    pub fn due(&mut self, to: Seconds) -> Vec<Timed<Vec<u8>>> {
        let mut out = Vec::new();
        while let Some(&(at, step)) = self.steps.get(self.next).filter(|s| s.0 <= to.0) {
            self.next += 1;
            let bytes = match step {
                OscStep::Start(voice) => self.start(voice),
                OscStep::Move(voice, n) => self.move_to(voice, n),
                OscStep::End(voice) => self.end(voice),
                OscStep::Earcon(n) => self.earcons.get(n).cloned(),
            };
            out.extend(bytes.map(|message| Timed {
                at: Seconds(at),
                message,
            }));
        }
        out
    }

    fn address(&self, voice: &Voice, param: &str) -> Option<String> {
        Some(osc_address(self.tracks.get(voice.track)?, param))
    }

    fn start(&mut self, voice: usize) -> Option<Vec<u8>> {
        let track = self.voices.get(voice)?.track;
        let slot = self.free(track);
        self.held.push((voice, slot));
        let voice = self.voices.get(voice)?;
        match voice.duration {
            Some(duration) => packet(
                self.address(voice, "note")?,
                vec![
                    slot_arg(slot),
                    f(voice.first.hz),
                    f(voice.first.gain),
                    f(voice.first.pan),
                    f(duration),
                ],
            ),
            None => self.glide(voice, slot, voice.first),
        }
    }

    /// The lowest slot of `track` that no voice holds.
    fn free(&self, track: usize) -> usize {
        let taken: BTreeSet<usize> = self
            .held
            .iter()
            .filter(|(voice, _)| self.voices.get(*voice).is_some_and(|v| v.track == track))
            .map(|(_, slot)| *slot)
            .collect();
        // One of the first `len + 1` is free.
        (0..=taken.len())
            .find(|slot| !taken.contains(slot))
            .unwrap_or_default()
    }

    fn glide(&self, voice: &Voice, slot: usize, point: Point) -> Option<Vec<u8>> {
        packet(
            self.address(voice, "glide")?,
            vec![
                slot_arg(slot),
                f(point.hz),
                f(point.gain),
                f(point.pan),
                f(point.brightness),
            ],
        )
    }

    fn move_to(&self, voice: usize, n: usize) -> Option<Vec<u8>> {
        let &(_, slot) = self.held.iter().find(|(held, _)| *held == voice)?;
        let voice = self.voices.get(voice)?;
        self.glide(voice, slot, *voice.moves.get(n)?)
    }

    /// The receiver was told that playback stands still or jumps, and ends every note itself.
    pub fn silence(&mut self) {
        self.held.clear();
    }

    /// Goes to `to`: what begins there or later is still to come. After [`Self::silence`].
    pub fn seek(&mut self, to: Seconds) {
        self.next = self.steps.partition_point(|step| step.0 < to.0);
    }

    /// The packets that start the glides again that go on at `at`, after Play or a seek.
    pub fn resume(&mut self, at: Seconds) -> Vec<Vec<u8>> {
        let begun = self.steps.get(..self.next).unwrap_or_default();
        let going_on: Vec<usize> = begun
            .iter()
            .filter_map(|(_, step)| match step {
                OscStep::Start(voice) => Some(*voice),
                _ => None,
            })
            .filter(|voice| !self.held.iter().any(|(held, _)| held == voice))
            .filter(|voice| self.voices.get(*voice).is_some_and(|v| v.resumes(at.0)))
            .collect();
        going_on
            .into_iter()
            .filter_map(|id| {
                let slot = self.free(self.voices.get(id)?.track);
                self.held.push((id, slot));
                let voice = self.voices.get(id)?;
                self.glide(voice, slot, voice.point_at(at.0))
            })
            .collect()
    }

    fn end(&mut self, voice: usize) -> Option<Vec<u8>> {
        let position = self.held.iter().position(|(held, _)| *held == voice)?;
        let (_, slot) = self.held.remove(position);
        let voice = self.voices.get(voice)?;
        packet(self.address(voice, "off")?, vec![slot_arg(slot)])
    }
}
