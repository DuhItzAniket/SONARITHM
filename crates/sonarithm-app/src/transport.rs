// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The transport: one control thread owns A05's [`Player`] and the authoritative transport
//! state (09 §3, ADR-0017 §1).
//!
//! The thread ticks the player every 10 ms, follows the playhead, stops at the end of the
//! Score, and turns device changes and failures into events. The audio device opens on
//! the first `play` (09 §7) and nothing ever starts sounding without a play command
//! (A11Y-15): a new Score, a device change or a device failure leaves the transport
//! paused.
//!
//! The same thread sequences speech with sonification (08 §4, B03-T07): it runs the
//! [`Sequencer`] every tick, pauses or ducks playback for speech, and hands each
//! announcement to the host's announcer or to the self-voicing speaker.
//!
//! In live mode (B06-T07) the Scores come from the live worker ([`LiveFeed`]): each is
//! swapped in while playing, the playhead is kept within a band behind the newest data
//! ([`crate::live::LAG`]) without leaving a row out ([`Control::follow`]), and playback does
//! not stop at a Score's end.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sonarithm_audaxis::announce::{Announcement, Class, Delivery};
use sonarithm_audio::{
    AudioBackend, DeviceInfo, NullBackend, NullConfig, Player, PlayerEvent, StreamConfig,
    SystemBackend, SystemMemory,
};
use sonarithm_core::engine::PreparedInstrument;
use sonarithm_core::score::TrackRole;
use sonarithm_core::{Db, Frames, SampleRate, Score, ScoreEvent, ScoreTrack, Seconds};
use sonarithm_i18n::{Args, Localizer};
use sonarithm_render::graph::Cue;
use sonarithm_render::graph::SPEED_RANGE;
use sonarithm_render::{Command, DUCK_LEVEL, GainTarget, LoopRange, PlanConfig};
use sonarithm_speech::Speaker;

use crate::alarms::{Alarms, LiveAlarm};
use crate::codes;
use crate::events::EventSink;
use crate::ipc::meters::MeterFrame;
use crate::ipc::{
    ClockAnchor, Event, IpcError, LiveBand, LiveOutputEnd, LiveOutputInfo, LiveOutputKind,
    LoopSpan, OutputMode, PlaybackStatus, PreviewRefusal, Reply as IpcReply, Request, TextKind,
    TransportState,
};
use crate::listen::Arrivals;
use crate::live::{LAG, OutOfRange};
use crate::outputs::{Ended, Follow, LiveOutputs, Opener};
use crate::speech::{Output, Sequencer, SequencerConfig, SpeakerSource, SpeechRoute};
use crate::streams::{LiveStreams, StreamAction};

/// How often the control thread services the player.
const TICK: Duration = Duration::from_millis(10);

/// The longest the sound of a live stream waits for "Listening live" to be said, in
/// milliseconds. A proposal (INFER): the text takes about this long at the default rate.
const START_LIMIT_MS: u64 = 4_000;

/// How long the output of a preview stays open after it was stopped, so that its fade is
/// heard: well over the graph's.
const PREVIEW_FADE_MS: u64 = 200;

/// The period of clock anchors while playing (06 §9).
const ANCHOR_PERIOD: Duration = Duration::from_secs(2);

/// The period of meter frames while playing: 30 Hz (09 §2).
const METER_PERIOD: Duration = Duration::from_nanos(1_000_000_000 / 30);

/// When a periodic message is due: at once, then a full `period` after the last one. A
/// message sent early, such as an anchor on a change, restarts the period.
#[derive(Clone, Copy, Debug)]
struct Pacer {
    period: Duration,
    last: Option<Instant>,
}

impl Pacer {
    const fn new(period: Duration) -> Self {
        Self { period, last: None }
    }

    fn due(&self, now: Instant) -> bool {
        self.last
            .is_none_or(|at| now.saturating_duration_since(at) >= self.period)
    }

    fn sent(&mut self, now: Instant) {
        self.last = Some(now);
    }
}

/// How fast the playhead goes while it is more than `2 × LAG` behind a live stream's newest
/// data, until it is [`LAG`] behind again. It never leaves rows out to catch up (F-313). A
/// proposal (INFER), like every live default.
const CATCH_UP: f64 = 1.5;

/// …and how fast while it is nearly at the end of the data, until it is [`LAG`] behind again,
/// so that nothing is played twice (INFER).
const HOLD_BACK: f64 = 0.5;

/// While it is behind, the playhead passes over a silence of more than this many seconds.
const SILENCE_S: f64 = 0.25;

/// Times closer than this are the same row's: a window's place on the timeline is computed anew.
const SAME_ROW_S: f64 = 1e-6;

/// Messages about the live sound itself come at least this far apart (INFER).
const ABOUT_SOUND_MS: u64 = 20_000;

/// How many blocks a seek after a live swap can take: the swaps before it wait for each
/// other's crossfade, 22 ms each, and until then the engine reports the old Score's end.
const LIVE_SEEK_BLOCKS: u64 = 12;

/// How long a request waits for the control thread. Opening a device can take a while.
const REPLY_LIMIT: Duration = Duration::from_secs(10);

/// The render graph's block size for playback, in frames.
const BLOCK: usize = 256;

/// Which audio output the app plays to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AudioOutput {
    /// The system's devices, through the output that changes the sound least and works
    /// (ADR-0016): on Windows WASAPI in RAW mode, in normal mode, then cpal; elsewhere cpal.
    System,
    /// A silent, timer-driven device (A05's null backend), for tests and CI. Every test of
    /// the app core uses it (hearing safety).
    Null(NullConfig),
}

impl AudioOutput {
    /// The silent device at 48 kHz in blocks of 256 frames, paced like real time.
    #[must_use]
    pub fn null() -> Self {
        Self::Null(NullConfig::new(48_000, BLOCK))
    }
}

/// Output settings the transport applies.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct OutputConfig {
    pub(crate) device: Option<String>,
    pub(crate) buffer_frames: Option<u32>,
    pub(crate) volume_db: f64,
    /// Measured output latencies by device ID, in seconds (ADR-0016).
    pub(crate) calibrated_latency_s: BTreeMap<String, f64>,
    pub(crate) speech: SequencerConfig,
    /// Speech is off: announcements are logged, not spoken (B03-T09).
    pub(crate) speech_muted: bool,
    /// Sonification is off: the master is silent (B03-T09).
    pub(crate) sonification_muted: bool,
}

/// The master level while sonification is off: silence, as far as any output can tell.
const MUTED_DB: f64 = -120.0;

/// The least output latency assumed when holding speech for a cue on a device with no
/// calibrated latency: the measured p95 from a trigger to the cue's onset on HW-01, 123.1 ms
/// through cpal in WASAPI shared mode (F-031). cpal reported 31.8 ms for the same path,
/// against 112 ms measured (F-033), so the report alone lets speech overlap the cue. RAW mode,
/// which Windows gets first now, is faster: 104.0 ms (F-052).
/// INFER: one machine, until ADR-0016's per-device calibration exists (#513 review).
pub(crate) const UNCALIBRATED_CUE_LATENCY_S: f64 = 0.1231;

impl OutputConfig {
    /// The master level to apply: the volume, or silence while sonification is off.
    fn master_db(&self) -> f64 {
        if self.sonification_muted {
            MUTED_DB
        } else {
            self.volume_db
        }
    }
}

/// A transport command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Action {
    State,
    Play,
    Pause,
    Stop,
    Seek(f64),
    /// A seek relative to the true current position (B06-T06 review).
    SeekBy(f64),
    Speed(f64),
    Loop(Option<LoopSpan>),
    StopAll,
}

type Reply<T> = Sender<Result<T, IpcError>>;

/// The Score's prepared instruments by name, such as `SoundFonts` (C04-T04): read and
/// prepared off the audio thread when the spec is compiled, planned with on open.
pub(crate) type Instruments = BTreeMap<String, Arc<dyn PreparedInstrument>>;

/// The longest text the UI may announce, in characters.
const UI_TEXT_LIMIT: usize = 2_000;

/// Hands the UI's texts to the queue of announcements (ADR-0017 "Announcements from the UI").
/// It needs no lock on the app core: it only passes them to the control thread.
#[derive(Clone, Debug)]
pub struct UiTexts {
    sender: Sender<Message>,
}

impl UiTexts {
    /// Queues the text of a [`Request::Announce`]. It replies `queued: false` when the app
    /// core is closing and will not say it.
    ///
    /// # Errors
    ///
    /// `SNR-APP-107` for a text of more than 2,000 characters, and `SNR-APP-009` for another
    /// request.
    pub fn announce(&self, request: Request) -> Result<IpcReply, IpcError> {
        let Request::Announce { text, kind, ticket } = request else {
            return Err(IpcError::new(
                &codes::BAD_REQUEST,
                "Only an `announce` request can be announced.",
            ));
        };
        if text.chars().count() > UI_TEXT_LIMIT {
            return Err(IpcError::new(
                &codes::ANNOUNCE_TEXT,
                format!("The text is longer than {UI_TEXT_LIMIT} characters."),
            ));
        }
        let queued = self
            .sender
            .send(Message::UiText(text, kind, ticket))
            .is_ok();
        Ok(IpcReply::Announce { queued })
    }
}

enum Message {
    Load(Option<Arc<Score>>, Place, Vec<String>, Instruments),
    /// The Score that plays now.
    #[cfg(test)]
    Loaded(Reply<Option<Arc<Score>>>),
    Act(Action, Reply<TransportState>),
    Configure(OutputConfig, Reply<TransportState>),
    Devices(Reply<Vec<DeviceInfo>>),
    Announce(Box<Announcement>),
    /// A text of the UI, with its ticket.
    UiText(String, TextKind, u32),
    /// A point cue; the reply says whether it played (it is dropped during playback).
    Cue(Cue, Reply<bool>),
    /// A short Score of its own beside the one that is loaded; the reply says why it does not
    /// play, if it does not.
    Preview(Arc<Score>, Instruments, Reply<Option<PreviewRefusal>>),
    OutputOpen(Opener, LiveOutputInfo, Reply<Vec<LiveOutputInfo>>),
    OutputClose(Option<LiveOutputKind>, Reply<Vec<LiveOutputInfo>>),
    OutputList(Reply<Vec<LiveOutputInfo>>),
    /// The data is other than the data a person agreed to send: the live outputs over the
    /// network close, or with `true` all of them.
    OutputsEnd(bool),
    Repeat(Reply<bool>),
    StreamOpen(
        Box<(
            String,
            sonarithm_stream::Endpoint,
            sonarithm_stream::Connection,
        )>,
    ),
    StreamAct(String, StreamAction, Reply<Vec<crate::ipc::StreamInfo>>),
    StreamList(Reply<Vec<crate::ipc::StreamInfo>>),
    StreamReader(String, Reply<sonarithm_stream::TableReader>),
    StreamRows(String, Reply<(sonarithm_stream::TableReader, Arrivals)>),
    Live(Option<LiveStart>, Reply<TransportState>),
    LiveScore(u64, Arc<Score>, Vec<LiveAlarm>, u64),
    LiveFailed(u64, String),
    /// Something about the sound itself, which is said while it plays.
    AboutSound(u64, AboutSound),
    /// What the engine has played of a live stream ([`Heard`]).
    #[cfg(test)]
    Heard(Reply<Vec<Heard>>),
    /// The control thread does nothing for this long, as on a busy machine.
    #[cfg(test)]
    Stall(Duration),
    Unplug,
    Shutdown,
}

/// A data event that the engine's playhead passed (tests): from the engine's own position, so
/// it does not depend on when a test looks.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Heard {
    pub(crate) track: String,
    /// Where it starts on the timeline, in seconds.
    pub(crate) at: f64,
    /// The pitch of a note in cents; 0 for anything else.
    pub(crate) cents: f64,
}

/// Where the playhead stands in a Score that is loaded (F-327).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// At the beginning, and without a loop: the Score is of other data, where neither means
    /// what it did.
    Start,
    /// Where it was, as far as the Score goes: one listens, changes something and goes on.
    Keep,
}

/// The handle the app keeps; the thread stops when it is dropped.
pub(crate) struct Transport {
    sender: Sender<Message>,
    thread: Option<JoinHandle<()>>,
}

