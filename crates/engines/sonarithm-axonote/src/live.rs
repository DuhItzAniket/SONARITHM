// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Live output encoding (C04-T06, 07 AXONOTE `midi` and `osc`): a Score as time-ordered
//! OSC packets and MIDI messages, for a host to send as playback passes each time. Pure:
//! no port, socket or clock here; `sonarithm-axonote-live` sends them, from a control
//! thread and only after an explicit user action (ADR-0012).
//!
//! **OSC, version 1.** Addresses start with [`OSC_PREFIX`] (`/sonarithm/v1`), so the
//! interface the C04-T08 recipes document can change later under a new version:
//!
//! | Address | Arguments | When |
//! |---|---|---|
//! | `/sonarithm/v1/<track>/note` | slot `i`, frequency Hz `f`, gain `f`, pan `f`, duration s `f` | a note starts |
//! | `/sonarithm/v1/<track>/off` | slot `i` | a note or glide ends |
//! | `/sonarithm/v1/<track>/glide` | slot `i`, frequency Hz `f`, gain `f`, pan `f`, brightness `f` | each glide breakpoint |
//! | `/sonarithm/v1/<track>/earcon` | kind `s` | an earcon |
//! | `/sonarithm/v1/transport` | state `s` (`play`, `pause`, `stop`, `seek`), position s `f` | the transport changes |
//!
//! Gain is linear (track and note gain), pan is in [−1, 1] (track and note pan, clamped),
//! and a slot is the lowest one free on the track when the note starts. A track ID keeps
//! ASCII letters, digits, `-`, `_` and `.`; anything else becomes `%XX` (its UTF-8 bytes in
//! hex), so an address never holds an OSC pattern character.
//!
//! **MIDI.** One channel per sounding note across the whole Score ([`crate::mpe`]), so
//! every pitch stays continuous through pitch bend (SDR-10); glides move the bend at each
//! breakpoint and retrigger past ±[`BEND_RANGE_SEMITONES`]. At most 15 notes can sound at
//! once on one port. A compiled Score that needs more is refused (`SNR-ENG-520`), as for a
//! `SoundFont` track; live streams, which cannot be checked ahead, steal the oldest note and
//! the host reports `SNR-ENG-540` once per track per session ([`Overflow`]).

use std::collections::BTreeSet;
use std::fmt::Write as _;

use rosc::{OscMessage, OscPacket, OscType};
use sonarithm_core::diagnostic::{Diagnostic, SpecPointer};
use sonarithm_core::ids::TrackId;
use sonarithm_core::score::{Score, ScoreEvent, ScoreTrack};
use sonarithm_core::units::{Cents, Db, Pan, Seconds};

use crate::codes;
use crate::mpe::{
    BEND_RANGE_SEMITONES, CHANNELS, CONTROL, DATA_ENTRY, DATA_ENTRY_FINE, PAN, PAN_FINE,
    PITCH_BEND, RPN_COARSE, RPN_FINE, VELOCITY, VOLUME, VOLUME_FINE, bend_range_coarse, bend_value,
    key_for, midi_note, pan_value, volume_value,
};
use crate::soundfont::POLYPHONY;

/// The OSC address prefix of interface version 1.
pub const OSC_PREFIX: &str = "/sonarithm/v1";

/// A message to send when playback reaches `at` (Score seconds).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Timed<T> {
    /// The Score time.
    pub at: Seconds,
    /// The message.
    pub message: T,
}

/// A transport change, announced over OSC.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Transport {
    /// Playback started or resumed at a position.
    Play(Seconds),
    /// Playback paused at a position.
    Pause(Seconds),
    /// Playback stopped.
    Stop,
    /// The position jumped.
    Seek(Seconds),
}

/// What MIDI output does when more notes sound at once than it has channels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Overflow {
    /// Refuse the whole Score with `SNR-ENG-520`: for a compiled Score, which can be
    /// checked before anything plays.
    Refuse,
    /// Release the oldest sounding note to make room, and list its track in
    /// [`MidiSchedule::stolen`]: for live streams, which cannot be checked ahead. The host
    /// reports [`stolen_warning`] once per track per session.
    Steal,
}

/// A Score's MIDI messages, in time order, for one output port.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct MidiSchedule {
    /// Each three-byte MIDI message and when to send it.
    pub events: Vec<Timed<[u8; 3]>>,
    /// Tracks that had a note released early to make room ([`Overflow::Steal`]).
    pub stolen: BTreeSet<TrackId>,
}

/// The OSC address of `param` on `track`.
#[must_use]
pub fn osc_address(track: &TrackId, param: &str) -> String {
    let mut address = format!("{OSC_PREFIX}/");
    for byte in track.as_str().bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.') {
            address.push(char::from(byte));
        } else {
            let _ = write!(address, "%{byte:02X}");
        }
    }
    address.push('/');
    address.push_str(param);
    address
}

