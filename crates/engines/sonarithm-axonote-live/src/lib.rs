// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! AXONOTE's live sinks (C04-T06, 02 §2): MIDI output ports (feature `midi`, midir) and
//! an OSC UDP socket (feature `osc`). The engine crate encodes
//! ([`sonarithm_axonote::live`]); this crate only does device and socket I/O, and builds
//! for desktop targets only.
//!
//! **Never on the audio thread.** A [`LivePlayer`] is advanced from the host's control
//! loop with the player's transport position (06 §4 telemetry); it sends every message
//! whose Score time has passed. The audio callback is never touched.
//!
//! **Consent (ADR-0012, amendment 2026-12-07).** An OSC socket exists only after
//! [`OscSink::open`], which takes a [`Consent`]. A host makes a `Consent` only in direct
//! response to an explicit user action: the CLI's `--osc` flag, or the desktop's consent
//! prompt (C04-T09). There is no default destination; the destination is exactly what the
//! user typed, a non-loopback host is named back to the user (see
//! [`OscSink::is_loopback`]), and nothing is logged. MIDI ports are local devices, but they
//! too open only on an explicit user action, never from a spec.
//!
//! ```compile_fail
//! // Without a `Consent` there is no way to open a socket.
//! let sink = sonarithm_axonote_live::OscSink::open("127.0.0.1:9000");
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::collections::BTreeSet;
#[cfg(feature = "osc")]
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

use sonarithm_axonote::live::{
    MidiVoices, OscVoices, Transport, midi_all_notes_off, midi_setup, osc_transport, stolen_warning,
};
use sonarithm_core::Diagnostic;
use sonarithm_core::ids::TrackId;
use sonarithm_core::score::Score;
use sonarithm_core::units::Seconds;

/// Proof that the user asked for live output, made only in direct response to their
/// explicit action (a command-line flag they typed, or a consent prompt they answered).
/// It carries no data and cannot be stored in a spec or project.
#[derive(Debug)]
#[non_exhaustive]
pub struct Consent;

impl Consent {
    /// The user's consent, given by the action the host is handling now. Call it only in
    /// the code path of that action, never from configuration, a spec or a project
    /// (ADR-0012).
    #[must_use]
    pub fn from_user_action() -> Self {
        Self
    }
}

/// Why a live sink could not be opened or used. Messages name what the user typed, never
/// a path.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LiveError {
    /// The OSC destination is not an IP address and port (`127.0.0.1:9000`,
    /// `[::1]:9000`) or `localhost:<port>`. Host names are not looked up, so no DNS
    /// request is made.
    #[error("`{0}` is not an address and port such as 127.0.0.1:9000")]
    Destination(String),
    /// The system does not let a program send there: a firewall, or an address that stands
    /// for a whole network. Sending to such an address needs an option of the socket
    /// (`SO_BROADCAST`) that is never set here.
    #[error("the system does not allow sending there")]
    NotAllowed,
    /// The socket or port could not be opened or written.
    #[error("{0}")]
    Io(String),
    /// No MIDI output port has this name or number.
    #[error("no MIDI output port is called `{0}`; `sonarithm devices --midi` lists them")]
    NoPort(String),
}

/// Where OSC would be sent, read from what the user typed. Nothing is opened and no name is
/// looked up, so a host can describe the destination in its question before any consent.
#[cfg(feature = "osc")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Destination(SocketAddr);

#[cfg(feature = "osc")]
impl Destination {
    /// Reads an IP address and port, or `localhost:<port>`.
    ///
    /// # Errors
    ///
    /// [`LiveError::Destination`] for anything else.
    pub fn parse(text: &str) -> Result<Self, LiveError> {
        parse_destination(text).map(Self)
    }

    /// Whether it is this computer.
    #[must_use]
    pub fn is_loopback(&self) -> bool {
        self.0.ip().to_canonical().is_loopback()
    }

    /// Whether it names one computer and a port of it: not port 0, no unspecified address,
    /// and none that reaches many (multicast, broadcast), which a question about one
    /// receiver would not tell. The broadcast address of a single network cannot be told
    /// from its text; the system refuses to send there.
    #[must_use]
    pub fn is_one_receiver(&self) -> bool {
        let ip = self.0.ip().to_canonical();
        let many = ip.is_multicast() || ip == IpAddr::V4(Ipv4Addr::BROADCAST);
        self.0.port() != 0 && !ip.is_unspecified() && !many
    }
}