impl Transport {
    /// Starts the control thread. No device is opened yet.
    pub(crate) fn spawn(
        output: AudioOutput,
        config: OutputConfig,
        sink: Arc<dyn EventSink>,
        speaker: Option<SpeakerSource>,
    ) -> Result<Self, IpcError> {
        let (sender, receiver) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("sonarithm-transport".to_owned())
            .spawn(move || match output {
                AudioOutput::System => {
                    let memory = SystemMemory::default();
                    let make = move || SystemBackend::new(memory.clone());
                    Control::new(make, |_| {}, config, sink, speaker).run(&receiver);
                }
                AudioOutput::Null(null) => Control::new(
                    move || NullBackend::new(null),
                    unplug_null,
                    config,
                    sink,
                    speaker,
                )
                .run(&receiver),
            });
        match spawned {
            Ok(thread) => Ok(Self {
                sender,
                thread: Some(thread),
            }),
            Err(err) => Err(IpcError::new(
                &codes::CONTROL_THREAD,
                format!("The playback control thread could not start: {err}."),
            )),
        }
    }

    pub(crate) fn act(&self, action: Action) -> Result<TransportState, IpcError> {
        self.ask(|reply| Message::Act(action, reply))
    }

    pub(crate) fn configure(&self, config: OutputConfig) -> Result<TransportState, IpcError> {
        self.ask(|reply| Message::Configure(config, reply))
    }

    pub(crate) fn devices(&self) -> Result<Vec<DeviceInfo>, IpcError> {
        self.ask(Message::Devices)
    }

    /// Queues an announcement for the sequencer.
    pub(crate) fn announce(&self, announcement: Announcement) {
        let _ = self.sender.send(Message::Announce(Box::new(announcement)));
    }

    /// The way in for the UI's texts.
    pub(crate) fn ui_texts(&self) -> UiTexts {
        UiTexts {
            sender: self.sender.clone(),
        }
    }

    /// Plays a point cue now (B03-T09). Dropped while playback plays (keyboard §9.2 item
    /// 3). The output opens on the first cue and stays open until a load or a device change
    /// closes it, so later cues start within one block (sound-design §3.2's 50 ms budget,
    /// TODO(verify) on HW-01). Speech waits for the cue's end as heard (A11Y-20). Returns
    /// whether the cue played, so `NavResult.cue` is exact: `false` during playback, or
    /// when no output can open.
    pub(crate) fn cue(&self, cue: Cue) -> bool {
        self.ask(|reply| Message::Cue(cue, reply)).unwrap_or(false)
    }

    /// Plays `score`, a short one, beside the Score that is loaded, which stays where it is
    /// (C04-T09). Returns why it does not play, if it does not. A second one takes the place
    /// of the first; Pause, Stop and Stop all audio fade it out, and whatever else sounds next
    /// ends it. Speech waits for its end, as after a point cue (A11Y-20).
    pub(crate) fn preview(
        &self,
        score: Arc<Score>,
        instruments: Instruments,
    ) -> Result<Option<PreviewRefusal>, IpcError> {
        self.ask(|reply| Message::Preview(score, instruments, reply))
    }

    /// Opens a live output that a person has just chosen (ADR-0012), on the control thread,
    /// which feeds it. Returns the open ones.
    pub(crate) fn output_open(
        &self,
        opener: Opener,
        output: LiveOutputInfo,
    ) -> Result<Vec<LiveOutputInfo>, IpcError> {
        self.ask(|reply| Message::OutputOpen(opener, output, reply))
    }

    /// Closes the live output of `kind`, or both; the open ones afterwards.
    pub(crate) fn output_close(
        &self,
        kind: Option<LiveOutputKind>,
    ) -> Result<Vec<LiveOutputInfo>, IpcError> {
        self.ask(|reply| Message::OutputClose(kind, reply))
    }

    /// The open live outputs.
    pub(crate) fn output_list(&self) -> Result<Vec<LiveOutputInfo>, IpcError> {
        self.ask(Message::OutputList)
    }

    /// Closes the live outputs over the network, or `all`, because other data comes, and says
    /// so. Sent before the Score of that data, so that no note of it goes out.
    pub(crate) fn outputs_end(&self, all: bool) {
        let _ = self.sender.send(Message::OutputsEnd(all));
    }

    /// Queues the last announcement again; `false` when there is none.
    pub(crate) fn repeat(&self) -> Result<bool, IpcError> {
        self.ask(Message::Repeat)
    }

    /// Hands an approved, open stream to the control thread.
    pub(crate) fn stream_open(
        &self,
        id: String,
        endpoint: sonarithm_stream::Endpoint,
        connection: sonarithm_stream::Connection,
    ) {
        let _ = self
            .sender
            .send(Message::StreamOpen(Box::new((id, endpoint, connection))));
    }

    /// Pauses, resumes, hides or stops a stream; the streams afterwards.
    pub(crate) fn stream_act(
        &self,
        id: String,
        action: StreamAction,
    ) -> Result<Vec<crate::ipc::StreamInfo>, IpcError> {
        self.ask(|reply| Message::StreamAct(id, action, reply))
    }

    /// The open streams.
    pub(crate) fn stream_list(&self) -> Result<Vec<crate::ipc::StreamInfo>, IpcError> {
        self.ask(Message::StreamList)
    }

    /// A read handle on open stream `id`'s rows, for the live worker.
    pub(crate) fn stream_reader(
        &self,
        id: String,
    ) -> Result<sonarithm_stream::TableReader, IpcError> {
        self.ask(|reply| Message::StreamReader(id, reply))
    }

    /// The same handle, and when the rows came, for the setup of listening.
    pub(crate) fn stream_rows(
        &self,
        id: String,
    ) -> Result<(sonarithm_stream::TableReader, Arrivals), IpcError> {
        self.ask(|reply| Message::StreamRows(id, reply))
    }

    /// Starts listening to a stream, or ends it (`None`). Either way what was loaded is
    /// unloaded, so nothing of it can sound as if it were something else.
    pub(crate) fn live(&self, start: Option<LiveStart>) -> Result<TransportState, IpcError> {
        self.ask(|reply| Message::Live(start, reply))
    }

    /// The channel live worker `session` sends its Scores and notices through.
    pub(crate) fn feed(&self, session: u64) -> LiveFeed {
        LiveFeed {
            sender: self.sender.clone(),
            session,
        }
    }

    /// Loads a new Score (or none). Playback pauses; it never continues into the new
    /// Score on its own (A11Y-15). `place` is where it then stands. `excluded` names the compiled Score's tracks this one
    /// leaves out (the explorer's filters, B03-T09), so the transport state says the Score
    /// playing is not the canonical one.
    ///
    /// `instruments` are the Score's prepared instruments (C04-T04); the transport plans
    /// with them whenever it opens the output, so a track that names one plays it.
    pub(crate) fn load(
        &self,
        score: Option<Arc<Score>>,
        place: Place,
        excluded: Vec<String>,
        instruments: Instruments,
    ) {
        let _ = self
            .sender
            .send(Message::Load(score, place, excluded, instruments));
    }

    /// The Score that plays now, the newest window's in live mode.
    #[cfg(test)]
    pub(crate) fn loaded(&self) -> Option<Arc<Score>> {
        self.ask(Message::Loaded).ok().flatten()
    }

    /// What the engine has played since listening started, in order.
    #[cfg(test)]
    pub(crate) fn heard(&self) -> Vec<Heard> {
        self.ask(Message::Heard).unwrap_or_default()
    }

    /// Stops the control thread for `pause`.
    #[cfg(test)]
    pub(crate) fn stall(&self, pause: Duration) {
        let _ = self.sender.send(Message::Stall(pause));
    }

    /// Makes the null device disappear, as an unplugged headset does (tests).
    pub(crate) fn unplug(&self) {
        let _ = self.sender.send(Message::Unplug);
    }

    fn ask<T>(&self, message: impl FnOnce(Reply<T>) -> Message) -> Result<T, IpcError> {
        let (reply, answer) = mpsc::channel();
        let stopped = || {
            IpcError::new(
                &codes::CONTROL_THREAD,
                "The playback control thread did not answer.",
            )
        };
        self.sender.send(message(reply)).map_err(|_| stopped())?;
        answer.recv_timeout(REPLY_LIMIT).map_err(|_| stopped())?
    }
}

/// Where a live worker sends its Scores; the transport drops those of an old session.
pub(crate) struct LiveFeed {
    sender: Sender<Message>,
    session: u64,
}

impl LiveFeed {
    /// The newest window's Score, on the stream's timeline, with its configured alarms and
    /// its first row's number in the stream.
    pub(crate) fn score(&self, score: Score, alarms: Vec<LiveAlarm>, first_row: u64) {
        let _ = self.sender.send(Message::LiveScore(
            self.session,
            Arc::new(score),
            alarms,
            first_row,
        ));
    }

    /// Something about the sound itself, to be said while it plays.
    pub(crate) fn about_sound(&self, message: AboutSound) {
        let _ = self.sender.send(Message::AboutSound(self.session, message));
    }

