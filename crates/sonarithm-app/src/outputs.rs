// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Live output to other programs (C04-T09; ADR-0017 "Live output"): the notes of the Score
//! that plays, as MIDI to a port of this computer or as OSC to an address.
//!
//! **Nothing opens without a person's explicit choice (AGENTS rule 9, ADR-0012).** An output
//! opens in two steps, as a live stream does. `live_output_offer` reads a target and gives a
//! token; nothing is opened. `live_output_open` with that token is the choice. It is the only
//! caller of [`Opener::open`], which makes the [`Consent`]. No spec, project or setting names
//! an output, and none is remembered.
//!
//! The open outputs live on the transport's control thread ([`LiveOutputs`]), which hands
//! them the transport's position every tick. The audio thread is not involved.
//!
//! **Privacy.** The name of a port and an address are in the replies to the commands alone.
//! [`LiveError`]'s own texts name them, so they never leave this module.

use std::sync::Arc;

use sonarithm_axonote_live::{
    Consent, Destination, LiveError, LiveOutput, LivePlayer, MidiSink, OscSink, Sinks,
};
use sonarithm_core::{Score, Seconds};

use crate::codes;
use crate::ipc::{IpcError, LiveOutputEnd, LiveOutputInfo, LiveOutputKind, LiveOutputTarget};

/// How far the position may move from one step to the next, at speed 1, before it counts as
/// a seek: notes off, then on from there. The control thread takes a step every 10 ms.
const SEEK_S: f64 = 0.5;

/// Said instead of the system's own words, which are no help with what to do.
const NOT_ALLOWED: &str = "This computer does not allow sending to that address. It may stand \
    for a whole network, or a firewall blocks it. Type the address of one computer.";

type Ports = dyn Fn() -> Result<Vec<String>, LiveError> + Send + Sync;
type Open =
    dyn Fn(&LiveOutputTarget, Consent) -> Result<Box<dyn LiveOutput>, LiveError> + Send + Sync;

/// Opens the outputs that a person chose: `sonarithm-axonote-live` by default. Tests supply
/// a recording one, which proves what is opened and sent without a port or a socket.
#[derive(Clone)]
pub struct Opener {
    ports: Arc<Ports>,
    open: Arc<Open>,
}

impl Opener {
    /// An opener that lists the MIDI ports with `ports` and opens a target with `open`.
    pub fn new(
        ports: impl Fn() -> Result<Vec<String>, LiveError> + Send + Sync + 'static,
        open: impl Fn(&LiveOutputTarget, Consent) -> Result<Box<dyn LiveOutput>, LiveError>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self {
            ports: Arc::new(ports),
            open: Arc::new(open),
        }
    }

    /// The names of the MIDI ports, in the system's order. Opens none.
    pub(crate) fn ports(&self) -> Result<Vec<String>, IpcError> {
        (self.ports)().map_err(|_| {
            IpcError::new(
                &codes::LIVE_OUTPUT,
                "The MIDI service of this computer cannot be reached.",
            )
        })
    }

    /// Opens `target`, which a person has just chosen: the one place where a port or a
    /// socket comes from.
    fn open(&self, target: &LiveOutputTarget) -> Result<Box<dyn LiveOutput>, IpcError> {
        (self.open)(target, Consent::from_user_action()).map_err(|err| {
            let message = match (&err, target) {
                (LiveError::NoPort(_), _) => {
                    "The MIDI ports have changed. Look for them again, then choose one."
                }
                (LiveError::NotAllowed, _) => NOT_ALLOWED,
                (_, LiveOutputTarget::Midi { .. }) => {
                    "The MIDI port could not be opened. Another program may be using it."
                }
                (_, LiveOutputTarget::Osc { .. }) => "The OSC output could not be opened.",
            };
            IpcError::new(&codes::LIVE_OUTPUT, message)
        })
    }
}

