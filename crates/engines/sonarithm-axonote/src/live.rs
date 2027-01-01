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
//! breakpoint, and channel volume and pan where they changed, and retrigger past ±[`BEND_RANGE_SEMITONES`](crate::mpe::BEND_RANGE_SEMITONES). At most 15 notes can sound at
//! once on one port. A compiled Score that needs more is refused (`SNR-ENG-520`), as for a
//! `SoundFont` track; live streams, which cannot be checked ahead, steal the oldest note and
//! the host reports `SNR-ENG-540` once per track per session ([`Overflow`]).

use std::collections::BTreeSet;
use std::fmt::Write as _;

use rosc::{OscMessage, OscPacket, OscType};
use sonarithm_core::diagnostic::Diagnostic;
use sonarithm_core::ids::TrackId;
use sonarithm_core::score::Score;
use sonarithm_core::units::Seconds;

use crate::codes;
use crate::mpe::{
    CHANNELS, CONTROL, DATA_ENTRY, DATA_ENTRY_FINE, RPN_COARSE, RPN_FINE, bend_range_coarse,
};
use crate::soundfont::POLYPHONY;

mod voices;

pub use voices::{MidiVoices, OscVoices};

/// Later than every event.
const WHOLE_SCORE: Seconds = Seconds(f64::INFINITY);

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

/// Every OSC packet of `score` (interface version 1), in time order: notes, their ends,
/// glide breakpoints and earcons, per track. Transport packets come from the host
/// ([`osc_transport`]).
#[must_use]
pub fn osc_schedule(score: &Score) -> Vec<Timed<Vec<u8>>> {
    OscVoices::new(score).due(WHOLE_SCORE)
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

/// Every MIDI message of `score` for one port, in time order, with one channel per
/// sounding note (MPE-style, SDR-10). Earcons, speech and audification are not sent.
///
/// # Errors
///
/// With [`Overflow::Refuse`], the `SNR-ENG-520` diagnostic when more than 15 notes sound at
/// once across the Score's tracks.
pub fn midi_schedule(score: &Score, overflow: Overflow) -> Result<MidiSchedule, Box<Diagnostic>> {
    let mut voices = match overflow {
        Overflow::Refuse => MidiVoices::for_score(score)?,
        Overflow::Steal => MidiVoices::for_stream(score),
    };
    Ok(MidiSchedule {
        events: voices.due(WHOLE_SCORE),
        stolen: voices.stolen().clone(),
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