    /// The newest window cannot be compiled (`SNR-APP-074`): why, in words.
    pub(crate) fn failed(&self, problem: String) {
        let _ = self.sender.send(Message::LiveFailed(self.session, problem));
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        let _ = self.sender.send(Message::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// When the rows of a data track sound: its notes, and the points of its glides.
fn onsets(track: &ScoreTrack) -> impl DoubleEndedIterator<Item = f64> {
    track.events.iter().flat_map(|event| {
        let points: &[_] = match event {
            ScoreEvent::Glide(glide) => &glide.curve,
            _ => &[],
        };
        let start = points.is_empty().then(|| event.start().0);
        start
            .into_iter()
            .chain(points.iter().map(|point| point.t.0))
    })
}

/// Where the first row of `now` is that came too late: it is not in `before`, the window until
/// now, and the playhead at `position` has passed its time already. The last sound before a
/// gap rings on, so it can reach beyond the time of the next row.
fn came_late(before: &Score, now: &Score, position: f64) -> Option<f64> {
    now.tracks
        .iter()
        .filter(|track| track.role == TrackRole::Data)
        .filter_map(|track| {
            let old = before.tracks.iter().find(|old| old.id == track.id)?;
            let last = onsets(old).next_back()?;
            // From the end, because only the newest rows can be new.
            onsets(track)
                .rev()
                .take_while(|at| *at > last + SAME_ROW_S)
                .last()
        })
        .filter(|at| *at < position)
        .min_by(f64::total_cmp)
}

/// Whether a row of `before`, the window until now, was still to be heard by the playhead at
/// `position` and is not in `now` any more: `now` starts after it.
fn left_unheard(before: &Score, now: &Score, position: f64) -> bool {
    now.tracks
        .iter()
        .filter(|track| track.role == TrackRole::Data)
        .any(|track| {
            let Some(first) = onsets(track).next() else {
                return false;
            };
            before
                .tracks
                .iter()
                .filter(|old| old.id == track.id)
                .flat_map(onsets)
                .any(|at| at >= position && at < first - SAME_ROW_S)
        })
}

/// The arguments of `stream-live-out-of-range`.
fn out_of_range_args(found: &OutOfRange) -> Args {
    let side = match found.ends {
        [true, true] => "both",
        [true, false] => "below",
        _ => "above",
    };
    Args::new()
        .text("field", found.field.clone())
        .text("side", side)
        .number("low", found.range[0])
        .number("high", found.range[1])
        .text("better", if found.better { "yes" } else { "no" })
}

/// Where the first sound of `score`'s data at or after `position` is that has not been heard
/// yet: `position` itself while a note sounds. The ticks and tones of the context are no data.
fn unheard(score: &Score, position: f64) -> Option<f64> {
    score
        .tracks
        .iter()
        .filter(|track| !matches!(track.role, TrackRole::Context | TrackRole::Speech))
        .filter_map(|track| {
            let next = track
                .events
                .partition_point(|event| event.start().0 < position);
            let sounding = match next.checked_sub(1).and_then(|last| track.events.get(last)) {
                Some(ScoreEvent::Note(note))
                    // A long note has been heard after a while.
                    if note.t.0 + note.dur.0.min(LAG) > position =>
                {
                    Some(position)
                }
                Some(ScoreEvent::Glide(glide)) => glide
                    .curve
                    .iter()
                    .map(|point| point.t.0)
                    .find(|at| *at >= position),
                _ => None,
            };
            sounding.or_else(|| track.events.get(next).map(|event| event.start().0))
        })
        .min_by(f64::total_cmp)
}

fn unplug_null(backend: &mut NullBackend) {
    if let Some(control) = backend.control() {
        control.unplug();
    }
}

/// The transport as Rust holds it.
#[derive(Clone, Debug, Default)]
struct Model {
    status: PlaybackStatus,
    position_s: f64,
    speed: f64,
    loop_range: Option<LoopSpan>,
    device: Option<String>,
    /// The live stream that is listened to.
    live: Option<Listening>,
    /// Underruns reported by players already closed, and in all.
    xruns_closed: u64,
    xruns: u64,
    /// The compiled Score's tracks the loaded Score leaves out (B03-T09).
    excluded_tracks: Vec<String>,
}

/// What starts listening to a live stream.
#[derive(Clone, Debug)]
pub(crate) struct LiveStart {
    /// The worker's session, whose Scores are taken.
    pub(crate) session: u64,
    /// The stream's ID.
    pub(crate) stream: String,
    /// Whether to play as soon as the first window comes (A11Y-15: the user asked for it).
    pub(crate) play: bool,
}

/// Whether filters were on when listening started, which lifts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filters {
    None,
    Lifted,
}

/// Listening to a live stream ("Listen live", ADR-0017).
#[derive(Clone, Debug)]
struct Listening {
    session: u64,
    stream: String,
    /// The sound has not started yet. With a transport that is `playing`, it starts by
    /// itself; Pause, Stop and Stop all audio cancel that (A11Y-15).
    waiting: bool,
    /// "Listening live" is being said: the sound starts when that ends, or at this time.
    starting: Option<u64>,
    /// "Listening live" was said.
    said: bool,
    /// Said with "Listening live", so nobody looks for a filter that is gone.
    filters: Filters,
    /// The stream has had no new data for a while, and that was said.
    quiet: bool,
    /// The last problem with a window, so each is said once.
    problem: Option<String>,
    about_sound: AboutSounds,
}

/// A message about the live sound itself. It is said while the sound plays, or nobody would
/// hear it (keyboard §9.2 item 3).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum AboutSound {
    /// Many values are outside the range that is heard (`SNR-APP-103`).
    OutOfRange(OutOfRange),
    /// Rows left the window, or were in none, before they were played (`SNR-APP-104`).
    NotPlayed,
}

/// What is still to be said about the live sound.
#[derive(Clone, Debug, Default)]
struct AboutSounds {
    waiting: VecDeque<AboutSound>,
    /// When the next one may come.
    from_ms: u64,
    /// "Some values were not played" was queued: once is enough for a listening.
    not_played: bool,
}

struct Control<B: AudioBackend, F: Fn() -> B> {
    make: F,
    unplug: fn(&mut B),
    config: OutputConfig,
    sink: Arc<dyn EventSink>,
    score: Option<Arc<Score>>,
    /// The newest live window whose Score is still to be swapped in, because two swaps were
    /// waiting. The next window can be a long way off, as with one row a minute.
    refused: Option<Arc<Score>>,
    /// What the engine has played, and up to where (tests).
    #[cfg(test)]
    heard: (f64, Vec<Heard>),
    /// The loaded Score's prepared instruments (C04-T04).
    instruments: Instruments,
    player: Option<Player<B>>,
    /// The player plays a preview and not the loaded Score, until this time
    /// ([`Self::preview`]).
    preview: Option<u64>,
    /// The open stream's sample rate.
    rate: SampleRate,
    /// Engine blocks counted when the last seek was sent: the engine's position is stale
    /// until two more blocks have run.
    stale_until: u64,
    model: Model,
    seq: u64,
    anchors: Pacer,
    meters: Pacer,
    meter_seq: u64,
    /// Whether meter frames went out since playback last stopped.
    metering: bool,
    sequencer: Sequencer,
    streams: LiveStreams,
    /// The outputs to other programs (C04-T09).
    outputs: LiveOutputs,
    /// The live windows' alarms, until they have sounded.
    alarms: Alarms,
    speaker_source: Option<SpeakerSource>,
    /// The self-voicing speaker, made on first use; `Err` once making it failed.
    speaker: Option<Result<Box<dyn Speaker>, ()>>,
    /// Words for device changes and losses (HS-05); `None` if the catalogue failed to load.
    localizer: Option<Localizer>,
    /// The sequencer's clock.
    epoch: Instant,
}

impl<B: AudioBackend, F: Fn() -> B> Control<B, F> {
    fn new(
        make: F,
        unplug: fn(&mut B),
        config: OutputConfig,
        sink: Arc<dyn EventSink>,
        speaker_source: Option<SpeakerSource>,
    ) -> Self {
        Self {
            sequencer: Sequencer::new(config.speech),
            streams: LiveStreams::new(),
            outputs: LiveOutputs::default(),
            alarms: Alarms::default(),
            speaker_source,
            speaker: None,
            epoch: Instant::now(),
            localizer: Localizer::new("en-US").ok(),
            make,
            unplug,
            config,
            sink,
            score: None,
            refused: None,
            #[cfg(test)]
            heard: (0.0, Vec::new()),
            instruments: Instruments::new(),
            player: None,
            preview: None,
            rate: SampleRate::HZ_48000,
            stale_until: 0,
            model: Model {
                speed: 1.0,
                ..Model::default()
            },
            seq: 0,
            anchors: Pacer::new(ANCHOR_PERIOD),
            meters: Pacer::new(METER_PERIOD),
            meter_seq: 0,
            metering: false,
        }
    }