impl Default for Opener {
    fn default() -> Self {
        Self::new(MidiSink::ports, |target, consent| {
            let mut sinks = Sinks::default();
            match target {
                LiveOutputTarget::Midi { port, name } => {
                    let port = usize::try_from(*port).unwrap_or(usize::MAX);
                    sinks.midi = Some(MidiSink::open_listed(port, name)?);
                }
                LiveOutputTarget::Osc { address } => {
                    sinks.osc = Some(OscSink::open(address, consent)?);
                }
            }
            Ok(Box::new(sinks))
        })
    }
}

impl std::fmt::Debug for Opener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Opener").finish_non_exhaustive()
    }
}

/// `target` as it is understood, and whether it is another computer. Reads the text alone.
///
/// # Errors
///
/// `SNR-APP-110` when it is no address of one computer.
pub(crate) fn describe(target: LiveOutputTarget) -> Result<LiveOutputInfo, IpcError> {
    let refused = |message: &str| IpcError::new(&codes::LIVE_OUTPUT_TARGET, message);
    match target {
        LiveOutputTarget::Midi { .. } => Ok(LiveOutputInfo {
            target,
            network: false,
        }),
        LiveOutputTarget::Osc { address } => {
            let destination = Destination::parse(address.trim())
                .map_err(|_| refused("Type an IP address and a port, such as 127.0.0.1:57120."))?;
            if !destination.is_one_receiver() {
                return Err(refused(
                    "Type the address of one computer, and a port from 1 to 65535.",
                ));
            }
            Ok(LiveOutputInfo {
                target: LiveOutputTarget::Osc {
                    address: destination.to_string(),
                },
                network: !destination.is_loopback(),
            })
        }
    }
}

/// What the transport does, as the outputs follow it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Follow {
    Playing { position: f64, speed: f64 },
    Paused { position: f64 },
    Stopped,
}

/// An output that closed by itself.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ended {
    pub(crate) kind: LiveOutputKind,
    pub(crate) reason: LiveOutputEnd,
    pub(crate) error: IpcError,
}

/// One open output, with its own place in the Score, so that one that breaks off leaves the
/// other alone.
struct Sending {
    info: LiveOutputInfo,
    sink: Box<dyn LiveOutput>,
    /// `None` without a Score, and while a live stream is heard.
    player: Option<LivePlayer>,
    /// The receiver knows that nothing plays.
    stopped: bool,
}

impl Sending {
    fn kind(&self) -> LiveOutputKind {
        self.info.target.kind()
    }

    fn follow(&mut self, now: Follow) -> Result<(), LiveError> {
        let Some(player) = &mut self.player else {
            return Ok(());
        };
        let (position, playing, speed) = match now {
            Follow::Stopped if self.stopped => return Ok(()),
            Follow::Stopped => {
                self.stopped = true;
                return player.stop(&mut *self.sink);
            }
            Follow::Playing { position, speed } => (position, true, speed),
            Follow::Paused { position } => (position, false, 1.0),
        };
        self.stopped = false;
        let step = Seconds(SEEK_S * speed.max(1.0));
        player.advance(Seconds(position), playing, step, &mut *self.sink)
    }

    /// Ends the notes that sound. The output is given up, so a failure changes nothing.
    fn end(&mut self) {
        if !self.stopped {
            let _ = self.follow(Follow::Stopped);
        }
    }
}

/// The player of `score` for an output of `kind`.
///
/// # Errors
///
/// `SNR-ENG-520` when MIDI has too few channels for it.
fn player(kind: LiveOutputKind, score: &Score) -> Result<LivePlayer, IpcError> {
    match kind {
        LiveOutputKind::Osc => Ok(LivePlayer::for_osc(score)),
        LiveOutputKind::Midi => {
            LivePlayer::for_score(score).map_err(|refused| IpcError::from_diagnostic(&refused))
        }
    }
}

/// The open outputs: at most one of each kind.
#[derive(Default)]
pub(crate) struct LiveOutputs {
    open: Vec<Sending>,
}