fn packet(addr: String, args: Vec<OscType>) -> Option<Vec<u8>> {
    rosc::encoder::encode(&OscPacket::Message(OscMessage { addr, args })).ok()
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "OSC floats are 32-bit; Score values are well inside f32's range"
)]
fn f(x: f64) -> OscType {
    OscType::Float(x as f32)
}

fn slot_arg(slot: usize) -> OscType {
    OscType::Int(i32::try_from(slot).unwrap_or(i32::MAX))
}

/// The OSC packet for a transport change.
#[must_use]
pub fn osc_transport(change: Transport) -> Vec<u8> {
    let (state, at) = match change {
        Transport::Play(at) => ("play", at.0),
        Transport::Pause(at) => ("pause", at.0),
        Transport::Stop => ("stop", 0.0),
        Transport::Seek(at) => ("seek", at.0),
    };
    packet(
        format!("{OSC_PREFIX}/transport"),
        vec![OscType::String(state.to_owned()), f(at)],
    )
    .unwrap_or_default()
}

/// One sounding voice of a track: a note, or a glide's contour.
struct Voice {
    track: usize,
    start: f64,
    end: f64,
    /// Breakpoints after the start: (time, frequency Hz, gain, pan, brightness).
    moves: Vec<(f64, f64, f64, f64, f64)>,
    /// At the start: frequency Hz, gain, pan, brightness.
    first: (f64, f64, f64, f64),
    /// A note's duration, for OSC `note`; `None` for a glide.
    duration: Option<f64>,
}

fn voices(track_index: usize, track: &ScoreTrack) -> Vec<Voice> {
    let gain_of = |db: Db| Db(track.gain.0 + db.0).to_gain();
    let pan_of = |pan: Pan| Pan::clamped(track.pan.0 + pan.0).0;
    let hz = |cents: Cents| cents.to_hz().0;
    let mut out = Vec::new();
    for event in &track.events {
        match event {
            ScoreEvent::Note(note) => out.push(Voice {
                track: track_index,
                start: note.t.0,
                end: note.t.0 + note.dur.0,
                moves: Vec::new(),
                first: (
                    hz(note.pitch),
                    gain_of(note.gain),
                    pan_of(note.pan),
                    note.timbre.brightness,
                ),
                duration: Some(note.dur.0),
            }),
            ScoreEvent::Glide(glide) => {
                let mut points = glide.curve.iter();
                let Some(first) = points.next() else {
                    continue;
                };
                out.push(Voice {
                    track: track_index,
                    start: glide.t0.0,
                    end: glide.t1.0,
                    moves: points
                        .map(|p| {
                            (
                                p.t.0,
                                hz(p.pitch),
                                gain_of(p.gain),
                                pan_of(p.pan),
                                p.brightness,
                            )
                        })
                        .collect(),
                    first: (
                        hz(first.pitch),
                        gain_of(first.gain),
                        pan_of(first.pan),
                        first.brightness,
                    ),
                    duration: None,
                });
            }
            _ => {}
        }
    }
    out
}

/// Adds `message` at `at` with a sequence number, so equal times keep their order.
fn push<T>(out: &mut Vec<(f64, usize, T)>, at: f64, message: T) {
    let sequence = out.len();
    out.push((at, sequence, message));
}

fn sorted<T>(mut out: Vec<(f64, usize, T)>) -> Vec<Timed<T>> {
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    out.into_iter()
        .map(|(at, _, message)| Timed {
            at: Seconds(at),
            message,
        })
        .collect()
}

/// Every OSC packet of `score` (interface version 1), in time order: notes, their ends,
/// glide breakpoints and earcons, per track. Transport packets come from the host
/// ([`osc_transport`]).
#[must_use]
pub fn osc_schedule(score: &Score) -> Vec<Timed<Vec<u8>>> {
    let mut out = Vec::new();
    for (index, track) in score.tracks.iter().enumerate() {
        // Slots by start time; an end at the same time as a start frees its slot first.
        let mut voices = voices(index, track);
        voices.sort_by(|a, b| a.start.total_cmp(&b.start));
        let mut ends: Vec<f64> = Vec::new();
        for voice in &voices {
            let slot = ends
                .iter()
                .position(|end| *end <= voice.start)
                .unwrap_or_else(|| {
                    ends.push(0.0);
                    ends.len() - 1
                });
            if let Some(end) = ends.get_mut(slot) {
                *end = voice.end;
            }
            let (hz, gain, pan, brightness) = voice.first;
            let start = match voice.duration {
                Some(duration) => packet(
                    osc_address(&track.id, "note"),
                    vec![slot_arg(slot), f(hz), f(gain), f(pan), f(duration)],
                ),
                None => packet(
                    osc_address(&track.id, "glide"),
                    vec![slot_arg(slot), f(hz), f(gain), f(pan), f(brightness)],
                ),
            };
            if let Some(bytes) = start {
                push(&mut out, voice.start, bytes);
            }
            for &(at, hz, gain, pan, brightness) in &voice.moves {
                if let Some(bytes) = packet(
                    osc_address(&track.id, "glide"),
                    vec![slot_arg(slot), f(hz), f(gain), f(pan), f(brightness)],
                ) {
                    push(&mut out, at, bytes);
                }
            }
            if let Some(bytes) = packet(osc_address(&track.id, "off"), vec![slot_arg(slot)]) {
                push(&mut out, voice.end, bytes);
            }
        }
        for event in &track.events {
            if let ScoreEvent::Earcon(earcon) = event {
                let kind = format!("{:?}", earcon.kind).to_lowercase();
                if let Some(bytes) = packet(
                    osc_address(&track.id, "earcon"),
                    vec![OscType::String(kind)],
                ) {
                    push(&mut out, earcon.t.0, bytes);
                }
            }
        }
    }
    sorted(out)
}