    fn run(mut self, receiver: &Receiver<Message>) {
        loop {
            match receiver.recv_timeout(TICK) {
                Ok(Message::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(message) => self.handle(message),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.service();
            self.meter_tick();
            self.speak();
            self.send_outputs();
        }
        // Another program must not go on with a note that nobody ends.
        self.outputs.close(None);
        // Dropping the player closes the audio stream; live streams stop too.
        self.player = None;
        self.streams.stop_all();
    }

    fn duration(&self) -> f64 {
        self.score
            .as_ref()
            .map_or(0.0, |score| score.header.duration.0)
    }

    fn state(&self) -> TransportState {
        TransportState {
            status: self.model.status,
            position_s: self.model.position_s,
            duration_s: self.duration(),
            speed: self.model.speed,
            loop_range: self.model.loop_range,
            loaded: self.score.is_some(),
            device: self.model.device.clone(),
            output: self.output(),
            live: self.model.live.is_some(),
            live_band: self.live_band(),
            live_stream: self.model.live.as_ref().map(|live| live.stream.clone()),
            live_waiting: self.model.status == PlaybackStatus::Playing && self.waiting(),
            xruns: self.model.xruns,
            muted: self.config.sonification_muted,
            excluded_tracks: self.model.excluded_tracks.clone(),
        }
    }

    fn handle(&mut self, message: Message) {
        match message {
            Message::Load(score, place, excluded, instruments) => {
                // Another Score, or project, ends listening.
                self.stop_listening();
                // Set first: `load` sends a clock anchor, which carries the exclusions.
                self.model.excluded_tracks = excluded;
                self.instruments = instruments;
                self.load(score, place);
            }
            #[cfg(test)]
            Message::Loaded(reply) => {
                let _ = reply.send(Ok(self.score.clone()));
            }
            #[cfg(test)]
            Message::Heard(reply) => {
                let _ = reply.send(Ok(self.heard.1.clone()));
            }
            #[cfg(test)]
            Message::Stall(pause) => std::thread::sleep(pause),
            Message::Act(action, reply) => {
                let result = self.act(action);
                if action != Action::State && result.is_ok() {
                    self.anchor();
                }
                let _ = reply.send(result);
            }
            Message::Configure(config, reply) => {
                self.configure(config);
                let _ = reply.send(Ok(self.state()));
            }
            Message::Devices(reply) => {
                let devices = (self.make)().devices().map_err(|err| {
                    IpcError::new(
                        &codes::AUDIO_UNAVAILABLE,
                        format!("The output devices could not be listed: {err}."),
                    )
                });
                let _ = reply.send(devices);
            }
            Message::Cue(cue, reply) => {
                let played = self.cue(cue);
                let _ = reply.send(Ok(played));
            }
            Message::Preview(score, instruments, reply) => {
                let refusal = self.preview(&score, instruments);
                let _ = reply.send(Ok(refusal));
            }
            Message::Announce(announcement) => {
                let now = self.now_ms();
                // Muted when it is queued, not when it would be spoken, so "Speech off",
                // queued just before speech goes off, is still heard (B03-T09).
                self.sequencer.push(*announcement, now);
            }
            Message::UiText(text, kind, ticket) => {
                let now = self.now_ms();
                self.sequencer.push_ui(&text, kind, ticket, now);
            }
            Message::Repeat(reply) => {
                let now = self.now_ms();
                let _ = reply.send(Ok(self.sequencer.repeat(now)));
            }
            message @ (Message::StreamOpen(..)
            | Message::StreamAct(..)
            | Message::StreamList(..)
            | Message::StreamReader(..)
            | Message::StreamRows(..)) => self.handle_stream(message),
            message @ (Message::OutputOpen(..)
            | Message::OutputClose(..)
            | Message::OutputList(..)
            | Message::OutputsEnd(..)) => self.handle_output(message),
            Message::Live(start, reply) => {
                match start {
                    Some(start) => self.start_listening(start),
                    None => self.stop_listening(),
                }
                let _ = reply.send(Ok(self.state()));
            }
            Message::LiveScore(session, score, alarms, first_row) => {
                if self.follows(session) {
                    self.live_score(score);
                    // Also when the Score was not taken: its alarms are true all the same.
                    self.alarms.window(alarms, first_row);
                }
            }
            Message::AboutSound(session, message) => {
                if self.follows(session) {
                    self.about_sound(message);
                }
            }
            Message::LiveFailed(session, problem) => {
                if self.follows(session) {
                    self.live_problem(problem, "A live window did not compile");
                }
            }
            Message::Unplug => {
                if let Some(player) = &mut self.player {
                    (self.unplug)(player.backend_mut());
                }
            }
            Message::Shutdown => {}
        }
    }

    /// The messages about the live streams themselves, whether one is listened to or not.
    fn handle_stream(&mut self, message: Message) {
        match message {
            Message::StreamOpen(open) => {
                let (id, endpoint, connection) = *open;
                self.streams.open(id, &endpoint, connection);
            }
            Message::StreamAct(id, action, reply) => {
                let result = self.streams.act(&id, action).map(|()| self.streams.list());
                let _ = reply.send(result);
            }
            Message::StreamList(reply) => {
                let _ = reply.send(Ok(self.streams.list()));
            }
            Message::StreamReader(id, reply) => {
                let _ = reply.send(self.streams.reader(&id));
            }
            Message::StreamRows(id, reply) => {
                let _ = reply.send(self.streams.rows(&id));
            }
            _ => {}
        }
    }

    /// The messages about the outputs to other programs (C04-T09).
    fn handle_output(&mut self, message: Message) {
        match message {
            Message::OutputOpen(opener, output, reply) => {
                // The windows of a live stream are not sent.
                let score = self.score.as_deref().filter(|_| self.model.live.is_none());
                let result = self.outputs.open(&opener, output, score);
                let _ = reply.send(result.map(|()| self.outputs.list()));
            }
            Message::OutputClose(kind, reply) => {
                self.outputs.close(kind);
                let _ = reply.send(Ok(self.outputs.list()));
            }
            Message::OutputList(reply) => {
                let _ = reply.send(Ok(self.outputs.list()));
            }
            Message::OutputsEnd(all) => {
                let ended = self.outputs.end_other_data(all);
                self.say_ended(ended);
            }
            _ => {}
        }
    }

    /// Hands the outputs to other programs the transport's place, so that they send what is
    /// due. The volume and sonification off do not change it: somebody may listen there alone.
    fn send_outputs(&mut self) {
        let position = self.model.position_s;
        let now = match self.model.status {
            PlaybackStatus::Playing => Follow::Playing {
                position,
                speed: self.model.speed,
            },
            PlaybackStatus::Paused => Follow::Paused { position },
            PlaybackStatus::Stopped => Follow::Stopped,
        };
        let ended = self.outputs.follow(now);
        self.say_ended(ended);
    }

    /// Reports and says the outputs that closed by themselves, without where they sent to.
    fn say_ended(&mut self, ended: Vec<Ended>) {
        for Ended {
            kind,
            reason,
            error,
        } in ended
        {
            let name = match kind {
                LiveOutputKind::Midi => "midi",
                LiveOutputKind::Osc => "osc",
            };
            let key = match reason {
                LiveOutputEnd::Failed => "announce-live-output-failed",
                LiveOutputEnd::TooManyNotes => "announce-live-output-too-many",
                LiveOutputEnd::OtherData => "announce-live-output-other-data",
            };
            self.sink.emit(Event::LiveOutputClosed {
                kind,
                reason,
                error,
            });
            self.announce_audio(key, &Args::new().text("kind", name));
        }
    }

    /// Drops the player (closing the device) and pauses a playing transport.
    fn close(&mut self) {
        self.refresh();
        self.drop_player();
        if self.model.status == PlaybackStatus::Playing {
            self.now_paused();
        }
    }

    fn load(&mut self, score: Option<Arc<Score>>, place: Place) {
        self.close();
        // A loop over the whole sound goes on covering all of it when an edit changes how long
        // it is; one that was set around a part keeps its seconds.
        let before = self.duration();
        let whole = |range: LoopSpan| range.start_s <= 0.0 && range.end_s >= before;
        let loops_whole = self.model.loop_range.is_some_and(whole);
        self.score = score;
        let ended = self.outputs.load(self.score.as_deref());
        self.say_ended(ended);
        let duration = self.duration();
        if loops_whole && self.score.is_some() {
            self.model.loop_range = Some(LoopSpan {
                start_s: 0.0,
                end_s: duration,
            });
        }
        if self.score.is_none() || place == Place::Start {
            self.model.status = PlaybackStatus::Stopped;
            self.model.position_s = 0.0;
        }
        if place == Place::Start {
            self.model.loop_range = None;
        }
        self.model.position_s = self.model.position_s.min(duration);
        if self
            .model
            .loop_range
            .is_some_and(|range| range.end_s > duration)
        {
            self.model.loop_range = None;
        }
        self.anchor();
    }

    /// Whether worker `session`'s Scores are the ones to play.
    fn follows(&self, session: u64) -> bool {
        self.model
            .live
            .as_ref()
            .is_some_and(|live| live.session == session)
    }

    /// Whether the sound of a live stream has not started yet.
    fn waiting(&self) -> bool {
        self.model.live.as_ref().is_some_and(|live| live.waiting)
    }

    /// Unloads everything, at the start of a stream's timeline.
    fn unload(&mut self) {
        self.close();
        self.score = None;
        self.outputs.load(None);
        self.refused = None;
        #[cfg(test)]
        {
            self.heard = (0.0, Vec::new());
        }
        self.instruments = Instruments::new();
        self.alarms.clear();
        self.model.status = PlaybackStatus::Stopped;
        self.model.position_s = 0.0;
        // A live stream has one speed and no loop.
        self.model.speed = 1.0;
        self.model.loop_range = None;
        // A filter belongs to the Score it was set on.
        self.model.excluded_tracks.clear();
    }

    /// Starts listening: nothing sounds until the first window has come.
    fn start_listening(&mut self, start: LiveStart) {
        let filters = if self.model.excluded_tracks.is_empty() {
            Filters::None
        } else {
            Filters::Lifted
        };
        self.unload();
        if start.play {
            self.model.status = PlaybackStatus::Playing;
        }
        if !self.streams.has_rows(&start.stream) {
            let name = self.streams.name(&start.stream);
            self.say(
                "stream-live-waiting",
                &Args::new().text("stream", name),
                Class::Status,
            );
        }
        self.model.live = Some(Listening {
            session: start.session,
            stream: start.stream,
            waiting: true,
            starting: None,
            said: false,
            filters,
            quiet: false,
            problem: None,
            about_sound: AboutSounds::default(),
        });
        self.anchor();
    }

    /// Ends listening, if there is any, and says so. The connection stays open.
    fn stop_listening(&mut self) {
        let Some(live) = self.model.live.take() else {
            return;
        };
        self.unload();
        let name = self.streams.name(&live.stream);
        self.say(
            "stream-live-stopped",
            &Args::new().text("stream", name),
            Class::Status,
        );
        self.anchor();
    }

    /// Starts the sound of a stream whose first window has come: "Listening live" is said
    /// first, and the sound waits for its end, up to [`START_LIMIT_MS`] (A11Y-20).
    fn start_sound(&mut self, now: u64) {
        let ready = self.model.status == PlaybackStatus::Playing && self.score.is_some();
        let Some(live) = self.model.live.as_mut().filter(|live| live.waiting) else {
            return;
        };
        if !ready {
            live.starting = None;
            return;
        }
        if !live.said {
            live.said = true;
            live.starting = Some(now + START_LIMIT_MS);
            let name = self.streams.name(&live.stream);
            let lifted = match live.filters {
                Filters::Lifted => "yes",
                Filters::None => "no",
            };
            let args = Args::new()
                .text("stream", name)
                .number("seconds", LAG)
                .text("lifted", lifted);
            self.say("stream-live-started", &args, Class::Status);
            return;
        }
        if live.starting.is_some_and(|limit| now < limit) && self.sequencer.speech_end_ms() > now {
            return;
        }
        live.waiting = false;
        live.starting = None;
        if let Err(error) = self.play() {
            self.now_paused();
            let now = self.now_ms();
            self.sequencer.push(
                Announcement::error(error.message.clone(), error.message.clone()),
                now,
            );
            self.sink.emit(Event::AudioFailed { error });
        }
        self.anchor();
    }

    /// Says once that the stream that is listened to has no new data: not while it is
    /// paused or disconnected, which is said by itself, nor before its first row.
    fn say_when_quiet(&mut self) {
        let playing = self.model.status == PlaybackStatus::Playing;
        let Some(live) = self.model.live.as_mut() else {
            return;
        };
        let quiet = playing && self.streams.ran_dry(&live.stream);
        let news = quiet && !live.quiet;
        live.quiet = quiet;
        if news {
            let name = self.streams.name(&live.stream);
            self.say(
                "stream-live-quiet",
                &Args::new().text("stream", name),
                Class::Stream,
            );
        }
    }

    /// Queues a message about the live sound.
    fn about_sound(&mut self, message: AboutSound) {
        let Some(live) = self.model.live.as_mut() else {
            return;
        };
        let about = &mut live.about_sound;
        if message == AboutSound::NotPlayed && std::mem::replace(&mut about.not_played, true) {
            return;
        }
        about.waiting.push_back(message);
    }

    /// Says the next message about the live sound itself, while it plays, and shows it beside
    /// the stream. Two never come right after each other.
    fn say_about_sound(&mut self) {
        let now = self.now_ms();
        let playing = self.model.status == PlaybackStatus::Playing && !self.waiting();
        let Some(live) = self.model.live.as_mut().filter(|_| playing) else {
            return;
        };
        if now < live.about_sound.from_ms {
            return;
        }
        let Some(message) = live.about_sound.waiting.pop_front() else {
            return;
        };
        live.about_sound.from_ms = now + ABOUT_SOUND_MS;
        let stream = live.stream.clone();
        let (code, key, args) = match message {
            AboutSound::OutOfRange(found) => (
                &codes::LIVE_OUT_OF_RANGE,
                "stream-live-out-of-range",
                out_of_range_args(&found),
            ),
            AboutSound::NotPlayed => (
                &codes::LIVE_NOT_PLAYED,
                "stream-live-not-played",
                Args::new().text("stream", self.streams.name(&stream)),
            ),
        };
        let Some(text) = self
            .localizer
            .as_ref()
            .and_then(|localizer| localizer.format(key, &args).ok())
        else {
            return;
        };
        self.sequencer
            .push_over_sound(Announcement::status(text.clone(), text.clone()), now);
        self.sink.emit(Event::LiveNotice {
            error: IpcError::new(code, text),
        });
    }

    /// A window that cannot be played: reported to the host, and said as an error once.
    /// What came before goes on.
    fn live_problem(&mut self, problem: String, what: &str) {
        self.sink.emit(Event::LiveNotice {
            error: IpcError::new(&codes::LIVE_COMPILE, format!("{what}: {problem}")),
        });
        let before = if self.score.is_some() { "yes" } else { "no" };
        let Some(live) = self.model.live.as_mut() else {
            return;
        };
        if live.problem.as_ref() == Some(&problem) {
            return;
        }
        live.problem = Some(problem.clone());
        let args = Args::new().text("problem", problem).text("before", before);
        self.announce_audio("stream-live-failed", &args);
    }

    /// Queues the catalogue's `key` as an announcement of `class`.
    fn say(&mut self, key: &str, args: &Args, class: Class) {
        let Some(text) = self
            .localizer
            .as_ref()
            .and_then(|localizer| localizer.format(key, args).ok())
        else {
            return;
        };
        let mut announcement = Announcement::status(text.clone(), text);
        announcement.class = class;
        let now = self.now_ms();
        self.sequencer.push(announcement, now);
    }

    fn configure(&mut self, config: OutputConfig) {
        let reopen = config.device != self.config.device
            || config.buffer_frames != self.config.buffer_frames;
        let latencies_changed = config.calibrated_latency_s != self.config.calibrated_latency_s;
        let volume = config.master_db();
        let volume_changed = (volume - self.config.master_db()).abs() > f64::EPSILON;
        self.sequencer.set_config(config.speech);
        self.sequencer.set_speech_off(config.speech_muted);
        if config.speech.route != SpeechRoute::SelfVoicing
            && let Some(Ok(speaker)) = &mut self.speaker
        {
            let _ = speaker.stop();
        }
        self.config = config;
        if reopen && self.player.is_some() {
            // A changed device pauses playback, and says so (sound-design §12 HS-05, F-304).
            // The new output has no name here: it opens with the next sound.
            let was_playing = self.model.status == PlaybackStatus::Playing;
            self.close();
            self.model.device = None;
            if was_playing && self.model.status == PlaybackStatus::Paused {
                self.say("announce-audio-output-chosen", &Args::new(), Class::Status);
            }
            self.anchor();
        } else {
            if volume_changed && let Some(player) = &mut self.player {
                player.send(Command::SetGain(GainTarget::Master, Db(volume)));
            }
            // A new calibration moves the playhead at once (B04-T04).
            if latencies_changed && self.player.is_some() {
                self.anchor();
            }
        }
    }

    fn act(&mut self, action: Action) -> Result<TransportState, IpcError> {
        match action {
            Action::State => {}
            Action::Pause | Action::Stop | Action::StopAll => self.fade_preview(),
            _ => self.end_preview(),
        }
        match action {
            Action::State => self.refresh(),
            // The sound of a stream starts with its first window ([`Control::start_sound`]).
            Action::Play if self.waiting() => self.model.status = PlaybackStatus::Playing,
            Action::Play => self.play()?,
            Action::Pause => {
                self.refresh();
                self.send(Command::Pause);
                if self.model.status == PlaybackStatus::Playing {
                    self.now_paused();
                }
            }
            Action::Stop if self.model.live.is_some() => self.stop_listening(),
            Action::Stop => {
                self.send(Command::Stop);
                self.model.status = PlaybackStatus::Stopped;
                self.model.position_s = 0.0;
                self.mark_stale();
            }
            Action::StopAll => {
                self.refresh();
                self.send(Command::StopAll);
                // Stop all audio stops speech too (A11Y-15).
                for output in self.sequencer.silence() {
                    self.carry_out(output);
                }
                if let Some(Ok(speaker)) = &mut self.speaker {
                    let _ = speaker.stop();
                }
                if self.model.status == PlaybackStatus::Playing {
                    self.now_paused();
                }
            }
            Action::Seek(seconds) => self.seek(seconds)?,
            Action::SeekBy(delta) => self.seek_by(delta)?,
            Action::Speed(_) | Action::Loop(Some(_)) if self.model.live.is_some() => {
                return Err(IpcError::new(
                    &codes::NOT_WHILE_LIVE,
                    "A live stream plays at its own speed and has no loop. Stop listening live first.",
                ));
            }
            Action::Speed(speed) => {
                if !(SPEED_RANGE.0..=SPEED_RANGE.1).contains(&speed) {
                    return Err(IpcError::new(
                        &codes::TRANSPORT_VALUE,
                        format!("A speed of {speed} is outside 0.25 to 4."),
                    ));
                }
                self.send(Command::SetSpeed(speed));
                self.model.speed = speed;
            }
            Action::Loop(range) => self.set_loop(range)?,
        }
        Ok(self.state())
    }

    fn require_score(&self) -> Result<(), IpcError> {
        if self.score.is_none() {
            return Err(IpcError::new(
                &codes::NOT_COMPILED,
                "There is no compiled Score to play.",
            ));
        }
        Ok(())
    }

    fn play(&mut self) -> Result<(), IpcError> {
        self.require_score()?;
        let live = self.live_target(self.model.position_s);
        let restart = live.is_some()
            || (self.model.position_s >= self.duration() && self.model.loop_range.is_none());
        if let Some(target) = live {
            self.model.position_s = target;
        } else if restart {
            self.model.position_s = 0.0;
        }
        if self.player.is_none() {
            self.open()?;
        } else if restart || self.model.status == PlaybackStatus::Stopped {
            self.seek_engine(self.model.position_s);
        }
        self.send(Command::Play);
        self.model.status = PlaybackStatus::Playing;
        Ok(())
    }

    /// How the output plans the Score: at 48 kHz (re-planned at the device's rate), with
    /// the Score's prepared instruments, so a `SoundFont` track plays its `SoundFont` and not
    /// the mallet (`SNR-RENDER-001`; C04-T04). Live swaps reuse it through the player.
    fn plan_config(&self) -> PlanConfig {
        PlanConfig::new(SampleRate::HZ_48000).with_instruments(self.instruments.clone())
    }

    /// Opens the device at the current levels and replays the transport onto the fresh graph.
    fn open(&mut self) -> Result<(), IpcError> {
        let Some(score) = self.score.clone() else {
            return self.require_score();
        };
        self.open_player(&score, self.plan_config())?;
        #[cfg(test)]
        {
            self.heard.0 = self.model.position_s;
        }
        if self.model.position_s > 0.0 {
            self.seek_engine(self.model.position_s);
        }
        if (self.model.speed - 1.0).abs() > f64::EPSILON {
            self.send(Command::SetSpeed(self.model.speed));
        }
        if let Some(range) = self.model.loop_range {
            let range = self.loop_frames(range);
            self.send(Command::SetLoop(range));
        }
        Ok(())
    }

    /// Opens the device at the current levels with `score`, stopped at its start.
    fn open_player(&mut self, score: &Score, plan: PlanConfig) -> Result<(), IpcError> {
        let mut stream = StreamConfig::default();
        if let Some(device) = &self.config.device {
            stream = stream.on_device(device.clone());
        }
        if let Some(frames) = self.config.buffer_frames {
            stream = stream.with_buffer(frames);
        }
        // In the graph before the device opens, so nothing is heard louder than the volume, and
        // nothing at all while sonification is off (A11Y-15, F-310).
        let duck = if self.sequencer.ducked() {
            DUCK_LEVEL
        } else {
            Db(0.0)
        };
        let levels = [
            (GainTarget::Master, Db(self.config.master_db())),
            (GainTarget::Duck, duck),
        ];
        let player =
            Player::open_with_levels((self.make)(), score.clone(), plan, stream, BLOCK, &levels)
                .map_err(|err| {
                    IpcError::new(
                        &codes::AUDIO_UNAVAILABLE,
                        format!("The audio device could not be opened: {err}."),
                    )
                })?;
        let (device, rate) = player
            .stream()
            .map(|stream| (stream.device().to_owned(), stream.sample_rate()))
            .unwrap_or_default();
        self.rate = SampleRate::new(rate).unwrap_or(SampleRate::HZ_48000);
        self.model.device = Some(device);
        self.player = Some(player);
        // Its engine counts from 0: what was waited for on another one is over.
        self.stale_until = 0;
        Ok(())
    }

    /// Plays `score` beside the loaded one ([`Transport::preview`]). The output plays one
    /// Score, so it is opened anew for this one, and again for the next sound of the loaded
    /// Score, whose place the model keeps.
    fn preview(&mut self, score: &Score, instruments: Instruments) -> Option<PreviewRefusal> {
        if self.model.live.is_some() {
            return Some(PreviewRefusal::Live);
        }
        if self.model.status == PlaybackStatus::Playing {
            return Some(PreviewRefusal::Playing);
        }
        self.drop_player();
        let plan = PlanConfig::new(SampleRate::HZ_48000).with_instruments(instruments);
        if self.open_player(score, plan).is_err() {
            return Some(PreviewRefusal::NoOutput);
        }
        self.send(Command::Play);
        let now = self.now_ms();
        let length = Seconds(self.cue_latency_s() + score.header.duration.0);
        self.sequencer.cue(now, length);
        self.preview = Some(now + crate::speech::millis(length));
        None
    }

    /// Ends a preview at once, so that the output is the loaded Score's again.
    fn end_preview(&mut self) {
        if self.preview.is_some() {
            self.drop_player();
            self.sequencer.cue_stopped(self.now_ms());
        }
    }

    /// Fades a preview out; [`Self::service`] closes its output after that.
    fn fade_preview(&mut self) {
        if self.preview.is_some() {
            self.send(Command::StopAll);
            let now = self.now_ms();
            self.sequencer.cue_stopped(now);
            self.preview = Some(now + PREVIEW_FADE_MS);
        }
    }

    fn seek(&mut self, seconds: f64) -> Result<(), IpcError> {
        self.require_score()?;
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(IpcError::new(
                &codes::TRANSPORT_VALUE,
                format!("{seconds} is not a position in seconds."),
            ));
        }
        let target = self.clamp_seek(seconds);
        self.seek_engine(target);
        self.model.position_s = target;
        if self.model.status == PlaybackStatus::Stopped && target > 0.0 {
            self.model.status = PlaybackStatus::Paused;
        }
        Ok(())
    }

    /// Moves the playhead by `delta` seconds from where it is now: the engine's position
    /// while playing, not the last anchor the UI saw, which can be 2 s old (B06-T06
    /// review). Clamped as [`Self::seek`] clamps.
    fn seek_by(&mut self, delta: f64) -> Result<(), IpcError> {
        self.require_score()?;
        if !delta.is_finite() {
            return Err(IpcError::new(
                &codes::TRANSPORT_VALUE,
                format!("{delta} is not a number of seconds."),
            ));
        }
        self.refresh();
        let (start, _) = self.seek_range();
        self.seek((self.model.position_s + delta).max(start))
    }

    /// Where a seek may go: the whole Score, or while live the band behind the newest data
    /// (`TransportState.liveBand`), so a seek stays where it is sent.
    fn seek_range(&self) -> (f64, f64) {
        self.live_band()
            .map_or((0.0, self.duration()), |band| (band.start_s, band.end_s))
    }

    /// `seconds` inside [`Self::seek_range`].
    fn clamp_seek(&self, seconds: f64) -> f64 {
        let (start, end) = self.seek_range();
        seconds.min(end).max(start)
    }

    fn seek_engine(&mut self, seconds: f64) {
        if let Some(frame) = Seconds(seconds).to_frames(self.rate) {
            self.send(Command::Seek(frame));
            self.mark_stale();
            #[cfg(test)]
            {
                self.heard.0 = seconds;
            }
        }
    }

    fn set_loop(&mut self, range: Option<LoopSpan>) -> Result<(), IpcError> {
        if let Some(span) = range {
            self.require_score()?;
            let duration = self.duration();
            let valid = span.start_s.is_finite()
                && span.end_s.is_finite()
                && span.start_s >= 0.0
                && span.start_s < span.end_s
                && span.end_s <= duration;
            if !valid {
                return Err(IpcError::new(
                    &codes::TRANSPORT_VALUE,
                    format!(
                        "A loop from {} to {} seconds does not fit a Score of {duration} seconds.",
                        span.start_s, span.end_s
                    ),
                ));
            }
        }
        let frames = range.and_then(|span| self.loop_frames(span));
        self.send(Command::SetLoop(frames));
        self.model.loop_range = range;
        Ok(())
    }

    fn loop_frames(&self, span: LoopSpan) -> Option<LoopRange> {
        Some(LoopRange {
            start: Seconds(span.start_s).to_frames(self.rate)?,
            end: Seconds(span.end_s).to_frames(self.rate)?,
        })
    }

    fn send(&mut self, command: Command) {
        if let Some(player) = &mut self.player {
            player.send(command);
        }
    }

    /// A point cue (B03-T09): not during playback, where the cursor follows the playhead
    /// silently (keyboard §9.2 item 3); otherwise on an open output, then the sequencer
    /// holds speech until it ends (A11Y-20, §9.2 item 1). Returns whether it played.
    ///
    /// The cue is heard one output latency after it is sent (p50 116.4 ms, p95 123.1 ms
    /// key to onset on HW-01, F-031), so speech waits for that latency plus the cue's own
    /// length: [`Self::cue_latency_s`] (#513 review; "by ear on HW-01" is TODO(verify)).
    fn cue(&mut self, cue: Cue) -> bool {
        if self.model.status == PlaybackStatus::Playing {
            return false;
        }
        self.end_preview();
        // An output that cannot open plays no cue; the announcement still follows.
        if self.player.is_none() && self.open().is_err() {
            return false;
        }
        self.send(Command::Cue(cue));
        let now = self.now_ms();
        let latency = self.cue_latency_s();
        self.sequencer.cue(now, Seconds(latency + cue.duration.0));
        true
    }

    /// How long after it is sent a cue is heard, for holding speech: the device's
    /// calibrated latency (ADR-0016) when there is one, else the backend's reported latency
    /// but never less than [`UNCALIBRATED_CUE_LATENCY_S`], because cpal under-reports it
    /// (31.8 ms reported against 112 ms measured on HW-01, F-033).
    fn cue_latency_s(&self) -> f64 {
        if let Some(calibrated) = self.calibrated_latency_s() {
            return calibrated;
        }
        self.reported_latency_s()
            .unwrap_or(0.0)
            .max(UNCALIBRATED_CUE_LATENCY_S)
    }

    /// The open output's latency in seconds: the device's calibrated latency (ADR-0016),
    /// else the backend's reported latency, else `None` (ADR-0017 "Clock anchors").
    fn output_latency_s(&self) -> Option<f64> {
        self.calibrated_latency_s()
            .or_else(|| self.reported_latency_s())
    }

    /// The calibrated latency in seconds of the device that plays now (ADR-0016), if the user
    /// stored one. The device's ID stays on the control thread, like the settings (rule 9).
    fn calibrated_latency_s(&self) -> Option<f64> {
        let device = self.player.as_ref()?.device_id()?;
        self.config.calibrated_latency_s.get(device).copied()
    }

    /// Which output the open device plays through.
    fn output(&self) -> Option<OutputMode> {
        OutputMode::of(self.player.as_ref()?.stream()?.output())
    }

    /// The open stream's latency as the backend reports it, in seconds.
    fn reported_latency_s(&self) -> Option<f64> {
        self.player
            .as_ref()
            .and_then(|player| player.stream())
            .and_then(|stream| stream.latency().reported)
            .map(|latency| latency.as_secs_f64())
    }

    fn mark_stale(&mut self) {
        self.mark_stale_for(2);
    }

    fn mark_stale_for(&mut self, blocks: u64) {
        if let Some(player) = &mut self.player {
            self.stale_until = player.state().blocks + blocks;
        }
    }

    /// Takes the playhead from the engine while playing.
    fn refresh(&mut self) {
        if self.model.status != PlaybackStatus::Playing {
            return;
        }
        let Some(player) = &mut self.player else {
            return;
        };
        let engine = player.state();
        if engine.blocks >= self.stale_until && engine.blocks > 0 {
            self.model.position_s = position(engine.graph.position, self.rate);
            #[cfg(test)]
            self.note_heard();
        }
    }

    /// Notes the data events between the last position noted and this one.
    #[cfg(test)]
    fn note_heard(&mut self) {
        let (from, to) = (self.heard.0, self.model.position_s);
        let Some(score) = self.score.as_ref().filter(|_| to > from) else {
            return;
        };
        self.heard.0 = to;
        for track in score.tracks.iter().filter(|t| t.role == TrackRole::Data) {
            for event in &track.events {
                let at = event.start().0;
                if (from..to).contains(&at) {
                    self.heard.1.push(Heard {
                        track: track.id.to_string(),
                        at,
                        cents: match event {
                            ScoreEvent::Note(note) => note.pitch.0,
                            _ => 0.0,
                        },
                    });
                }
            }
        }
    }

    /// The control tick: services the player, follows the playhead, stops at the end and
    /// sends periodic clock anchors.
    fn service(&mut self) {
        if self.model.live.is_some()
            && let Some(score) = self.refused.take()
        {
            self.live_score(score);
        }
        // The next sound of the loaded Score opens its own output.
        if self.preview.is_some_and(|until| self.now_ms() >= until) {
            self.drop_player();
        }
        let Some(player) = &mut self.player else {
            return;
        };
        match player.tick() {
            Ok(Some(PlayerEvent::DeviceChanged { device })) => {
                // The player rebuilt the stream paused (HS-05); the model follows.
                self.stale_until = 0;
                if let Some(rate) = player
                    .stream()
                    .and_then(|stream| SampleRate::new(stream.sample_rate()))
                {
                    self.rate = rate;
                }
                let was_playing = self.model.status == PlaybackStatus::Playing;
                if was_playing {
                    self.now_paused();
                }
                self.model.device = Some(device.clone());
                let args = Args::new()
                    .text("device", device.clone())
                    .text("paused", if was_playing { "yes" } else { "no" });
                self.sink.emit(Event::DeviceChanged { device });
                self.announce_audio("announce-audio-device-changed", &args);
                // The rebuilt output is paused, and a preview is not worth going on with.
                self.end_preview();
                self.anchor();
                return;
            }
            Ok(_) => {}
            Err(err) => {
                self.drop_player();
                self.model.device = None;
                let was_playing = self.model.status == PlaybackStatus::Playing;
                if was_playing {
                    self.now_paused();
                }
                let args = Args::new()
                    .text("detail", err.to_string())
                    .text("paused", if was_playing { "yes" } else { "no" });
                self.announce_audio("announce-audio-lost", &args);
                self.sink.emit(Event::AudioFailed {
                    error: IpcError::new(
                        &codes::AUDIO_UNAVAILABLE,
                        format!("Audio output stopped: {err}. Playback is paused."),
                    ),
                });
                self.anchor();
                return;
            }
        }
        self.model.xruns = self.model.xruns_closed + player.state().xruns;
        if self.model.status != PlaybackStatus::Playing {
            return;
        }
        self.refresh();
        let duration = self.duration();
        let live = self.model.live.is_some();
        if !live && self.model.loop_range.is_none() && self.model.position_s >= duration {
            // What is due up to the very end, before the transport is back at the start.
            self.send_outputs();
            self.send(Command::Stop);
            self.model.status = PlaybackStatus::Stopped;
            self.model.position_s = 0.0;
            self.mark_stale();
            self.sink.emit(Event::PlaybackFinished {
                duration_s: duration,
            });
            self.anchor();
            return;
        }
        if live && !self.waiting() {
            self.follow(false);
        }
        if self.anchors.due(Instant::now()) {
            self.anchor();
        }
    }

    /// Meter frames (B01-T04): at most every [`METER_PERIOD`] while playing, then one last
    /// frame with zero peaks when playback stops, pauses or loses its device, so a meter
    /// never freezes at the last peak.
    fn meter_tick(&mut self) {
        let playing = self.model.status == PlaybackStatus::Playing && self.player.is_some();
        if playing {
            let now = Instant::now();
            if self.meters.due(now) {
                self.meters.sent(now);
                self.metering = true;
                let levels = self
                    .player
                    .as_mut()
                    .map(|player| player.state().graph.meter)
                    .unwrap_or_default();
                self.send_meter(MeterFrame::new(
                    0,
                    self.model.position_s,
                    levels.peak,
                    levels.limiting,
                ));
            }
        } else if self.metering {
            self.metering = false;
            // The next play sends its first frame at once.
            self.meters = Pacer::new(METER_PERIOD);
            self.send_meter(MeterFrame::last(0, self.model.position_s));
        }
    }

    fn send_meter(&mut self, mut frame: MeterFrame) {
        self.meter_seq += 1;
        frame.seq = self.meter_seq;
        self.sink.meters(frame);
    }

    /// Closes the player, keeping its underrun count.
    fn drop_player(&mut self) {
        if let Some(player) = &mut self.player {
            self.model.xruns = self.model.xruns_closed + player.state().xruns;
        }
        self.model.xruns_closed = self.model.xruns;
        self.player = None;
        self.preview = None;
    }

    /// In live mode, the band behind the newest data the playhead is kept in, from
    /// `2 × LAG` to `LAG / 4` before the end, and from the playhead on while it is further
    /// behind, so that a seek back never goes forward; `None` outside live mode. Reported in
    /// `TransportState.liveBand`, so a seek can stay inside it (B06-T06).
    fn live_band(&self) -> Option<LiveBand> {
        self.model.live.as_ref()?;
        self.score.as_ref()?;
        let duration = self.duration();
        Some(LiveBand {
            start_s: (duration - 2.0 * LAG).min(self.model.position_s).max(0.0),
            end_s: (duration - LAG / 4.0).max(0.0),
        })
    }

    /// In live mode, where the playhead belongs when `position` has left the band behind
    /// the newest data, from `2 × LAG` to `LAG / 4` before the end: `LAG` before the end.
    /// `None` inside the band or outside live mode. Only for Play: what came while the
    /// listener had paused is not played.
    fn live_target(&self, position: f64) -> Option<f64> {
        self.model.live.as_ref()?;
        let duration = self.duration();
        let target = (duration - LAG).max(0.0);
        let band = duration - 2.0 * LAG..=duration - LAG / 4.0;
        (!band.contains(&position)).then_some(target)
    }

    /// While a live stream plays, keeps the playhead near [`LAG`] behind the newest data, and
    /// plays every row once. Too far behind, as after a burst of rows or a stall of the
    /// machine, it passes over what is silent and plays the rest faster; nearly at the end it
    /// plays slower, which only a new window (`window`) starts: a stream that ends or pauses
    /// is not drawn out. Rows are lost only when they have left the window before their turn.
    fn follow(&mut self, window: bool) {
        let behind = |control: &Self| control.duration() - control.model.position_s;
        if behind(self) > 2.0 * LAG {
            let edge = self.duration() - LAG;
            let from = self.model.position_s;
            let next = self.score.as_ref().and_then(|score| unheard(score, from));
            let target = next.map_or(edge, |next| next.min(edge));
            if target - from > SILENCE_S {
                self.go_to(target);
            }
        }
        let behind = behind(self);
        let speed = self.model.speed;
        if behind > 2.0 * LAG {
            self.live_speed(CATCH_UP);
        } else if window && behind < LAG / 4.0 {
            self.live_speed(HOLD_BACK);
        } else if (speed > 1.0 && behind <= LAG)
            || (speed < 1.0 && (behind >= LAG || behind <= 0.0))
        {
            self.live_speed(1.0);
        }
    }

    /// Moves the playhead of a live stream, whose newest window may still have to be swapped in.
    fn go_to(&mut self, seconds: f64) {
        self.seek_engine(seconds);
        self.mark_stale_for(LIVE_SEEK_BLOCKS);
        self.model.position_s = seconds;
        self.anchor();
    }

    /// Playback has paused. A live stream's catch-up ends with it, before a reply or an anchor
    /// is made of the state, so that the page never goes on showing its speed.
    fn now_paused(&mut self) {
        self.model.status = PlaybackStatus::Paused;
        if self.model.live.is_some() {
            self.model.speed = 1.0;
            self.send(Command::SetSpeed(1.0));
        }
    }

    /// Plays the live stream at `speed`, and tells the page, whose playhead follows it.
    fn live_speed(&mut self, speed: f64) {
        if (self.model.speed - speed).abs() > f64::EPSILON {
            self.send(Command::SetSpeed(speed));
            self.model.speed = speed;
            self.anchor();
        }
    }

    /// Takes the newest live window's Score: swapped in while the device is open, kept for
    /// `play` otherwise. While playing, [`Self::follow`] says where the playhead goes; a
    /// transport that is not playing waits at the live edge.
    fn live_score(&mut self, score: Arc<Score>) {
        if let Some(player) = &mut self.player {
            match player.swap(Score::clone(&score)) {
                Ok(()) => {}
                // Tried again in the next step, unless a newer window has come.
                Err(sonarithm_audio::PlayerError::SwapBusy) => {
                    self.refused = Some(score);
                    return;
                }
                Err(err) => {
                    self.live_problem(err.to_string(), "A live window could not be planned");
                    return;
                }
            }
        }
        self.refused = None;
        self.refresh();
        let before = self.score.replace(Arc::clone(&score));
        if let Some(live) = self.model.live.as_mut() {
            live.problem = None;
        }
        // The first sound finds its own place.
        if self.model.status == PlaybackStatus::Playing && !self.waiting() {
            let at = self.model.position_s;
            if let Some(before) = before {
                if left_unheard(&before, &score, at) {
                    self.about_sound(AboutSound::NotPlayed);
                }
                if let Some(late) = came_late(&before, &score, at) {
                    self.go_to(late);
                }
            }
            self.follow(true);
            return;
        }
        let target = (self.duration() - LAG).max(0.0);
        self.seek_engine(target);
        self.model.position_s = target;
        if self.model.status == PlaybackStatus::Stopped && target > 0.0 {
            self.model.status = PlaybackStatus::Paused;
        }
        self.anchor();
    }

    /// Whether something sounds now. A live stream does not while its first window is on its
    /// way, nor when it has run dry: the playhead has come to the end of what has arrived.
    fn sounding(&self) -> bool {
        let live = self.model.live.as_ref();
        self.model.status == PlaybackStatus::Playing
            && live.is_none_or(|live| !live.waiting && self.model.position_s < self.duration())
    }

    /// Speaks and logs a device change or loss in words (HS-05). Device loss is one of the
    /// few assertive announcements (08 §4), and an error announcement is never dropped.
    fn announce_audio(&mut self, key: &str, args: &Args) {
        let Some(text) = self
            .localizer
            .as_ref()
            .and_then(|localizer| localizer.format(key, args).ok())
        else {
            return;
        };
        let now = self.now_ms();
        self.sequencer
            .push(Announcement::error(text.clone(), text), now);
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// One step of the sequencer (08 §4).
    fn speak(&mut self) {
        let now = self.now_ms();
        #[expect(
            clippy::cast_precision_loss,
            reason = "milliseconds since the thread started, far below 2^52"
        )]
        let now_s = Seconds(now as f64 / 1_000.0);
        self.start_sound(now);
        self.say_when_quiet();
        self.say_about_sound();
        // What is for the log only, after what is spoken in the same step.
        let mut logged = Vec::new();
        for announcement in self.streams.tick(now_s) {
            if announcement.speak {
                self.sequencer.push(announcement, now);
            } else {
                logged.push(announcement);
            }
        }
        // Status and stream messages wait only while something sounds (keyboard §9.2, item 3).
        let playing = self.sounding();
        let listening = self.model.status == PlaybackStatus::Playing
            && self.model.live.as_ref().is_some_and(|live| !live.waiting);
        let playhead = listening.then_some(self.model.position_s);
        // The alarms to be spoken in this step, by their order in the queue.
        let mut alarms = BTreeMap::new();
        for alarm in self.alarms.due(playhead) {
            let announcement = alarm.announcement.clone();
            if self.streams.alarm(&alarm, now_s) {
                alarms.insert(self.sequencer.push(announcement, now), alarm);
            } else {
                logged.push(announcement);
            }
        }
        let speaking = match (&self.speaker, self.sequencer.config().route) {
            (Some(Ok(speaker)), SpeechRoute::SelfVoicing) => speaker.is_speaking(),
            _ => None,
        };
        for output in self.sequencer.poll(now, playing, speaking) {
            if let Some(seq) = self.carry_out(output) {
                alarms.remove(&seq);
            }
        }
        // Whatever is left was not spoken: the queue lets errors out at once, so only a
        // failed route leaves one.
        for alarm in alarms.values() {
            self.streams.alarm_unspoken(alarm);
        }
        for announcement in logged {
            let output = self.sequencer.log(announcement, now);
            self.carry_out(output);
        }
    }