impl LiveOutputs {
    pub(crate) fn list(&self) -> Vec<LiveOutputInfo> {
        self.open.iter().map(|each| each.info.clone()).collect()
    }

    /// Opens `info`'s target with `opener`, for `score`, the Score that is loaded.
    pub(crate) fn open(
        &mut self,
        opener: &Opener,
        info: LiveOutputInfo,
        score: Option<&Score>,
    ) -> Result<(), IpcError> {
        let kind = info.target.kind();
        if self.open.iter().any(|each| each.kind() == kind) {
            return Err(IpcError::new(
                &codes::LIVE_OUTPUT,
                match kind {
                    LiveOutputKind::Midi => "MIDI is being sent already. Stop it first.",
                    LiveOutputKind::Osc => "OSC is being sent already. Stop it first.",
                },
            ));
        }
        // Before the port, so that a Score it cannot play opens nothing.
        let player = score.map(|score| player(kind, score)).transpose()?;
        let mut sink = opener.open(&info.target)?;
        if kind == LiveOutputKind::Midi {
            LivePlayer::set_up(&mut *sink).map_err(|_| {
                IpcError::new(&codes::LIVE_OUTPUT, "The MIDI port does not take messages.")
            })?;
        }
        self.open.push(Sending {
            info,
            sink,
            player,
            stopped: true,
        });
        self.open.sort_by_key(Sending::kind);
        Ok(())
    }

    /// Closes the outputs of `kind`, or all of them.
    pub(crate) fn close(&mut self, kind: Option<LiveOutputKind>) {
        self.open.retain_mut(|each| {
            let stays = kind.is_some_and(|kind| each.kind() != kind);
            if !stays {
                each.end();
            }
            stays
        });
    }

    /// The data is other than the data a person agreed to send: closes those that send over
    /// the network, or all of them for another project.
    pub(crate) fn end_other_data(&mut self, all: bool) -> Vec<Ended> {
        self.end_where(|each| {
            (all || each.info.network).then(|| {
                (
                    LiveOutputEnd::OtherData,
                    IpcError::new(
                        &codes::LIVE_OUTPUT,
                        "Sending ended, because this is other data than before.",
                    ),
                )
            })
        })
    }

    /// Another Score is loaded, or none. Returns the outputs that cannot play it.
    pub(crate) fn load(&mut self, score: Option<&Score>) -> Vec<Ended> {
        self.end_where(|each| {
            each.end();
            each.player = None;
            match score.map(|score| player(each.kind(), score)) {
                Some(Err(error)) => return Some((LiveOutputEnd::TooManyNotes, error)),
                Some(Ok(player)) => each.player = Some(player),
                None => {}
            }
            None
        })
    }

    /// Sends what is due. Returns the outputs that broke off.
    pub(crate) fn follow(&mut self, now: Follow) -> Vec<Ended> {
        self.end_where(|each| {
            each.follow(now).err().map(|err| {
                let message = match (err, each.kind()) {
                    (LiveError::NotAllowed, _) => NOT_ALLOWED,
                    (_, LiveOutputKind::Midi) => "The MIDI output broke off.",
                    (_, LiveOutputKind::Osc) => "The OSC output broke off.",
                };
                (
                    LiveOutputEnd::Failed,
                    IpcError::new(&codes::LIVE_OUTPUT, message),
                )
            })
        })
    }

    /// Closes each output for which `why` has a reason.
    fn end_where(
        &mut self,
        mut why: impl FnMut(&mut Sending) -> Option<(LiveOutputEnd, IpcError)>,
    ) -> Vec<Ended> {
        let mut ended = Vec::new();
        self.open.retain_mut(|each| {
            let Some((reason, error)) = why(each) else {
                return true;
            };
            each.end();
            ended.push(Ended {
                kind: each.kind(),
                reason,
                error,
            });
            false
        });
        ended
    }
}

#[cfg(test)]
mod tests;