/// A MIDI message as three bytes; every value is already in 0 ..= 127 or a status byte.
fn midi(status: i32, data1: i32, data2: i32) -> [u8; 3] {
    let byte = |x: i32| u8::try_from(x.clamp(0, 255)).unwrap_or(0);
    [byte(status), byte(data1 & 0x7F), byte(data2 & 0x7F)]
}

/// The messages that set every channel's pitch-bend range (RPN 0) before playback.
#[must_use]
pub fn midi_setup() -> Vec<[u8; 3]> {
    let mut out = Vec::new();
    for channel in CHANNELS {
        let status = CONTROL | channel;
        out.push(midi(status, RPN_COARSE, 0));
        out.push(midi(status, RPN_FINE, 0));
        out.push(midi(status, DATA_ENTRY, bend_range_coarse()));
        out.push(midi(status, DATA_ENTRY_FINE, 0));
        out.push(midi(status, RPN_COARSE, 127));
        out.push(midi(status, RPN_FINE, 127));
    }
    out
}

/// "All notes off" (CC 123) on every channel: sent on pause, seek, stop and close.
#[must_use]
pub fn midi_all_notes_off() -> Vec<[u8; 3]> {
    CHANNELS
        .iter()
        .map(|channel| midi(CONTROL | channel, 123, 0))
        .collect()
}

/// The messages that start a note on `channel` (an index into `CHANNELS`): volume, pan,
/// bend, note on. Returns the key.
fn note_on(
    out: &mut Vec<(f64, usize, [u8; 3])>,
    at: f64,
    channel: i32,
    start: (f64, f64, f64),
) -> Option<i32> {
    let (hz, gain, pan) = start;
    let note = midi_note(hz)?;
    let key = key_for(note);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "gains and pans are f32 in the encoders"
    )]
    let (volume, pan) = (volume_value(gain as f32), pan_value(pan as f32));
    push(out, at, midi(CONTROL | channel, VOLUME, volume >> 7));
    push(out, at, midi(CONTROL | channel, VOLUME_FINE, volume & 0x7F));
    push(out, at, midi(CONTROL | channel, PAN, pan >> 7));
    push(out, at, midi(CONTROL | channel, PAN_FINE, pan & 0x7F));
    let bend = bend_value(note - f64::from(key));
    push(out, at, midi(PITCH_BEND | channel, bend & 0x7F, bend >> 7));
    push(out, at, midi(0x90 | channel, key, VELOCITY));
    Some(key)
}

/// A voice holding a channel.
struct Held {
    voice: usize,
    channel: usize,
    key: i32,
    start: f64,
}

/// The channels' state while scheduling: what each holds and when each was released.
struct Channels {
    held: Vec<Held>,
    /// When each channel was last released, by `tick`; 0 for never.
    released: [u64; POLYPHONY],
    tick: u64,
}