    /// Does what the sequencer asks. Returns the order of an announcement that was spoken, or
    /// handed to the host to speak.
    fn carry_out(&mut self, output: Output) -> Option<u64> {
        match output {
            Output::Pause => {
                if self.act(Action::Pause).is_ok() {
                    self.anchor();
                }
            }
            Output::Duck(on) => {
                let level = if on { DUCK_LEVEL } else { Db(0.0) };
                self.send(Command::SetGain(GainTarget::Duck, level));
            }
            Output::Deliver(delivery) => {
                return self.deliver(&delivery).then_some(delivery.seq);
            }
            Output::Log(delivery) => {
                let mut info = crate::speech::info(&delivery, false);
                info.muted = true;
                info.ticket = self.sequencer.ticket(delivery.seq);
                self.sink.emit(Event::Announcement(info));
            }
        }
        None
    }

    /// Speaks a delivery through self-voicing when that is the route and a speaker opens,
    /// and always sends it to the host, which shows it and, unless it was self-voiced,
    /// passes it to the screen reader. Returns whether the listener's route has it: `false`
    /// when self-voicing could not speak it, since a listener who chose it may have no
    /// screen reader.
    fn deliver(&mut self, delivery: &Delivery) -> bool {
        let mut self_voiced = false;
        if self.sequencer.config().route == SpeechRoute::SelfVoicing {
            if self.speaker.is_none() {
                self.speaker = self
                    .speaker_source
                    .as_ref()
                    .map(|source| source.make().map_err(|_| ()));
            }
            if let Some(Ok(speaker)) = &mut self.speaker {
                self_voiced = speaker
                    .speak(&delivery.announcement.speech, delivery.interrupt)
                    .is_ok();
            }
        }
        let mut info = crate::speech::info(delivery, self_voiced);
        info.ticket = self.sequencer.ticket(delivery.seq);
        self.sink.emit(Event::Announcement(info));
        self_voiced || self.sequencer.config().route != SpeechRoute::SelfVoicing
    }