#[cfg(feature = "osc")]
impl std::fmt::Display for Destination {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// An OSC destination over UDP, opened with the user's consent.
#[cfg(feature = "osc")]
#[derive(Debug)]
pub struct OscSink {
    socket: UdpSocket,
    destination: SocketAddr,
}

#[cfg(feature = "osc")]
impl OscSink {
    /// Opens a UDP socket that sends to `destination`, exactly as the user typed it: an IP
    /// address and port, or `localhost:<port>`. The socket is created here and nowhere
    /// else.
    ///
    /// # Errors
    ///
    /// [`LiveError::Destination`] for anything else (no host name is looked up), or
    /// [`LiveError::Io`] when the socket cannot be opened.
    pub fn open(destination: &str, _consent: Consent) -> Result<Self, LiveError> {
        let address = parse_destination(destination)?;
        let local: SocketAddr = if address.is_ipv4() {
            (Ipv4Addr::UNSPECIFIED, 0).into()
        } else {
            (IpAddr::from([0_u16; 8]), 0).into()
        };
        let socket = UdpSocket::bind(local).map_err(|err| LiveError::Io(err.to_string()))?;
        socket.connect(address).map_err(|err| failed(&err))?;
        Ok(Self {
            socket,
            destination: address,
        })
    }

    /// Whether the destination is this machine. A host names any other destination back
    /// to the user when asking for consent (as B06-T06 does for network paths).
    #[must_use]
    pub fn is_loopback(&self) -> bool {
        self.destination.ip().is_loopback()
    }

    /// Sends one packet.
    ///
    /// UDP has no connection, so nobody need listen yet: that an earlier packet found no
    /// receiver, which some systems report with the next one, is no error. The packets go
    /// on, and a program that starts later gets the rest.
    ///
    /// # Errors
    ///
    /// [`LiveError::Io`] when the send fails.
    pub fn send(&self, packet: &[u8]) -> Result<(), LiveError> {
        let sent = match self.socket.send(packet) {
            // The report took the place of this packet: send it once more.
            Err(err) if nobody_listens(&err) => self.socket.send(packet),
            sent => sent,
        };
        match sent {
            Err(err) if !nobody_listens(&err) => Err(failed(&err)),
            _ => Ok(()),
        }
    }
}

#[cfg(feature = "osc")]
fn failed(err: &std::io::Error) -> LiveError {
    if err.kind() == std::io::ErrorKind::PermissionDenied {
        LiveError::NotAllowed
    } else {
        LiveError::Io(err.to_string())
    }
}

/// Whether `err` only says that an earlier packet found nobody at the port.
#[cfg(feature = "osc")]
fn nobody_listens(err: &std::io::Error) -> bool {
    matches!(
        err.kind(),
        std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::ConnectionReset
    )
}

/// `destination` as a socket address, without any name lookup.
#[cfg(feature = "osc")]
fn parse_destination(destination: &str) -> Result<SocketAddr, LiveError> {
    let wrong = || LiveError::Destination(destination.to_owned());
    if let Ok(address) = destination.parse::<SocketAddr>() {
        return Ok(address);
    }
    let port = destination
        .strip_prefix("localhost:")
        .ok_or_else(wrong)?
        .parse::<u16>()
        .map_err(|_| wrong())?;
    Ok((Ipv4Addr::LOCALHOST, port).into())
}

/// A MIDI output port.
#[cfg(feature = "midi")]
pub struct MidiSink {
    connection: midir::MidiOutputConnection,
}

#[cfg(feature = "midi")]
impl std::fmt::Debug for MidiSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MidiSink").finish_non_exhaustive()
    }
}

#[cfg(feature = "midi")]
impl MidiSink {
    /// The names of the MIDI output ports, in the system's order.
    ///
    /// # Errors
    ///
    /// [`LiveError::Io`] when the system's MIDI service cannot be reached.
    pub fn ports() -> Result<Vec<String>, LiveError> {
        let output =
            midir::MidiOutput::new("SONARITHM").map_err(|err| LiveError::Io(err.to_string()))?;
        Ok(output
            .ports()
            .iter()
            .map(|port| output.port_name(port).unwrap_or_default())
            .collect())
    }