impl Channels {
    /// Releases the voice at `position` at `at`, sending its note off.
    fn release(&mut self, position: usize, at: f64, out: &mut Vec<(f64, usize, [u8; 3])>) {
        if position >= self.held.len() {
            return;
        }
        let gone = self.held.remove(position);
        if let Some(&channel) = CHANNELS.get(gone.channel) {
            push(out, at, midi(0x80 | channel, gone.key, 0));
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

/// What happens at one time: a voice starts, moves or ends.
#[derive(Clone, Copy)]
enum Step {
    End(usize),
    Move(usize, usize),
    Start(usize),
}

/// Every MIDI message of `score` for one port, in time order, with one channel per
/// sounding note (MPE-style, SDR-10). Earcons, speech and audification are not sent.
///
/// # Errors
///
/// With [`Overflow::Refuse`], the `SNR-ENG-520` diagnostic when more than 15 notes sound at
/// once across the Score's tracks.
#[expect(
    clippy::too_many_lines,
    reason = "one pass over the time-ordered steps keeps the channel bookkeeping in one place"
)]
pub fn midi_schedule(score: &Score, overflow: Overflow) -> Result<MidiSchedule, Box<Diagnostic>> {
    let all: Vec<Voice> = score
        .tracks
        .iter()
        .enumerate()
        .flat_map(|(index, track)| voices(index, track))
        .collect();
    let mut steps: Vec<(f64, u8, usize, Step)> = Vec::new();
    for (index, voice) in all.iter().enumerate() {
        steps.push((voice.start, 1, index, Step::Start(index)));
        for (n, &(at, ..)) in voice.moves.iter().enumerate() {
            steps.push((at, 2, index, Step::Move(index, n)));
        }
        steps.push((voice.end, 0, index, Step::End(index)));
    }
    // Ends before starts at equal times, so back-to-back notes share no instant.
    steps.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut out = Vec::new();
    let mut channels = Channels {
        held: Vec::new(),
        released: [0; POLYPHONY],
        tick: 1,
    };
    let mut stolen = BTreeSet::new();
    for (at, _, _, step) in steps {
        match step {
            Step::End(voice) => {
                if let Some(position) = channels.held.iter().position(|h| h.voice == voice) {
                    channels.release(position, at, &mut out);
                }
            }
            Step::Move(voice, n) => {
                let (Some(position), Some(&(_, hz, gain, pan, _))) = (
                    channels.held.iter().position(|h| h.voice == voice),
                    all.get(voice).and_then(|v| v.moves.get(n)),
                ) else {
                    continue;
                };
                let Some(note) = midi_note(hz) else { continue };
                let (key, channel_index) = match channels.held.get(position) {
                    Some(h) => (h.key, h.channel),
                    None => continue,
                };
                let Some(&channel) = CHANNELS.get(channel_index) else {
                    continue;
                };
                let offset = note - f64::from(key);
                if offset.abs() <= BEND_RANGE_SEMITONES {
                    let bend = bend_value(offset);
                    push(
                        &mut out,
                        at,
                        midi(PITCH_BEND | channel, bend & 0x7F, bend >> 7),
                    );
                } else {
                    push(&mut out, at, midi(0x80 | channel, key, 0));
                    if let Some(key) = note_on(&mut out, at, channel, (hz, gain, pan))
                        && let Some(h) = channels.held.get_mut(position)
                    {
                        h.key = key;
                    }
                }
            }
            Step::Start(voice) => {
                let Some(v) = all.get(voice) else { continue };
                if channels.held.len() >= POLYPHONY {
                    match overflow {
                        Overflow::Refuse => {
                            return Err(Box::new(
                                Diagnostic::new(
                                    &codes::SOUNDFONT_POLYPHONY,
                                    format!(
                                        "More than {POLYPHONY} notes sound at once at {at:.3} s across the Score's tracks, more than one MIDI port has channels for."
                                    ),
                                )
                                .at(SpecPointer::root().key("tracks")),
                            ));
                        }
                        Overflow::Steal => {
                            let oldest = channels
                                .held
                                .iter()
                                .enumerate()
                                .min_by(|a, b| a.1.start.total_cmp(&b.1.start).then(a.0.cmp(&b.0)))
                                .map(|(position, _)| position);
                            if let Some(position) = oldest {
                                if let Some(track) = channels
                                    .held
                                    .get(position)
                                    .and_then(|h| all.get(h.voice))
                                    .and_then(|v| score.tracks.get(v.track))
                                {
                                    stolen.insert(track.id.clone());
                                }
                                channels.release(position, at, &mut out);
                            }
                        }
                    }
                }
                let free = channels.free();
                let (Some(channel_index), Some(&channel)) =
                    (free, free.and_then(|c| CHANNELS.get(c)))
                else {
                    continue;
                };
                let (hz, gain, pan, _) = v.first;
                if let Some(key) = note_on(&mut out, at, channel, (hz, gain, pan)) {
                    channels.held.push(Held {
                        voice,
                        channel: channel_index,
                        key,
                        start: at,
                    });
                }
            }
        }
    }
    Ok(MidiSchedule {
        events: sorted(out),
        stolen,
    })
}

/// The `SNR-ENG-540` warning for `track`, which had a note released early on live MIDI
/// output ([`Overflow::Steal`]). Hosts report it once per track per session.
#[must_use]
pub fn stolen_warning(track: &TrackId) -> Diagnostic {
    Diagnostic::new(
        &codes::LIVE_MIDI_STOLE,
        format!(
            "Track `{}`: more than {POLYPHONY} notes sounded at once on live MIDI output, so the oldest was released early.",
            track.as_str()
        ),
    )
}

#[cfg(test)]
mod tests;