    fn anchor(&mut self) {
        self.seq += 1;
        self.anchors.sent(Instant::now());
        let host_time_s = self
            .player
            .as_mut()
            .and_then(|player| player.state().host_time)
            .map(|time| time.as_secs_f64());
        let output_latency_s = self.output_latency_s();
        self.sink.emit(Event::Clock(ClockAnchor {
            transport: self.state(),
            host_time_s,
            output_latency_s,
            seq: self.seq,
        }));
    }
}

fn position(frames: Frames, rate: SampleRate) -> f64 {
    frames.to_seconds(rate).0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A control thread's state on the null backend, without its thread.
    fn null_control() -> Control<NullBackend, impl Fn() -> NullBackend> {
        control_with(NullConfig::new(48_000, BLOCK), OutputConfig::default())
    }

    fn control_with(
        null: NullConfig,
        config: OutputConfig,
    ) -> Control<NullBackend, impl Fn() -> NullBackend> {
        let mut control = Control::new(
            move || NullBackend::new(null),
            unplug_null,
            config,
            Arc::new(crate::events::NullSink),
            None,
        );
        let score = sonarithm_render::fixtures::benchmark_score(2.0, 1);
        control.load(Some(Arc::new(score)), Place::Start);
        control
    }

    /// The loudest sample of the first tenth of a second of sound after Play opened the output
    /// with `config`, while speech holds the sound down if `ducked`.
    fn loudest_at_start(config: OutputConfig, ducked: bool) -> f32 {
        let mut null = NullConfig::new(48_000, BLOCK);
        null.capture = 2 * 48_000;
        let mut control = control_with(null, config);
        if ducked {
            let now = control.now_ms();
            let text = "A long text, so that it is still being spoken when the sound starts.";
            control.sequencer.push(Announcement::error(text, text), now);
            control.sequencer.poll(now, true, None);
            assert!(control.sequencer.ducked());
        }
        control.play().unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut heard = Vec::new();
        while heard.len() < 2 * 4_800 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            let captured = control
                .player
                .as_mut()
                .unwrap()
                .backend_mut()
                .take_captured();
            let silent = |sample: &f32| *sample == 0.0;
            if heard.is_empty() {
                heard.extend(captured.into_iter().skip_while(silent));
            } else {
                heard.extend(captured);
            }
        }
        assert!(heard.len() >= 2 * 4_800, "the Score sounds");
        heard
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
    }