    /// Opens the output port named `port`, or numbered `port` (from 0) in [`ports`]'s
    /// order, at the user's explicit request.
    ///
    /// # Errors
    ///
    /// [`LiveError::NoPort`] when no port matches, or [`LiveError::Io`].
    ///
    /// [`ports`]: MidiSink::ports
    pub fn open(port: &str) -> Result<Self, LiveError> {
        let output =
            midir::MidiOutput::new("SONARITHM").map_err(|err| LiveError::Io(err.to_string()))?;
        let ports = output.ports();
        let found = ports
            .iter()
            .enumerate()
            .find(|(index, candidate)| {
                port.parse::<usize>().ok() == Some(*index)
                    || output
                        .port_name(candidate)
                        .is_ok_and(|name| name.eq_ignore_ascii_case(port))
            })
            .map(|(_, candidate)| candidate.clone())
            .ok_or_else(|| LiveError::NoPort(port.to_owned()))?;
        Self::connect(output, &found)
    }

    /// Opens port number `index` of [`ports`], at the user's explicit request, if it still
    /// has the `name` it had in the list they chose from. A device that was plugged in or
    /// out meanwhile moves the others, and must not get what was meant for one of them.
    ///
    /// # Errors
    ///
    /// [`LiveError::NoPort`] when the port there has another name, or [`LiveError::Io`].
    ///
    /// [`ports`]: MidiSink::ports
    pub fn open_listed(index: usize, name: &str) -> Result<Self, LiveError> {
        let output =
            midir::MidiOutput::new("SONARITHM").map_err(|err| LiveError::Io(err.to_string()))?;
        let port = output
            .ports()
            .into_iter()
            .nth(index)
            .filter(|port| output.port_name(port).unwrap_or_default() == name)
            .ok_or_else(|| LiveError::NoPort(name.to_owned()))?;
        Self::connect(output, &port)
    }

    fn connect(output: midir::MidiOutput, port: &midir::MidiOutputPort) -> Result<Self, LiveError> {
        let connection = output
            .connect(port, "SONARITHM live")
            .map_err(|err| LiveError::Io(err.to_string()))?;
        Ok(Self { connection })
    }

    /// Sends one MIDI message.
    ///
    /// # Errors
    ///
    /// [`LiveError::Io`] when the send fails.
    pub fn send(&mut self, message: &[u8]) -> Result<(), LiveError> {
        self.connection
            .send(message)
            .map_err(|err| LiveError::Io(err.to_string()))
    }
}

/// Where a [`LivePlayer`] sends: implemented by the sinks, and by tests.
pub trait LiveOutput {
    /// Sends one OSC packet.
    ///
    /// # Errors
    ///
    /// A [`LiveError`] when sending fails.
    fn osc(&mut self, packet: &[u8]) -> Result<(), LiveError>;

    /// Sends one MIDI message.
    ///
    /// # Errors
    ///
    /// A [`LiveError`] when sending fails.
    fn midi(&mut self, message: &[u8; 3]) -> Result<(), LiveError>;
}

/// The sinks the user opened; either may be absent.
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct Sinks {
    /// The OSC destination, if the user gave one.
    #[cfg(feature = "osc")]
    pub osc: Option<OscSink>,
    /// The MIDI port, if the user chose one.
    #[cfg(feature = "midi")]
    pub midi: Option<MidiSink>,
}

impl LiveOutput for Sinks {
    fn osc(&mut self, packet: &[u8]) -> Result<(), LiveError> {
        #[cfg(feature = "osc")]
        if let Some(sink) = &self.osc {
            return sink.send(packet);
        }
        let _ = packet;
        Ok(())
    }

    fn midi(&mut self, message: &[u8; 3]) -> Result<(), LiveError> {
        #[cfg(feature = "midi")]
        if let Some(sink) = &mut self.midi {
            return sink.send(message);
        }
        let _ = message;
        Ok(())
    }
}

/// One Score's live output, advanced from the host's control loop with the transport's
/// position. Sends OSC transport packets on play, pause, seek and stop, and MIDI "all notes
/// off" whenever playback stops or jumps.
#[derive(Debug)]
pub struct LivePlayer {
    osc: OscVoices,
    /// `None` when only OSC is sent.
    midi: Option<MidiVoices>,
    position: Seconds,
    playing: bool,
    warned: BTreeSet<TrackId>,
}

impl LivePlayer {
    /// The live output of a compiled Score. More than 15 notes at once is refused before
    /// anything plays (`SNR-ENG-520`), as for a `SoundFont` track.
    ///
    /// # Errors
    ///
    /// The `SNR-ENG-520` diagnostic.
    pub fn for_score(score: &Score) -> Result<Self, Box<Diagnostic>> {
        Ok(Self::new(
            OscVoices::new(score),
            Some(MidiVoices::for_score(score)?),
        ))
    }