    /// A11Y-15, F-310: an output that Play opens is never louder than the volume that is set,
    /// from its first sample, and is as good as silent while sonification is off. The 20 dB of
    /// the start-up ramp leave room for a Score with several voices.
    #[test]
    fn a11y_15_an_opened_output_starts_at_the_volume() {
        let quiet = OutputConfig {
            volume_db: -60.0,
            ..OutputConfig::default()
        };
        let peak = loudest_at_start(quiet.clone(), false);
        assert!(peak <= 1e-3, "at -60 dB: {peak}");
        let off = OutputConfig {
            sonification_muted: true,
            ..OutputConfig::default()
        };
        let peak = loudest_at_start(off, false);
        assert!(peak <= 1e-6, "with sonification off: {peak}");
        // A11Y-20: speech that started before the output opened holds it down as well.
        let peak = loudest_at_start(quiet, true);
        assert!(peak <= 1e-4, "at -60 dB under speech: {peak}");
    }

    fn point_cue() -> Cue {
        Cue {
            frequency: sonarithm_core::Hz(660.0),
            gain: sonarithm_core::Db(-6.0),
            pan: sonarithm_core::Pan::CENTRE,
            instrument: sonarithm_render::Instrument::default(),
            duration: Seconds(0.12),
        }
    }

    fn delivered(outputs: &[crate::speech::Output]) -> bool {
        outputs
            .iter()
            .any(|output| matches!(output, crate::speech::Output::Deliver(_)))
    }

    /// Listening to stream `s1`, whose sound has started.
    fn listening() -> Listening {
        Listening {
            session: 1,
            stream: "s1".to_owned(),
            waiting: false,
            starting: None,
            said: true,
            filters: Filters::None,
            quiet: false,
            problem: None,
            about_sound: AboutSounds::default(),
        }
    }

    /// A control thread's state that monitors a live stream, playing at 4 s, and what it
    /// sends to the host.
    fn monitoring() -> (
        Control<NullBackend, impl Fn() -> NullBackend>,
        crate::CollectingSink,
    ) {
        let sink = crate::CollectingSink::new();
        let mut control = null_control();
        control.sink = Arc::new(sink.clone());
        control.model.live = Some(listening());
        control.model.status = PlaybackStatus::Playing;
        control.model.position_s = 4.0;
        // Longer than the tests play, so the stream does not run dry.
        let mut score = Score::clone(control.score.as_ref().unwrap());
        score.header.duration = Seconds(100.0);
        control.score = Some(Arc::new(score));
        control.speak();
        (control, sink)
    }

    fn alarm(condition: &str, row: u32) -> LiveAlarm {
        let text = format!("Alarm: {condition} {row}");
        LiveAlarm {
            stream: "s1".to_owned(),
            condition: condition.to_owned(),
            row: u64::from(row),
            sounded_s: f64::from(row),
            announcement: Announcement::error(text.clone(), text),
        }
    }

    /// The texts sent to the host, and whether each is for the log only.
    fn said(sink: &crate::CollectingSink) -> Vec<(String, bool)> {
        sink.events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Announcement(info) => Some((info.speech, info.muted)),
                _ => None,
            })
            .collect()
    }

    /// Keyboard §9.1, SDR-35: two conditions that alarm in the same step are both spoken,
    /// and neither a position text nor a status text replaces one. While they stay on, the
    /// next alarm of each is logged with its full text and not spoken.
    #[test]
    fn sdr_35_two_alarms_at_once_are_both_spoken_and_their_repeats_logged() {
        let (mut control, sink) = monitoring();
        let alarms = [
            alarm("heat", 5),
            alarm("load", 5),
            alarm("heat", 7),
            alarm("load", 7),
        ];
        control.alarms.window(alarms.to_vec(), 0);
        control.model.position_s = 6.0;
        let now = control.now_ms();
        for class in [Class::Navigation, Class::Status] {
            let mut other = Announcement::status("12.5", "12.5");
            other.class = class;
            control.sequencer.push(other, now);
        }
        control.speak();
        let heard = |text: &str| (text.to_owned(), false);
        assert_eq!(
            said(&sink),
            [heard("Alarm: heat 5"), heard("Alarm: load 5")]
        );

        control.model.position_s = 8.0;
        control.speak();
        let logged = |text: &str| (text.to_owned(), true);
        assert_eq!(
            said(&sink)[2..],
            [logged("Alarm: heat 7"), logged("Alarm: load 7")]
        );
    }

    /// 08 §4: a window whose Score cannot be swapped in, because the last swap still runs,
    /// has true alarms all the same. The next window may not hold them any more.
    #[test]
    fn sdr_35_a_window_that_cannot_be_swapped_in_still_alarms() {
        let (mut control, sink) = monitoring();
        control.open().unwrap();
        // Windows come faster than two swaps can wait, so some Scores are refused.
        // Without tracks, so that planning one takes no time.
        let mut empty = Score::clone(control.score.as_ref().unwrap());
        empty.tracks.clear();
        let mut refused = 0;
        for row in 5..45 {
            let score = Arc::new(empty.clone());
            let alarms = vec![alarm(&format!("condition {row}"), row)];
            control.handle(Message::LiveScore(
                1,
                Arc::clone(&score),
                alarms,
                row.into(),
            ));
            let playing = control.score.as_ref().unwrap();
            refused += u32::from(!Arc::ptr_eq(playing, &score));
        }
        assert!((1..40).contains(&refused), "{refused} of 40 were refused");
        let failed = |event: &Event| matches!(event, Event::LiveNotice { .. });
        assert!(
            !sink.events().iter().any(failed),
            "every Score can be planned"
        );
        control.model.status = PlaybackStatus::Playing;
        control.alarms.due(Some(4.0));
        control.model.position_s = 50.0;
        control.speak();
        assert_eq!(said(&sink).len(), 40, "{:?}", said(&sink));
    }

    /// B05's real-app run: a pause during a catch-up ends it before the reply and the clock
    /// anchor are made, whatever paused. The page keeps the last speed it was told.
    #[test]
    fn a_pause_during_a_catch_up_never_reports_its_speed() {
        type Pause = fn(&mut Control<NullBackend, Box<dyn Fn() -> NullBackend>>);
        let ways: [(&str, Pause); 4] = [
            ("Pause", |control| {
                control.act(Action::Pause).unwrap();
            }),
            ("Stop all audio", |control| {
                control.act(Action::StopAll).unwrap();
            }),
            ("another device", |control| {
                let mut config = control.config.clone();
                config.device = Some("other".to_owned());
                control.configure(config);
            }),
            ("a lost device", |control| {
                let backend = control.player.as_mut().unwrap().backend_mut();
                unplug_null(backend);
                control.service();
            }),
        ];
        for (way, pause) in ways {
            let sink = crate::CollectingSink::new();
            let null = NullConfig::new(48_000, BLOCK);
            let make: Box<dyn Fn() -> NullBackend> = Box::new(move || NullBackend::new(null));
            let config = OutputConfig::default();
            let mut control = Control::new(make, unplug_null, config, Arc::new(sink.clone()), None);
            let score = sonarithm_render::fixtures::benchmark_score(60.0, 1);
            control.load(Some(Arc::new(score)), Place::Start);
            control.open().unwrap();
            control.model.live = Some(listening());
            control.model.status = PlaybackStatus::Playing;
            control.live_speed(CATCH_UP);
            assert_eq!(control.state().speed, CATCH_UP);
            let before = sink.events().len();
            pause(&mut control);
            // What a reply to it holds.
            let state = control.state();
            assert_eq!(
                (state.status, state.speed),
                (PlaybackStatus::Paused, 1.0),
                "{way}"
            );
            let anchors: Vec<f64> = sink
                .events()
                .into_iter()
                .skip(before)
                .filter_map(|event| match event {
                    Event::Clock(anchor) => Some(anchor.transport.speed),
                    _ => None,
                })
                .collect();
            assert!(
                anchors.iter().all(|speed| (speed - 1.0).abs() < 1e-9),
                "{way}: {anchors:?}"
            );
        }
        // Stop ends listening, and with it everything of it.
        let (mut control, _) = monitoring();
        control.live_speed(CATCH_UP);
        let reply = control.act(Action::Stop).unwrap();
        assert_eq!((reply.live, reply.speed), (false, 1.0));
    }

    /// B05's real-app run: the engine counts its blocks from 0 again when an output opens, so
    /// what was waited for on the last one says nothing about this one. The position of the
    /// next sound stood still for up to as long as the last output had played, and then jumped.
    #[test]
    fn the_position_moves_at_once_on_a_newly_opened_output() {
        // However slow the machine is; a position that stands still does so for longer.
        let wait = |control: &mut Control<NullBackend, _>,
                    done: fn(&mut Player<_>, f64) -> bool| {
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                control.service();
                let position = control.model.position_s;
                if done(control.player.as_mut().unwrap(), position) {
                    return true;
                }
                if Instant::now() > deadline {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let mut control = null_control();
        let long = sonarithm_render::fixtures::benchmark_score(60.0, 1);
        control.load(Some(Arc::new(long)), Place::Start);
        control.play().unwrap();
        // A seek to 10 s after an hour and a half of blocks, which the engine has taken.
        let long_played = |control: &mut Control<NullBackend, _>| {
            control.seek(10.0).unwrap();
            control.stale_until += 1_000_000;
            let taken = |player: &mut Player<_>, _| player.state().graph.position.0 > 480_000;
            assert!(wait(control, taken));
        };
        long_played(&mut control);
        control.load(control.score.clone(), Place::Keep);
        control.model.position_s = 0.0;
        control.play().unwrap();
        assert!(wait(&mut control, |_, at| at > 0.0), "another sound");

        long_played(&mut control);
        unplug_null(control.player.as_mut().unwrap().backend_mut());
        control.service();
        assert_eq!(control.model.status, PlaybackStatus::Paused);
        control.play().unwrap();
        assert!(wait(&mut control, |_, at| at > 10.5), "another device");
    }

    /// Two messages about the live sound are 20 seconds apart, and none comes while it is
    /// paused.
    #[test]
    fn messages_about_the_live_sound_do_not_come_right_after_each_other() {
        let (mut control, sink) = monitoring();
        control.about_sound(AboutSound::OutOfRange(OutOfRange {
            field: "load".to_owned(),
            ends: [true, true],
            range: [40.0, 80.0],
            better: false,
        }));
        control.about_sound(AboutSound::NotPlayed);
        control.about_sound(AboutSound::NotPlayed);
        control.model.status = PlaybackStatus::Paused;
        control.speak();
        assert!(said(&sink).is_empty(), "{:?}", said(&sink));
        control.model.status = PlaybackStatus::Playing;
        let first = "Many values of load are below or above the range you hear, 40 to 80. Those \
                     below sound the same, and so do those above.";
        for _ in 0..3 {
            control.speak();
        }
        assert_eq!(said(&sink), [(first.to_owned(), false)]);
        // Twenty seconds later the other one comes, once.
        let wait = control.model.live.as_ref().unwrap().about_sound.from_ms - control.now_ms();
        assert!((19_000..=20_000).contains(&wait), "{wait}");
        control.epoch -= Duration::from_millis(wait);
        for _ in 0..3 {
            control.speak();
        }
        assert_eq!(said(&sink).len(), 2, "{:?}", said(&sink));
    }

    /// A speech engine that refuses every text until `works` is set.
    struct Failing {
        works: Arc<std::sync::atomic::AtomicBool>,
    }

    impl Speaker for Failing {
        fn speak(&mut self, _: &str, _: bool) -> Result<(), sonarithm_speech::SpeechError> {
            if self.works.load(std::sync::atomic::Ordering::Acquire) {
                Ok(())
            } else {
                Err(sonarithm_speech::SpeechError::Failed("refused".to_owned()))
            }
        }

        fn stop(&mut self) -> Result<(), sonarithm_speech::SpeechError> {
            Ok(())
        }

        fn is_speaking(&self) -> Option<bool> {
            None
        }
    }

    /// An alarm that self-voicing could not speak does not count as said, so the next one of
    /// its condition is spoken; once one was, the next is logged only.
    #[test]
    fn sdr_35_an_alarm_that_could_not_be_spoken_does_not_count_as_said() {
        let (mut control, sink) = monitoring();
        let works = Arc::new(std::sync::atomic::AtomicBool::new(false));
        control.speaker = Some(Ok(Box::new(Failing {
            works: Arc::clone(&works),
        })));
        let mut config = control.sequencer.config();
        config.route = SpeechRoute::SelfVoicing;
        control.sequencer.set_config(config);
        control.alarms.window(
            vec![alarm("heat", 5), alarm("heat", 7), alarm("heat", 9)],
            0,
        );
        for position in [6.0, 8.0, 10.0] {
            control.model.position_s = position;
            control.speak();
            works.store(true, std::sync::atomic::Ordering::Release);
        }
        let muted: Vec<bool> = said(&sink).into_iter().map(|(_, muted)| muted).collect();
        assert_eq!(muted, [false, false, true], "{:?}", said(&sink));
    }

    /// A11Y-20 (keyboard §9.2 item 1): the first cue opens the output, and an
    /// announcement queued with it waits for the cue's end.
    #[test]
    fn a11y_20_speech_waits_for_the_point_cue() {
        let mut control = null_control();
        assert!(control.player.is_none());
        control.cue(point_cue());
        assert!(control.player.is_some(), "the first cue opens the output");
        // Read after the cue: opening the output takes a moment, and the hold starts when
        // the cue is sent.
        let now = control.now_ms();
        control
            .sequencer
            .push(Announcement::status("Point", "Point"), now);
        assert!(!delivered(&control.sequencer.poll(now + 1, false, None)));
        // The cue lasts 120 ms and an uncalibrated device is assumed to take at least
        // UNCALIBRATED_CUE_LATENCY_S (123.1 ms) to play it, so speech is still held at
        // 200 ms and due by 250 ms.
        assert!(!delivered(&control.sequencer.poll(now + 200, false, None)));
        assert!(delivered(&control.sequencer.poll(now + 250, false, None)));
    }

    /// B06-T06 review: Back and Forward move from the app core's own position, not the
    /// last state the UI saw, and stop at the Score's ends.
    #[test]
    fn b06_t06_relative_seeks_start_from_the_true_position() {
        let mut control = null_control();
        let at = |state: TransportState| state.position_s;
        assert!((at(control.act(Action::Seek(1.0)).unwrap()) - 1.0).abs() < 1e-9);
        assert!((at(control.act(Action::SeekBy(-0.25)).unwrap()) - 0.75).abs() < 1e-9);
        assert!((at(control.act(Action::SeekBy(0.5)).unwrap()) - 1.25).abs() < 1e-9);
        assert_eq!(at(control.act(Action::SeekBy(10.0)).unwrap()), 2.0);
        assert_eq!(at(control.act(Action::SeekBy(-10.0)).unwrap()), 0.0);
        assert!(control.act(Action::SeekBy(f64::NAN)).is_err());
    }

    /// B06-T06 review: while live, absolute and relative seeks land inside the band the
    /// state reports, so the position said is where the playhead is.
    #[test]
    fn b06_t06_live_seeks_stay_in_the_reported_band() {
        let mut control = null_control();
        control.model.live = Some(listening());
        let band = control.state().live_band.unwrap();
        let state = control.act(Action::Seek(1.9)).unwrap();
        assert_eq!(state.position_s, band.end_s);
        let state = control.act(Action::SeekBy(-10.0)).unwrap();
        assert_eq!(state.position_s, band.start_s);
    }

    /// A prepared instrument that plays silence: what the plan needs to know it exists.
    #[derive(Debug)]
    struct Silent;

    struct Quiet;

    impl sonarithm_core::engine::InstrumentVoices for Quiet {
        fn note_on(&mut self, _slot: usize, _frequency: f64, _gain: f32, _pan: f32) {}
        fn set_frequency(&mut self, _slot: usize, _frequency: f64) {}
        fn set_level(&mut self, _slot: usize, _gain: f32, _pan: f32) {}
        fn note_off(&mut self, _slot: usize) {}
        fn render(&mut self, _left: &mut [f32], _right: &mut [f32]) {}
        fn reset(&mut self) {}
    }

    impl PreparedInstrument for Silent {
        fn name(&self) -> &'static str {
            "font"
        }
        fn polyphony(&self) -> usize {
            4
        }
        fn voices(&self, _sample_rate: u32) -> Box<dyn sonarithm_core::engine::InstrumentVoices> {
            Box::new(Quiet)
        }
    }

    /// C04-T04: a loaded Score's prepared instruments reach the plan the output opens with,
    /// so a track that names a `SoundFont` plays it, not the mallet (`SNR-RENDER-001`); a load
    /// without them falls back, as before.
    #[test]
    fn c04_t04_the_output_plans_with_the_scores_instruments() {
        let mut score = sonarithm_render::fixtures::benchmark_score(2.0, 1);
        for track in &mut score.tracks {
            track.instrument = sonarithm_core::InstrumentRef("font".to_owned());
        }
        let fallback = |control: &Control<NullBackend, _>| {
            let planned =
                sonarithm_render::RenderPlan::build(&score, &control.plan_config()).unwrap();
            planned
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code.as_str() == "SNR-RENDER-001")
        };
        let mut control = null_control();
        assert!(
            fallback(&control),
            "no table: the mallet, with SNR-RENDER-001"
        );
        let table: Instruments = BTreeMap::from([(
            "font".to_owned(),
            Arc::new(Silent) as Arc<dyn PreparedInstrument>,
        )]);
        control.handle(Message::Load(
            Some(Arc::new(score.clone())),
            Place::Start,
            Vec::new(),
            table,
        ));
        assert!(!fallback(&control), "the table is planned with");
        control.act(Action::Play).unwrap();
        assert!(control.player.is_some(), "the output opened with it");
    }

    /// Keyboard §9.2 item 3: during playback the cursor follows the playhead silently, so a
    /// cue is dropped before it reaches the output.
    #[test]
    fn keyboard_9_2_no_point_cue_during_playback() {
        let mut control = null_control();
        control.model.status = PlaybackStatus::Playing;
        control.cue(point_cue());
        assert!(control.player.is_none(), "dropped, so nothing opened");
    }

    /// A short Score to preview, beside the loaded one of 2 s. Its longest notes have 0.4 s, so
    /// it cannot be shorter than that.
    fn phrase(seconds: f64) -> Arc<Score> {
        Arc::new(sonarithm_render::fixtures::benchmark_score(seconds, 1))
    }

    /// C04-T09: an instrument is heard beside the loaded Score, which stays where it is, and
    /// speech waits for its end (A11Y-20). Its output closes after it.
    #[test]
    fn a11y_20_a_preview_leaves_the_loaded_score_alone_and_speech_waits() {
        let mut control = null_control();
        control.act(Action::Seek(1.0)).unwrap();
        let before = control.state();
        assert_eq!(control.preview(&phrase(0.5), Instruments::new()), None);
        let now = control.now_ms();
        assert!(control.player.is_some());
        let state = control.state();
        assert_eq!(state.status, before.status);
        assert!((state.position_s - 1.0).abs() < 1e-9);
        assert!((state.duration_s - before.duration_s).abs() < 1e-9);
        control
            .sequencer
            .push(Announcement::status("Later", "Later"), now);
        assert!(!delivered(&control.sequencer.poll(now + 450, false, None)));
        assert!(delivered(&control.sequencer.poll(now + 800, false, None)));
        let deadline = Instant::now() + Duration::from_secs(10);
        while control.player.is_some() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            control.service();
        }
        assert!(control.player.is_none(), "its output is closed");
        // Play goes on with the loaded Score, from its place.
        control.act(Action::Play).unwrap();
        assert!(control.preview.is_none());
        assert!((control.model.position_s - 1.0).abs() < 1e-9);
    }

    /// C04-T09, A11Y-15: Stop all audio ends a preview and what waits for it, a second one
    /// takes the place of the first, and Play and a point cue get the loaded Score's output.
    #[test]
    fn a11y_15_a_preview_ends_when_it_is_stopped_or_something_else_sounds() {
        for end in [Action::StopAll, Action::Stop, Action::Pause] {
            let mut control = null_control();
            assert_eq!(control.preview(&phrase(2.0), Instruments::new()), None);
            control.act(end).unwrap();
            let now = control.now_ms();
            assert!(control.preview.unwrap() <= now + PREVIEW_FADE_MS);
            control
                .sequencer
                .push(Announcement::status("Next", "Next"), now);
            assert!(delivered(&control.sequencer.poll(now + 1, false, None)));
        }
        let mut control = null_control();
        assert_eq!(control.preview(&phrase(2.0), Instruments::new()), None);
        let first = control.preview.unwrap();
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(control.preview(&phrase(2.0), Instruments::new()), None);
        assert!(control.preview.unwrap() > first, "it starts again");
        assert!(control.cue(point_cue()));
        assert!(control.preview.is_none() && control.player.is_some());
        assert_eq!(control.preview(&phrase(2.0), Instruments::new()), None);
        control.act(Action::Play).unwrap();
        assert!(control.preview.is_none());
        assert_eq!(control.state().status, PlaybackStatus::Playing);
        // Now the loaded Score plays, so nothing else is started over it.
        assert_eq!(
            control.preview(&phrase(2.0), Instruments::new()),
            Some(PreviewRefusal::Playing)
        );
        assert_eq!(control.state().status, PlaybackStatus::Playing);
    }

    /// C04-T09: a live stream keeps its output, also while it is paused.
    #[test]
    fn a_preview_does_not_interrupt_a_live_stream() {
        let mut control = null_control();
        control.model.live = Some(listening());
        assert_eq!(
            control.preview(&phrase(0.5), Instruments::new()),
            Some(PreviewRefusal::Live)
        );
        assert!(control.player.is_none());
    }

    #[test]
    fn b01_t04_anchors_are_due_at_once_then_every_2_s() {
        let start = Instant::now();
        let mut anchors = Pacer::new(ANCHOR_PERIOD);
        assert!(anchors.due(start));
        anchors.sent(start);
        assert!(!anchors.due(start + Duration::from_millis(1_999)));
        assert!(anchors.due(start + Duration::from_secs(2)));
    }

    #[test]
    fn b01_t04_an_anchor_on_a_change_restarts_the_2_s_period() {
        let start = Instant::now();
        let mut anchors = Pacer::new(ANCHOR_PERIOD);
        anchors.sent(start);
        // A seek at 1.5 s sends an anchor; the next periodic one is 2 s after it.
        anchors.sent(start + Duration::from_millis(1_500));
        assert!(!anchors.due(start + Duration::from_secs(2)));
        assert!(!anchors.due(start + Duration::from_millis(3_499)));
        assert!(anchors.due(start + Duration::from_millis(3_500)));
    }

    #[test]
    fn b01_t04_meters_are_paced_at_30_hz() {
        let start = Instant::now();
        let mut meters = Pacer::new(METER_PERIOD);
        let mut sent = 0;
        // One simulated second of 10 ms control ticks.
        for tick in 0..100 {
            let now = start + TICK * tick;
            if meters.due(now) {
                meters.sent(now);
                sent += 1;
            }
        }
        // A tick lands on or after each 33.3 ms boundary: 25 frames at 40 ms spacing.
        assert!((25..=30).contains(&sent), "{sent}");
    }
}