    /// The live output of a compiled Score over OSC alone, which has no limit to the notes
    /// that sound at once. A MIDI output gets nothing from it.
    #[must_use]
    pub fn for_osc(score: &Score) -> Self {
        Self::new(OscVoices::new(score), None)
    }

    /// The live output of a live or monitoring stream's Score, which cannot be checked
    /// ahead: past 15 notes at once the oldest is released, and [`LivePlayer::warnings`]
    /// reports `SNR-ENG-540` once per track per session.
    #[must_use]
    pub fn for_stream(score: &Score) -> Self {
        Self::new(OscVoices::new(score), Some(MidiVoices::for_stream(score)))
    }

    fn new(osc: OscVoices, midi: Option<MidiVoices>) -> Self {
        Self {
            osc,
            midi,
            position: Seconds(0.0),
            playing: false,
            warned: BTreeSet::new(),
        }
    }

    /// The `SNR-ENG-540` warnings not reported yet this session, one per track, for notes that
    /// were released early until now.
    pub fn warnings(&mut self) -> Vec<Diagnostic> {
        let fresh: Vec<TrackId> = self
            .midi
            .iter()
            .flat_map(MidiVoices::stolen)
            .filter(|track| !self.warned.contains(*track))
            .cloned()
            .collect();
        fresh
            .into_iter()
            .map(|track| {
                let warning = stolen_warning(&track);
                self.warned.insert(track);
                warning
            })
            .collect()
    }

    /// Sets each MIDI channel's bend range; call once after opening the sinks.
    ///
    /// # Errors
    ///
    /// The first send error.
    pub fn start(&mut self, out: &mut dyn LiveOutput) -> Result<(), LiveError> {
        Self::set_up(out)
    }

    /// As [`Self::start`], for a host that opens an output before there is a Score.
    ///
    /// # Errors
    ///
    /// The first send error.
    pub fn set_up(out: &mut dyn LiveOutput) -> Result<(), LiveError> {
        for message in midi_setup() {
            out.midi(&message)?;
        }
        Ok(())
    }

    /// Follows the transport to `position` (Score seconds), `playing` or not. Sends every
    /// message due since the last call; a jump backward, or forward by more than
    /// `max_step`, is a seek: notes off, then continue from the new position.
    ///
    /// After Play and a seek, a glide that goes on there is started again with the values of
    /// its last point (F-334). A note that began earlier is not.
    ///
    /// # Errors
    ///
    /// The first send error.
    pub fn advance(
        &mut self,
        position: Seconds,
        playing: bool,
        max_step: Seconds,
        out: &mut dyn LiveOutput,
    ) -> Result<(), LiveError> {
        let jumped = position.0 < self.position.0 || position.0 - self.position.0 > max_step.0;
        if playing != self.playing || jumped {
            Self::notes_off(out)?;
            self.silence();
            let change = if jumped {
                Transport::Seek(position)
            } else if playing {
                Transport::Play(position)
            } else {
                Transport::Pause(position)
            };
            out.osc(&osc_transport(change))?;
            if jumped {
                self.osc.seek(position);
                if let Some(midi) = &mut self.midi {
                    midi.seek(position);
                }
            }
            if playing {
                for packet in self.osc.resume(position) {
                    out.osc(&packet)?;
                }
                for message in self.midi.iter_mut().flat_map(|midi| midi.resume(position)) {
                    out.midi(&message)?;
                }
            }
            self.playing = playing;
        }
        self.position = position;
        if !playing {
            return Ok(());
        }
        for timed in self.osc.due(position) {
            out.osc(&timed.message)?;
        }
        for timed in self.midi.iter_mut().flat_map(|midi| midi.due(position)) {
            out.midi(&timed.message)?;
        }
        Ok(())
    }

    /// Ends playback: notes off and the OSC stop packet.
    ///
    /// # Errors
    ///
    /// The first send error.
    pub fn stop(&mut self, out: &mut dyn LiveOutput) -> Result<(), LiveError> {
        Self::notes_off(out)?;
        self.silence();
        self.playing = false;
        out.osc(&osc_transport(Transport::Stop))
    }

    /// Notes that the receiver ends by itself, or was told to end.
    fn silence(&mut self) {
        self.osc.silence();
        if let Some(midi) = &mut self.midi {
            midi.silence();
        }
    }

    fn notes_off(out: &mut dyn LiveOutput) -> Result<(), LiveError> {
        for message in midi_all_notes_off() {
            out.midi(&message)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
