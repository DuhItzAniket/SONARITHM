// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! [`App`]: the session and the command bus behind the IPC protocol.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use sonarithm::{Compiled, DataBundle, Datasets, Normalization, RenderOptions, Sonarithm, Spec};
use sonarithm_audaxis::announce::{Announcement, Composer};
use sonarithm_core::TableId;
use sonarithm_core::nav::{NavKind, NavNodeId, NavTree};
use sonarithm_data::{BundleId, ReadOptions, Table, TileCache, read_file};
use sonarithm_i18n::Localizer;
use sonarithm_spec::Source;
use sonarithm_speech::WordsPerMinute;

use crate::codes;
use crate::events::EventSink;
use crate::history::History;
use crate::ipc::{
    ChannelLimitsInfo, CompileReport, ConceptInfo, Counts, DatasetSummary, DefaultInfo,
    DeviceSummary, DiagnosticInfo, Event, ExportRequest, ExportResult, FieldSummary, HistoryState,
    IpcError, JobKind, PROTOCOL_VERSION, PlaybackStatus, ProjectSummary, Reply, Request, ScoreInfo,
    SettingsNotice, SettingsNoticeInfo, SpecEffective, SpecPatchResult, SpecState, TrackInfo,
};
use crate::ipc::{LiveOutputInfo, LiveOutputOfferInfo, StreamOfferInfo};
use crate::jobs::{Failure, JobQueue, Output, Work};
use crate::outputs::Opener;
use crate::settings::{Settings, SettingsStore};
use crate::speech::{SequencerConfig, SpeakerSource};
use crate::streams::StreamConnector;
use crate::streams::{self, StreamAction};
use crate::transport::{Action, AudioOutput, LiveStart, OutputConfig, Place, Transport};

mod braille;
mod checks;
mod corrections;
pub(crate) mod cue;
mod cursor;
mod find;
mod functions;
mod listen;
#[cfg(test)]
mod live_tests;
mod modalities;
mod mode;
mod music;
mod nav;
#[cfg(test)]
mod place_tests;
mod playhead;
mod points;
mod profiles;
mod projects;
mod raster;
mod relink;
mod tutorial;

pub use checks::LintFixes;
pub use find::TableSearch;

/// How the app core starts.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct AppConfig {
    /// The folder for settings: the OS app-config folder (09 §5).
    pub config_dir: PathBuf,
    /// The audio output.
    pub audio: AudioOutput,
    /// The folder for autosaves: the OS app-data folder (09 §5); by default `config_dir`.
    pub data_dir: Option<PathBuf>,
    /// Makes the self-voicing speaker, if this host offers self-voicing (A11Y-19).
    pub speaker: Option<SpeakerSource>,
    /// Opens approved live streams (ADR-0012): `sonarithm_stream::connect` by default.
    pub streams: StreamConnector,
    /// Opens the live outputs that a person chose (ADR-0012): the system's MIDI ports and a
    /// UDP socket by default.
    pub outputs: Opener,
    /// The shortest gap between two autosaves: 30 s (RFC-0002 §8), shorter in tests.
    #[doc(hidden)]
    pub autosave_gap: Duration,
}

impl AppConfig {
    /// Settings in `config_dir`, audio on the system's devices.
    #[must_use]
    pub fn new(config_dir: impl Into<PathBuf>) -> Self {
        Self {
            config_dir: config_dir.into(),
            audio: AudioOutput::System,
            data_dir: None,
            speaker: None,
            streams: StreamConnector::default(),
            outputs: Opener::default(),
            autosave_gap: crate::autosave::AUTOSAVE_GAP,
        }
    }

    /// The same configuration with another gap between autosaves (tests).
    #[doc(hidden)]
    #[must_use]
    pub fn with_autosave_gap(mut self, gap: Duration) -> Self {
        self.autosave_gap = gap;
        self
    }

    /// The same configuration with another stream connector, such as a recording one in a
    /// test of the consent (B06-T06).
    #[must_use]
    pub fn with_stream_connector(mut self, streams: StreamConnector) -> Self {
        self.streams = streams;
        self
    }

    /// The same configuration with another opener of live outputs, such as a recording one in
    /// a test of the consent (C04-T09).
    #[must_use]
    pub fn with_output_opener(mut self, outputs: Opener) -> Self {
        self.outputs = outputs;
        self
    }

    /// The same configuration with optional self-voicing through `speaker` (B03-T07).
    #[must_use]
    pub fn with_speaker(mut self, speaker: SpeakerSource) -> Self {
        self.speaker = Some(speaker);
        self
    }

    /// The same configuration with autosaves under `data_dir`.
    #[must_use]
    pub fn with_data_dir(mut self, data_dir: impl Into<PathBuf>) -> Self {
        self.data_dir = Some(data_dir.into());
        self
    }

    /// The same configuration with another audio output, such as [`AudioOutput::null`].
    #[must_use]
    pub fn with_audio(mut self, audio: AudioOutput) -> Self {
        self.audio = audio;
        self
    }
}

/// How the project stores a dataset (RFC-0002 §15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stored {
    /// Copied into the project file.
    Embedded,
    /// Linked to the file it came from.
    Linked,
}

/// An open dataset.
struct Open {
    summary: DatasetSummary,
    bundle: DataBundle,
    /// The canonical file it was read from, if any: what a saved project links.
    origin: Option<PathBuf>,
    /// How the project stores it, as opened or last saved; `None` while it is new to the
    /// project (RFC-0002 §15).
    stored: Option<Stored>,
    /// For a dataset read from a chart: its corrections (C02-T06).
    chart: Option<corrections::ChartState>,
    /// For a dataset sampled from a function: its definition (C03-T08), which a project
    /// saves instead of its samples (RFC-0002 §12).
    function: Option<sonarithm::FunctionSpec>,
    /// That function's summary and critical points, once computed: `function_open` fills
    /// it, and `function_info` fills it on first use for a function reopened from a project,
    /// so a function is sampled once per open, not once per query (#520 review).
    function_info: Option<crate::ipc::FunctionInfo>,
    /// For data read from a file, the file's size and SHA-256 when it was read: what a
    /// saved link records (format 1.2, RFC-0008 §6).
    file: Option<crate::project::LinkedFile>,
}

/// What an undoable edit changed: the spec, or one chart dataset's corrections (C02-T06).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Snapshot {
    /// The spec text.
    Spec(Option<String>),
    /// A chart dataset's correction document (RFC-0005).
    Corrections { dataset: u64, text: String },
}

/// The headless app core: one session (open datasets, the spec, the last compiled Score
/// and its undo history), the transport, the job queue and the settings.
///
/// Every operation is a [`Request`] through [`App::dispatch`] (ADR-0017), except that a host
/// searches a table with [`App::table_search`] and hands on the UI's texts with
/// [`App::ui_texts`]. `App` is `Send`; a host keeps it behind one
/// lock. Its threads report through the [`EventSink`].
pub struct App {
    snr: Sonarithm,
    /// Opens approved streams (`stream_connect` only; ADR-0012).
    connector: StreamConnector,
    /// Opens live outputs (`live_output_open` only; ADR-0012).
    opener: Opener,
    /// The live output described last and not yet chosen, with its token.
    output_offer: Option<(u64, LiveOutputInfo)>,
    /// The data that a person agreed to send over the network.
    output_data: OutputData,
    /// Formats announcements; `None` only if the embedded catalogue is broken.
    localizer: Option<Localizer>,
    /// Interaction choices made in this session: the explicit-UI-action layer (12 §3).
    session_prefs: crate::profile::InteractionPrefs,
    /// Whether the user knows that speech stays on against the layers (`SNR-APP-094`).
    told_kept_speech: bool,
    /// Stream sources described to the user and not yet approved, by token.
    offers: BTreeMap<u64, sonarithm_stream::Endpoint>,
    next_offer: u64,
    next_stream: u64,
    sink: Arc<dyn EventSink>,
    store: SettingsStore,
    settings: Settings,
    /// Notices about the settings until the UI asks for them, since those of the start come
    /// before any page listens; `None` once it has, when they go out as events.
    held_notices: Option<Vec<SettingsNoticeInfo>>,
    /// The user has been told that changes to the settings last only for this session.
    told_unsaved: bool,
    datasets: BTreeMap<u64, Open>,
    next_dataset: u64,
    /// Chart images open for calibration (C02-T10).
    raster: raster::Sessions,
    spec: Option<String>,
    compiled: Option<Compiled>,
    /// The data that `compiled` is of: the sound of other data starts at its beginning
    /// (F-327).
    sounding: Option<Source>,
    /// The lint findings of the last compile, and what ends the work on their fixes
    /// (C05-T11).
    checks: checks::Checks,
    /// The compiled Score's prepared instruments (C04-T04), read once per compile and
    /// handed to the transport with every load.
    instruments: crate::transport::Instruments,
    /// The instrument warnings last said, so a recompile does not repeat them (C04-T04).
    instrument_notice: String,
    history: History<Snapshot>,
    tiles: TileCache,
    config_dir: PathBuf,
    project: projects::ProjectState,
    /// The project as `project_changed` last sent it (ADR-0017).
    project_sent: ProjectSummary,
    autosaves: crate::autosave::Autosaver,
    /// The live worker while playback follows a stream (B06-T07).
    live: Option<crate::live::LiveWorker>,
    next_live: u64,
    /// Whether the transport was given to a live stream since [`App::load_playback`]: what
    /// it plays is then a window of the stream, and not `compiled`.
    live_heard: bool,
    /// The one cursor (B04-T06).
    cursor: cursor::CursorModel,
    /// Lets one search in a table run at a time.
    finder: find::Finder,
    // Dropped in this order: the live worker and jobs stop before the transport.
    jobs: JobQueue,
    transport: Transport,
}

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App")
            .field("datasets", &self.datasets.len())
            .field("spec", &self.spec.is_some())
            .field("compiled", &self.compiled.is_some())
            .finish_non_exhaustive()
    }
}

impl App {
    /// Starts the app core: reads (and if needed migrates) the settings and starts the
    /// control and job threads. No audio device opens until the first play (09 §7).
    /// Notices about the settings wait for [`Request::SettingsNotices`].
    ///
    /// # Errors
    ///
    /// `SNR-APP-007` if a thread cannot start.
    pub fn new(config: AppConfig, sink: Arc<dyn EventSink>) -> Result<Self, IpcError> {
        let AppConfig {
            config_dir,
            audio,
            data_dir,
            speaker,
            streams: connector,
            outputs: opener,
            autosave_gap,
        } = config;
        let data_dir = data_dir.unwrap_or_else(|| config_dir.clone());
        let autosaves = crate::autosave::Autosaver::spawn(data_dir.join("autosave"), autosave_gap)?;
        let mut store = SettingsStore::new(config_dir.clone());
        let loaded = store.load();
        let settings = loaded.settings;
        let told_unsaved = loaded.notices.iter().any(|n| n.notice.unsaved());
        // The toggles' choices, saved in the settings, are the explicit-UI-action layer.
        let session_prefs = crate::profile::choices_layer(&settings.choices);
        let transport = Transport::spawn(audio, output(&settings), Arc::clone(&sink), speaker)?;
        let jobs = JobQueue::new(Arc::clone(&sink));
        // AUDAXIS builds the navigation tree that announcements describe (B03).
        let snr = Sonarithm::builder()
            .with_default_engines()
            .with_navigation()
            // The app is over its memory budget (PB-10, F-231) and describes from the tree.
            .without_data()
            .build()
            .unwrap_or_else(|_| Sonarithm::new());
        let mut app = Self {
            snr,
            connector,
            opener,
            output_offer: None,
            output_data: OutputData::Any,
            localizer: Localizer::new(LOCALE).ok(),
            session_prefs,
            told_kept_speech: false,
            offers: BTreeMap::new(),
            next_offer: 1,
            next_stream: 1,
            sink,
            store,
            settings,
            held_notices: Some(loaded.notices),
            told_unsaved,
            datasets: BTreeMap::new(),
            next_dataset: 1,
            raster: raster::Sessions::default(),
            spec: None,
            compiled: None,
            sounding: None,
            checks: checks::Checks::default(),
            instruments: crate::transport::Instruments::new(),
            instrument_notice: String::new(),
            history: History::default(),
            tiles: TileCache::new(crate::views::TILE_CACHE),
            config_dir,
            project: projects::ProjectState::new(),
            project_sent: ProjectSummary::default(),
            autosaves,
            live: None,
            next_live: 1,
            live_heard: false,
            cursor: cursor::CursorModel::default(),
            finder: find::Finder::default(),
            jobs,
            transport,
        };
        // Nothing has changed yet: the first `project_changed` is of a real change.
        app.project_sent = app.project_info();
        // Choices and a profile that together turn every output off, such as from a file
        // edited by hand, leave speech on, and that is said (`SNR-APP-094`).
        app.say_kept_speech();
        // The active profile's speech preferences (ADR-0020 §3).
        app.transport.configure(app.output_config())?;
        // A reserved binding edited into the active profile's file is said once (#513).
        app.notice_reserved_profile_keys();
        Ok(app)
    }

    /// Ends the session cleanly, once the user has saved or chosen not to: its autosaves go
    /// (RFC-0002 §15). Those of an earlier session stay until the user answers. Dropping the
    /// app without this is what a crash looks like, and the next start offers the autosaves.
    pub fn shutdown(self) {
        self.autosaves.discard();
    }

    /// Ends a session the user was not asked about: the page did not answer, or the system
    /// is signing out (ADR-0017 "Project state, saving and closing"). Work that is not saved
    /// is autosaved and kept for the next start to offer; with none, this is
    /// [`App::shutdown`].
    pub fn leave(self) {
        if self.unsaved_work() {
            self.autosaves.flush();
        } else {
            self.autosaves.discard();
        }
    }

    /// Runs one command (the command bus). Every session, transport, export, history,
    /// settings and device operation goes through here.
    ///
    /// # Errors
    ///
    /// [`IpcError`] when the command cannot run; spec and data problems come back as
    /// diagnostics in the reply instead.
    pub fn dispatch(&mut self, request: Request) -> Result<Reply, IpcError> {
        let reply = self.run(request);
        // The cursor follows the data under it after every command (B04-T06).
        if reply.is_ok() {
            self.sync_cursor();
        }
        self.sync_project();
        reply
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one arm per command, almost all of a single line"
    )]
    fn run(&mut self, request: Request) -> Result<Reply, IpcError> {
        match request {
            Request::Hello { protocol } => hello(protocol),
            request @ (Request::DatasetOpen { .. }
            | Request::DatasetClose { .. }
            | Request::DatasetList
            | Request::DatasetRelinkCheck { .. }
            | Request::DatasetRelink { .. }
            | Request::ViewGet { .. }
            | Request::TablePage { .. }
            | Request::PlayheadMap { .. }) => self.datasets_request(request),
            Request::SpecGet => Ok(self.spec_get()),
            Request::SpecSet { text } => self.edit(|app| app.spec_set(text)),
            Request::SpecApply {
                patch,
                label,
                generation,
            } => self.edit(|app| app.spec_apply(&patch, label, generation)),
            Request::SpecValidate { text } => Ok(validation(&text)),
            Request::SpecEffective => Ok(spec_effective(self.spec.as_deref())),
            Request::Compile => self.compile(),
            Request::TransportState => self.act(Action::State),
            Request::TransportPlay => self.act(Action::Play),
            Request::TransportPause => self.pause(),
            Request::TransportStop if self.live.is_some() => self.live_stop(),
            Request::TransportStop => self.act(Action::Stop),
            Request::TransportSeek { seconds } => self.act(Action::Seek(seconds)),
            Request::TransportSeekBy { delta_s } => self.act(Action::SeekBy(delta_s)),
            Request::TransportSetSpeed { speed } => self.act(Action::Speed(speed)),
            Request::TransportSetLoop { range } => self.act(Action::Loop(range)),
            Request::StopAll => self.act(Action::StopAll),
            Request::ExportRender { options } => self.export(&options),
            Request::JobStatus { id } => self.jobs.status(id).map(Reply::Job),
            Request::JobCancel { id } => self.jobs.cancel(id, &*self.sink).map(Reply::Job),
            Request::JobList => Ok(self.job_list()),
            Request::HistoryUndo => self.edit(|app| Ok(app.step(true))),
            Request::HistoryRedo => self.edit(|app| Ok(app.step(false))),
            Request::SettingsGet => Ok(Reply::Settings(self.settings.clone())),
            Request::SettingsSet { settings } => self.settings_set(settings),
            Request::SettingsNotices => Ok(self.settings_notices()),
            Request::DevicesList => self.devices(),
            Request::DeviceSelect { id } => self.device_select(id),
            Request::AnnounceRepeat => self.announce_repeat(),
            request @ (Request::StreamOffer { .. }
            | Request::StreamConnect { .. }
            | Request::StreamPause { .. }
            | Request::StreamResume { .. }
            | Request::StreamHide { .. }
            | Request::StreamSet { .. }
            | Request::StreamStop { .. }
            | Request::StreamList
            | Request::StreamFields { .. }) => self.streams_request(request),
            Request::LiveStart { stream, play } => self.live_start(stream, play),
            Request::LiveStop => self.live_stop(),
            Request::ProfileList => Ok(self.profile_list(&[])),
            Request::ProfileGet { id } => self.profile_get(&id),
            Request::ProfileActivate { id } => self.profile_activate(id),
            Request::ProfileSave { id, profile } => self.profile_save(id.as_deref(), &profile),
            Request::ProfileImport { path } => self.profile_import(&path),
            Request::ProfileExport { id, path } => self.profile_export(&id, &path),
            Request::ProfileFlipPolarity { field } => self.profile_flip_polarity(&field),
            Request::SettingsEffective => self.settings_effective(),
            Request::SpecQuick { dataset, x, y } => {
                self.edit(|app| app.spec_quick(&dataset, x, &y))
            }
            Request::SpecLive { stream, sound } => self.spec_live(&stream, sound.as_ref()),
            request @ (Request::CorrectionsGet { .. }
            | Request::CorrectionsApply { .. }
            | Request::CorrectionsExport { .. }
            | Request::CorrectionsImport { .. }
            | Request::ChartPoints { .. }
            | Request::ChartPointEdit { .. }) => self.corrections_request(request),
            Request::ProjectGet => Ok(self.project_summary()),
            Request::ProjectNew => Ok(self.project_new()),
            Request::ProjectOpen { path } => self.project_open(Path::new(&path)),
            Request::TutorialOpen { data } => self.tutorial_open(data),
            Request::ProjectOpenRecent { index } => self.project_open_recent(index),
            Request::ProjectSave => self.project_save(),
            Request::ProjectDataChoice { embed_data } => Ok(self.project_data_choice(embed_data)),
            Request::ProjectSaveAs {
                path,
                embed_data,
                overwrite,
            } => self.project_save_as(&path, embed_data, overwrite),
            Request::ProjectRecent => Ok(self.project_recent()),
            Request::ProjectRecovery => Ok(self.project_recovery()),
            Request::ProjectRecover { id } => self.project_recover(id),
            Request::ProjectDiscardRecovery => Ok(self.project_discard_recovery()),
            Request::CursorSet {
                dataset,
                row,
                origin,
            } => self.cursor_set(&dataset, row, origin),
            Request::CursorGet => Ok(self.cursor_get()),
            request @ (Request::FunctionCheck { .. }
            | Request::FunctionOpen { .. }
            | Request::FunctionInfo { .. }
            | Request::AudifyCalculate { .. }) => self.functions(request),
            request @ (Request::ChartRasterOpen { .. }
            | Request::ChartCalibrationCheck { .. }
            | Request::ChartCalibrationApply { .. }
            | Request::ChartRasterClose { .. }) => self.raster_request(request),
            Request::NavMove { verb } => self.nav_move(&verb),
            Request::NavWhere => self.nav_where(),
            Request::ModalityToggle { modality } => self.modality_toggle(modality),
            Request::ChoicesReset => self.choices_reset(),
            Request::BrailleRoute { cell } => self.braille_route(cell),
            Request::NavQuery { query, series } => self.nav_query(&query, series.as_deref()),
            Request::LintList => self.lint_list(),
            Request::LintFixes => self.lint_fixes()?.run(),
            Request::SuggestMappings => self.suggest_mappings(),
            Request::InsightList => self.insight_list(),
            request @ Request::TableFind { .. } => self.table_search(request)?.run(),
            request @ Request::Announce { .. } => self.ui_texts().announce(request),
            request @ (Request::MusicScales { .. } | Request::InstrumentPreview { .. }) => {
                self.music_request(request)
            }
            request @ (Request::LiveOutputs { .. }
            | Request::LiveOutputOffer { .. }
            | Request::LiveOutputOpen { .. }
            | Request::LiveOutputClose { .. }) => self.outputs_request(request),
        }
    }

    /// Takes the texts of the UI without a lock on the app core, so that a long compile holds
    /// none of them back (ADR-0017 "Announcements from the UI"). A host keeps it beside its
    /// lock.
    #[must_use]
    pub fn ui_texts(&self) -> crate::UiTexts {
        self.transport.ui_texts()
    }

    /// Runs an editing command and, when it succeeds, marks the session changed (and
    /// autosaves when due).
    fn edit(
        &mut self,
        run: impl FnOnce(&mut Self) -> Result<Reply, IpcError>,
    ) -> Result<Reply, IpcError> {
        let mode_before = self.current_mode();
        let reply = run(self)?;
        // Any edit that changes the spec's mode says the new one, with E-MODE (SDR-36).
        self.announce_mode_change(mode_before, self.current_mode());
        // An undo with nothing to undo, or a spec set to the text it already had, changes
        // nothing: no unsaved mark and no autosave.
        let changed = !matches!(&reply, Reply::History(state) if state.token.is_none())
            && !matches!(&reply, Reply::Spec(state) if state.undo_token.is_none());
        if changed {
            self.changed();
        }
        Ok(reply)
    }

    /// The live stream commands (B06-T05, B06-T06).
    fn streams_request(&mut self, request: Request) -> Result<Reply, IpcError> {
        match request {
            Request::StreamOffer {
                transport,
                url,
                port,
                topic,
                path,
            } => self.stream_offer(
                &transport,
                url.as_deref(),
                port.as_deref(),
                topic.as_deref(),
                path.as_deref(),
            ),
            Request::StreamConnect { token } => self.stream_connect(token),
            Request::StreamPause { id } => self.stream_act(id, StreamAction::Pause),
            Request::StreamResume { id } => self.stream_act(id, StreamAction::Resume),
            Request::StreamHide { id } => self.stream_act(id, StreamAction::Hide),
            Request::StreamSet { id, paused, hidden } => {
                self.stream_act(id, StreamAction::Set { paused, hidden })
            }
            Request::StreamStop { id } => self.stream_act(id, StreamAction::Stop),
            Request::StreamFields { id } => self.stream_fields(id),
            _ => Ok(self.streams_reply(self.transport.stream_list()?)),
        }
    }

    /// Describes a stream source for the consent prompt and keeps it under a one-time token.
    /// It reads only the text the user gave: nothing on disk or the network is touched
    /// before the user confirms (ADR-0012; B06-T06 review).
    fn stream_offer(
        &mut self,
        transport: &str,
        url: Option<&str>,
        port: Option<&str>,
        topic: Option<&str>,
        path: Option<&str>,
    ) -> Result<Reply, IpcError> {
        let endpoint = streams::endpoint(transport, url, port, topic, path)?;
        let (transport, target, topic) = streams::target(&endpoint);
        let host = path
            .filter(|_| transport == "tail")
            .and_then(streams::network_host);
        let token = self.next_offer;
        self.next_offer += 1;
        self.offers.insert(token, endpoint);
        Ok(Reply::StreamOffer(StreamOfferInfo {
            token,
            transport: transport.to_owned(),
            target,
            topic,
            host,
        }))
    }

    /// Opens the offered stream: the user approved it (ADR-0012, A11Y-16). The token is
    /// used up, so one approval opens one connection. Only now is a file to follow
    /// resolved, since that may contact a network host.
    fn stream_connect(&mut self, token: u64) -> Result<Reply, IpcError> {
        let endpoint = self.offers.remove(&token).ok_or_else(|| {
            IpcError::new(
                &codes::STREAM_CONNECT,
                format!("No stream offer has the token {token}, or it was used already."),
            )
        })?;
        let endpoint = self.connector.resolve(endpoint)?;
        let options =
            sonarithm_stream::Options::new(sonarithm_stream::Capacity::Rows(streams::STREAM_ROWS));
        let consent = sonarithm_stream::Consent::user_approved(endpoint.clone());
        let connection = self.connector.connect(consent, options).map_err(|err| {
            IpcError::new(
                &codes::STREAM_CONNECT,
                format!("The stream could not start: {err}."),
            )
        })?;
        let id = format!("s{}", self.next_stream);
        self.next_stream += 1;
        self.transport.stream_open(id, endpoint, connection);
        Ok(self.streams_reply(self.transport.stream_list()?))
    }

    /// The commands of live output to other programs (C04-T09; ADR-0017 "Live output").
    fn outputs_request(&mut self, request: Request) -> Result<Reply, IpcError> {
        let (outputs, ports) = match request {
            Request::LiveOutputOffer { target } => {
                let output = crate::outputs::describe(target)?;
                let token = self.next_offer;
                self.next_offer += 1;
                // One question at a time: an older one cannot be answered any more.
                let offer = LiveOutputOfferInfo {
                    token,
                    target: output.target.clone(),
                    network: output.network,
                };
                self.output_offer = Some((token, output));
                return Ok(Reply::LiveOutputOffer(offer));
            }
            // The person's choice, and the only way to an open output (ADR-0012). The token
            // is used up, whether it opens or not.
            Request::LiveOutputOpen { token } => {
                let output = self
                    .output_offer
                    .take_if(|(offered, _)| *offered == token)
                    .map(|(_, output)| output)
                    .ok_or_else(|| {
                        IpcError::new(
                            &codes::LIVE_OUTPUT,
                            "This choice was used already, or there is a newer one.",
                        )
                    })?;
                let network = output.network;
                let opened = self.transport.output_open(self.opener.clone(), output)?;
                if network {
                    self.output_data = match (&self.compiled, &self.sounding) {
                        (Some(_), Some(data)) => OutputData::Agreed(data.clone()),
                        // Nothing plays yet, and the question said so.
                        _ => OutputData::Next,
                    };
                }
                (opened, None)
            }
            Request::LiveOutputClose { kind } => (self.transport.output_close(kind)?, None),
            Request::LiveOutputs { ports } => (
                self.transport.output_list()?,
                ports.then(|| self.opener.ports()),
            ),
            other => {
                return Err(IpcError::new(
                    &codes::BAD_REQUEST,
                    format!("{} is not a command of live output.", other.name()),
                ));
            }
        };
        let (ports, ports_error) = match ports {
            None => (None, None),
            Some(Ok(ports)) => (Some(ports), None),
            Some(Err(error)) => (None, Some(error)),
        };
        Ok(Reply::LiveOutputs {
            outputs,
            ports,
            ports_error,
        })
    }

    /// A Score of `data` is about to be loaded: what is sent over the network ends first if a
    /// person agreed to send other data (ADR-0012, C04-T09b).
    fn end_output_of_other_data(&mut self, data: Option<&Source>) {
        let agreed = match (&self.output_data, data) {
            (OutputData::Any, _) => return,
            (OutputData::Next, Some(data)) => {
                self.output_data = OutputData::Agreed(data.clone());
                return;
            }
            (OutputData::Agreed(before), Some(now)) => same_data(before, now),
            (_, None) => false,
        };
        if !agreed {
            self.output_data = OutputData::Any;
            self.transport.outputs_end(false);
        }
    }

    /// Plays stream `stream` live through the session's spec (B06-T07): a worker compiles
    /// the newest window about once a second and the transport swaps it in.
    /// What was loaded is unloaded, and with `play` the sound starts with the first window.
    fn live_start(&mut self, stream: String, play: bool) -> Result<Reply, IpcError> {
        let text = self.spec.as_deref().ok_or_else(|| {
            IpcError::new(&codes::NO_SPEC, "The session has no spec to play live.")
        })?;
        let (effective, _) = self.effective_spec(text)?;
        let mut live = crate::live::plan(&effective)?;
        let warning = live.warning.take();
        let reader = self.transport.stream_reader(stream.clone())?;
        self.live = None;
        let session = self.next_live;
        self.next_live += 1;
        let feed = self.transport.feed(session);
        self.transport.live(Some(LiveStart {
            session,
            stream: stream.clone(),
            play,
        }))?;
        self.live_heard = true;
        // A filter belongs to the Score it was set on. Kept, it would take a track of the
        // same name out of every window, and could not be lifted while listening.
        self.cursor.excluded.clear();
        self.cursor.nav = None;
        let worker = crate::live::LiveWorker::spawn(
            self.snr.clone(),
            live,
            crate::live::Said {
                stream,
                settings: self.composer_settings(),
                localizer: Localizer::new(LOCALE).ok(),
            },
            self.open_datasets(),
            reader,
            feed,
        );
        match worker {
            Ok(worker) => self.live = Some(worker),
            Err(err) => {
                let _ = self.transport.live(None);
                // The Score from before is unloaded, so nothing may read it either.
                self.forget_score();
                return Err(err);
            }
        }
        // Once, however many windows the worker compiles.
        if let Some(warning) = warning {
            self.sink.emit(Event::LiveNotice {
                error: IpcError {
                    hint: Some(sonarithm_spec::codes::DEFAULT_LIVE_WINDOW.help.to_owned()),
                    ..IpcError::from_diagnostic(&warning)
                },
            });
        }
        self.act(Action::State)
    }

    /// Ends listening: drops the worker and unloads the last window. The stream's connection
    /// stays open. The Score compiled before listening goes too: the session's spec is the
    /// stream's, so nothing may play or read that one as if it were the spec's.
    fn live_stop(&mut self) -> Result<Reply, IpcError> {
        if self.live.take().is_some() {
            self.forget_score();
        }
        Ok(Reply::Transport(self.transport.live(None)?))
    }

    /// Forgets the compiled Score, and what was explored in it.
    fn forget_score(&mut self) {
        self.compiled = None;
        self.sounding = None;
        self.instruments = crate::transport::Instruments::new();
        self.renumber_nav(&BTreeSet::new(), None);
    }

    /// Refuses, with a reason, what would use the Score from before while a live stream is
    /// heard.
    fn not_while_live(&self, what: &str) -> Result<(), IpcError> {
        if self.live.is_none() {
            return Ok(());
        }
        Err(IpcError::new(
            &codes::NOT_WHILE_LIVE,
            format!("{what} Stop listening live first."),
        ))
    }

    fn stream_act(&mut self, id: String, action: StreamAction) -> Result<Reply, IpcError> {
        // Stopping the stream that is heard ends listening (it is said).
        if action == StreamAction::Stop
            && self.act(Action::State).is_ok_and(
                |reply| matches!(&reply, Reply::Transport(state) if state.live_stream.as_ref() == Some(&id)),
            )
        {
            self.live_stop()?;
        }
        Ok(self.streams_reply(self.transport.stream_act(id, action)?))
    }

    /// The transport's output configuration: the settings' device and volume, and the
    /// effective speech preferences (ADR-0020 §3).
    fn output_config(&self) -> OutputConfig {
        let interaction = self.interaction();
        let mut config = output(&self.settings);
        config.speech.route = interaction.route;
        config.speech.duck_instead_of_pause = interaction.duck_instead_of_pause;
        config.speech.rate = WordsPerMinute(interaction.rate_wpm);
        // The effective modalities: sonification, speech, braille, visual (B03-T09).
        config.sonification_muted = !interaction.modalities[0];
        config.speech_muted = !interaction.modalities[1];
        config
    }

    /// Pauses, then announces the current value (A11Y-09, keyboard §9.2 item 3).
    fn pause(&mut self) -> Result<Reply, IpcError> {
        let reply = self.act(Action::Pause)?;
        // The compiled Score is not what is heard live, so no value of it is said.
        if self.live.is_some() {
            if let Some(text) = self.localizer.as_ref().and_then(|localizer| {
                localizer
                    .format("announce-paused", &sonarithm_i18n::Args::new())
                    .ok()
            }) {
                let mut paused = Announcement::status(text.clone(), text);
                paused.class = sonarithm_audaxis::announce::Class::Response;
                self.transport.announce(paused);
            }
            return Ok(reply);
        }
        if let Reply::Transport(state) = &reply
            && state.status == PlaybackStatus::Paused
            && let Some(announcement) = self.current_value(state.position_s)
        {
            self.transport.announce(announcement);
        }
        Ok(reply)
    }

    /// Queues the last announcement again (`nav.repeat`, keyboard §5.4); `queued` is `false`
    /// when there is none.
    fn announce_repeat(&self) -> Result<Reply, IpcError> {
        Ok(Reply::Announce {
            queued: self.transport.repeat()?,
        })
    }

    /// "Paused, …" with the value of the point at the playhead, in the listener's verbosity.
    fn current_value(&self, position_s: f64) -> Option<Announcement> {
        let tree = self.compiled.as_ref()?.nav()?;
        let localizer = self.localizer.as_ref()?;
        let node = point_at(tree, position_s)?;
        let mut composer = Composer::new(localizer, self.composer_settings());
        composer
            .paused(tree, node)
            .or_else(|_| composer.not_worded(Some(node)))
            .ok()
    }

    /// Runs a command whose reply is a binary view (ADR-0017 §6): `view_get`, `table_page`
    /// and `playhead_map`.
    ///
    /// # Errors
    ///
    /// `SNR-APP-009` for a command that replies in JSON, `SNR-APP-002` for an unknown
    /// dataset, and the data layer's errors (`SNR-DATA-060` for a view that cannot be drawn).
    pub fn dispatch_binary(&mut self, request: Request) -> Result<Vec<u8>, IpcError> {
        match request {
            Request::ViewGet {
                dataset,
                x,
                y,
                range,
                px_width,
                method,
            } => {
                let table = self.table(&dataset)?;
                crate::views::tile(&table, &mut self.tiles, &x, &y, range, px_width, method)
            }
            Request::TablePage {
                dataset,
                offset,
                limit,
                sort,
            } => crate::views::page(&self.table(&dataset)?, offset, limit, sort.as_ref()),
            Request::PlayheadMap {
                dataset,
                x,
                y,
                range,
                px_width,
            } => self.playhead_map(&dataset, &x, &y, range, px_width),
            other => Err(IpcError::new(
                &codes::BAD_REQUEST,
                format!("{} replies in JSON; send it with dispatch.", other.name()),
            )),
        }
    }

    /// The primary table of an open dataset.
    fn table(&self, id: &str) -> Result<Table, IpcError> {
        self.datasets
            .values()
            .find(|open| open.summary.id == id)
            .and_then(|open| open.bundle.primary().cloned())
            .ok_or_else(|| unknown_dataset(id))
    }

    /// [`App::dispatch`] for a request as JSON text, returning the reply as JSON: what a
    /// host that only moves text (a test harness, an Electron bridge) needs.
    ///
    /// # Errors
    ///
    /// `SNR-APP-009` when the text is not a request; otherwise as [`App::dispatch`].
    pub fn dispatch_json(&mut self, request: &str) -> Result<serde_json::Value, IpcError> {
        let request: Request = serde_json::from_str(request).map_err(|err| {
            IpcError::new(
                &codes::BAD_REQUEST,
                format!("The request is not a valid IPC message: {err}."),
            )
        })?;
        let reply = self.dispatch(request)?;
        serde_json::to_value(reply).map_err(|err| {
            IpcError::new(
                &codes::BAD_REQUEST,
                format!("The reply could not be encoded: {err}."),
            )
        })
    }

    /// Waits until every job is done, at most `limit` (tests and orderly shutdown).
    #[must_use]
    pub fn wait_for_jobs(&self, limit: Duration) -> bool {
        self.jobs.wait_idle(limit)
    }

    /// Makes the null device disappear, as an unplugged headset does (tests).
    #[doc(hidden)]
    pub fn unplug_audio(&self) {
        self.transport.unplug();
    }

    fn act(&self, action: Action) -> Result<Reply, IpcError> {
        self.transport.act(action).map(Reply::Transport)
    }

    /// The dataset commands: open, close, list and relink (RFC-0008 §6). The binary views
    /// are refused here: they go through [`App::dispatch_binary`].
    fn datasets_request(&mut self, request: Request) -> Result<Reply, IpcError> {
        match request {
            Request::DatasetOpen { path } => self.edit(|app| app.dataset_open(Path::new(&path))),
            // The tutorial's data goes with its project: an empty one is left.
            Request::DatasetClose { id }
                if self.project.tutorial
                    && self.datasets.values().any(|open| open.summary.id == id) =>
            {
                self.leave_tutorial();
                Ok(self.datasets())
            }
            Request::DatasetClose { id } => {
                // A dataset closed straight after the read that opened it, with nothing in
                // between, leaves the project as unsaved as it was before (#517 review).
                let restore = self
                    .raster
                    .last_read
                    .take()
                    .and_then(|(read, unsaved, at)| {
                        (read == id && at == self.project.changes).then_some(unsaved)
                    });
                let reply = self.edit(|app| app.dataset_close(&id))?;
                if let Some(unsaved) = restore {
                    self.project.unsaved = unsaved;
                }
                self.autosave_without_closed();
                Ok(reply)
            }
            Request::DatasetList => Ok(self.datasets()),
            Request::DatasetRelinkCheck { id } => self.dataset_relink_check(&id),
            Request::DatasetRelink { id } => self.dataset_relink(&id),
            _ => Err(IpcError::new(
                &codes::BAD_REQUEST,
                "This command returns a binary view; send it with dispatch_binary.",
            )),
        }
    }

    /// The session's spec, with no undo token (`spec_get`).
    fn spec_get(&self) -> Reply {
        Reply::Spec(SpecState {
            text: self.spec.clone(),
            undo_token: None,
        })
    }

    /// Every job (`job_list`).
    fn job_list(&self) -> Reply {
        Reply::Jobs {
            jobs: self.jobs.list(),
        }
    }

    fn dataset_open(&mut self, path: &Path) -> Result<Reply, IpcError> {
        let path = data_file(path)?;
        let number = self.next_dataset;
        // Each dataset's table gets its own ID, so cached view tiles never mix datasets.
        let ids = u32::try_from(number).unwrap_or(u32::MAX);
        let name = file_name(&path);
        // Taken before the file is read, so a file that changes while it is read fails the
        // fingerprint check when the project is opened again.
        let file = crate::project::LinkedFile::of(&path).ok();
        let chart = open_chart(&path, &name, BundleId(number), TableId(ids))?;
        let mut chart_state = None;
        let mut template = None;
        let mut unsettled = Vec::new();
        let (bundle, diagnostics) = if let Some((bundle, diagnostics, state, spec)) = chart {
            chart_state = Some(state);
            template = spec;
            (bundle, diagnostics)
        } else {
            let options = ReadOptions::new().with_ids(BundleId(number), TableId(ids));
            let loaded = read_file(&path, None, &options)
                .map_err(|err| IpcError::from_diagnostic(&err.to_diagnostic()))?;
            unsettled = loaded.unsettled_numbers;
            (loaded.bundle, loaded.diagnostics)
        };
        self.leave_tutorial();
        self.next_dataset += 1;
        let id = format!("d{number}");
        let summary = summarize(&id, &name, &bundle, &diagnostics);
        self.datasets.insert(
            number,
            Open {
                summary: summary.clone(),
                bundle,
                origin: Some(path.clone()),
                stored: None,
                chart: chart_state,
                function: None,
                function_info: None,
                file,
            },
        );
        // A chart's summary is said and kept in the history; data says nothing here, unless
        // some of its numbers were kept as text.
        self.announce_extraction(&summary);
        self.announce_unsettled(&name, &unsettled);
        // The template goes with this reply only; the session's summary keeps none.
        Ok(Reply::Dataset(DatasetSummary {
            chart_spec: template,
            ..summary
        }))
    }

    /// Says which columns of the file `name` were kept as text because their numbers could
    /// be read two ways (`SNR-DATA-038`, F-254), and what to do in the file. It is spoken
    /// once and kept in the announcement history; the UI shows no reader diagnostics.
    fn announce_unsettled(&self, name: &str, fields: &[String]) {
        let Some(args) = crate::streams::columns_named(fields) else {
            return;
        };
        let args = args.text("name", name);
        if let Some(text) = self
            .localizer
            .as_ref()
            .and_then(|localizer| localizer.format("announce-unsettled-numbers", &args).ok())
        {
            self.transport
                .announce(Announcement::status(text.clone(), text));
        }
    }

    /// Says a chart's extraction summary (`SNR-ENG-385`, 10 §5 rule 1) as a status
    /// announcement, so it is spoken once and kept in the announcement history (A11Y-24;
    /// C01-T13). The UI does not say it again.
    pub(crate) fn announce_extraction(&self, summary: &DatasetSummary) {
        if let Some(found) = summary
            .diagnostics
            .iter()
            .find(|d| is_extraction_summary(d))
        {
            let text = found.message.clone();
            self.transport
                .announce(Announcement::status(text.clone(), text));
        }
    }

    /// Closes the dataset `id`. Nothing of it stays in the project: a chart's corrections,
    /// which a reopened project keeps as a member, go too, and so do their edits in the
    /// history, which could restore nothing (F-303). Closing is not undoable (OD-32).
    fn dataset_close(&mut self, id: &str) -> Result<Reply, IpcError> {
        let number = self
            .datasets
            .iter()
            .find(|(_, open)| open.summary.id == id)
            .map(|(number, _)| *number)
            .ok_or_else(|| unknown_dataset(id))?;
        if let Some(open) = self.datasets.remove(&number)
            && let Some(table) = open.bundle.primary()
        {
            // No generation is current any more: the dataset's tiles go.
            self.tiles
                .retain_generation(table.id(), sonarithm_core::Generation(u64::MAX));
        }
        // Its notes are not sent on over the network once somebody has closed it.
        if matches!(&self.output_data, OutputData::Agreed(Source::Dataset { id: sent }) if sent == id)
        {
            self.output_data = OutputData::Any;
            self.transport.outputs_end(false);
        }
        self.project.reserved.remove(&corrections::member(id));
        self.history.forget(
            |state| matches!(state, Snapshot::Corrections { dataset, .. } if *dataset == number),
        );
        Ok(self.datasets())
    }

    fn datasets(&self) -> Reply {
        Reply::Datasets {
            datasets: self
                .datasets
                .values()
                .map(|open| open.summary.clone())
                .collect(),
        }
    }

    fn spec_set(&mut self, text: String) -> Result<Reply, IpcError> {
        if let Err(err) = Spec::from_json_str(text.as_str()) {
            return Err(first_error(&err));
        }
        // The same text again changes nothing: no history entry, so Undo never steps over
        // an edit that did nothing (B05-T03), and the session stays saved.
        if self.spec.as_deref() == Some(text.as_str()) {
            return Ok(Reply::Spec(SpecState {
                text: Some(text),
                undo_token: None,
            }));
        }
        let before = self.replace_spec(Some(text.clone()));
        let token = self.history.record(
            "Set spec",
            Snapshot::Spec(before),
            Snapshot::Spec(Some(text.clone())),
        );
        Ok(Reply::Spec(SpecState {
            text: Some(text),
            undo_token: Some(token),
        }))
    }

    /// Sets the session's spec, the one place that does: fixes worked out for the spec before
    /// are not for this one. Returns the spec before.
    fn replace_spec(&mut self, text: Option<String>) -> Option<String> {
        self.checks.move_on();
        std::mem::replace(&mut self.spec, text)
    }

    fn spec_apply(
        &mut self,
        patch: &[crate::patch::PatchOp],
        label: Option<String>,
        generation: Option<u64>,
    ) -> Result<Reply, IpcError> {
        if generation.is_some_and(|generation| !self.checks.is_current(generation)) {
            return Err(IpcError::new(
                &codes::SPEC_PATCH,
                "The spec or its Score has changed since this edit was worked out.",
            ));
        }
        let text = self
            .spec
            .clone()
            .ok_or_else(|| IpcError::new(&codes::NO_SPEC, "The session has no spec to patch."))?;
        let document: serde_json::Value = serde_json::from_str(&text).map_err(|err| {
            IpcError::new(
                &codes::SPEC_PATCH,
                format!("The spec is not JSON, so it cannot be patched: {err}."),
            )
        })?;
        let patched = crate::patch::apply(&document, patch).map_err(|why| {
            IpcError::new(
                &codes::SPEC_PATCH,
                format!("The patch does not apply: {why}."),
            )
        })?;
        let new_text = serde_json::to_string_pretty(&patched).map_err(|err| {
            IpcError::new(
                &codes::SPEC_PATCH,
                format!("The patched spec cannot be written: {err}."),
            )
        })?;
        let label = label.unwrap_or_else(|| "Edit spec".to_owned());
        let token = self.history.record(
            label,
            Snapshot::Spec(Some(text)),
            Snapshot::Spec(Some(new_text.clone())),
        );
        self.replace_spec(Some(new_text.clone()));
        let (diagnostics, counts) = diagnose(&new_text);
        Ok(Reply::SpecPatch(SpecPatchResult {
            undo_token: token,
            text: new_text,
            diagnostics,
            counts,
        }))
    }

    /// The open datasets, by ID, as a compile reads them.
    fn open_datasets(&self) -> Datasets {
        let mut datasets = Datasets::new();
        for open in self.datasets.values() {
            datasets.insert(open.summary.id.clone(), open.bundle.clone());
        }
        datasets
    }

    fn compile(&mut self) -> Result<Reply, IpcError> {
        self.checks.move_on();
        let text = self
            .spec
            .as_deref()
            .ok_or_else(|| IpcError::new(&codes::NO_SPEC, "The session has no spec to compile."))?;
        // The profile and project layers fill what the spec leaves unset (ADR-0020 §3).
        let (effective, _) = self.effective_spec(text)?;
        let spec = Spec::from_json_str(effective.as_str()).map_err(|err| first_error(&err))?;
        let datasets = self.open_datasets();
        if crate::live::is_stream(&effective) {
            return self.check_stream_spec(&effective, &spec, &datasets);
        }
        // Another Score replaces a live stream's: listening ends, whether the compile works
        // or not. The transport leaves live mode as it loads the new Score.
        let listening = self.live.take().is_some();
        let source = sonarithm_spec::parse(&effective)
            .ok()
            .map(|spec| spec.data.source);
        let compiled = self.snr.compile_with(&spec, &datasets);
        self.checks.compiled(Some(checks::findings(&compiled)));
        if listening && compiled.is_err() {
            self.forget_score();
            self.transport.live(None)?;
        }
        match compiled {
            Ok(compiled) => {
                let mut report = report(true, compiled.diagnostics().iter(), Some(&compiled));
                let place = match (&self.sounding, &source) {
                    (Some(before), Some(now)) if same_data(before, now) => Place::Keep,
                    _ => Place::Start,
                };
                self.end_output_of_other_data(source.as_ref());
                self.sounding = source;
                // The filters' excluded series carry over by label (B03-T09), so the
                // transport plays the new Score without them. Not to other data, whose track
                // of the same name is another series (F-328).
                let excluded = match place {
                    Place::Keep => self.excluded_tracks(),
                    Place::Start => BTreeSet::new(),
                };
                let series = self.nav_series_track();
                let (instruments, notices) = self.prepare_instruments(&compiled);
                self.instruments = instruments;
                self.say_instrument_notices(&notices);
                report.diagnostics.extend(notices);
                report.counts = count(&report.diagnostics);
                self.compiled = Some(compiled);
                // The rows the Score's points are on, for charts corrected after this (F-246).
                for chart in self.datasets.values_mut().filter_map(|o| o.chart.as_mut()) {
                    chart.scored = Some(Arc::clone(&chart.points));
                }
                self.renumber_nav(&excluded, series.as_ref());
                self.load_playback(place);
                Ok(Reply::Compile(report))
            }
            Err(err) => {
                let diagnostics = err.diagnostics();
                if diagnostics.is_empty() {
                    return Err(IpcError::new(
                        &codes::COMPILE_FAILED,
                        format!("The compile failed: {err}."),
                    ));
                }
                Ok(Reply::Compile(report(false, diagnostics.iter(), None)))
            }
        }
    }

    /// `compile` of a spec that plays a stream: checks it against the rows received so far,
    /// and does not touch what is heard. Listening goes on with the spec it started with.
    /// Before any row there is nothing to check it against, so the report has no Score.
    fn check_stream_spec(
        &mut self,
        effective: &str,
        spec: &Spec,
        datasets: &Datasets,
    ) -> Result<Reply, IpcError> {
        let plan = crate::live::plan(effective)?;
        let window = self.played_rows()?.map(|rows| plan.window(&rows));
        let compiled = window.map(|rows| self.snr.compile_stream(spec, datasets, &rows));
        self.checks
            .compiled(compiled.as_ref().map(checks::findings));
        let mut report = match compiled {
            None => {
                let diagnostics = spec.validate();
                let ok = !diagnostics.iter().any(sonarithm::Diagnostic::is_error);
                report(ok, diagnostics.iter(), None)
            }
            Some(Ok(compiled)) => report(true, compiled.diagnostics().iter(), Some(&compiled)),
            Some(Err(err)) => {
                let diagnostics = err.diagnostics();
                if diagnostics.is_empty() {
                    return Err(IpcError::new(
                        &codes::COMPILE_FAILED,
                        format!("The compile failed: {err}."),
                    ));
                }
                report(false, diagnostics.iter(), None)
            }
        };
        if let Some(warning) = &plan.warning {
            report.diagnostics.push(DiagnosticInfo::from(warning));
            report.counts = count(&report.diagnostics);
        }
        if self.live.is_none() {
            // Play must not play an older Score as if it were this spec's.
            self.forget_score();
            self.load_playback(Place::Start);
        }
        Ok(Reply::Compile(report))
    }

    /// The folder relative instrument paths are read from: the saved project's (C04-T04).
    /// `None` in an unsaved session, where such paths are not read at all: the app never
    /// reads from its working directory (approved by the coordinator 2026-12-10).
    fn instrument_dir(&self) -> Option<PathBuf> {
        self.project
            .path
            .as_deref()?
            .parent()
            .map(Path::to_path_buf)
    }

    /// The instruments `compiled` names, prepared for live playback (C04-T04), on this
    /// thread as the compile itself runs, never on the audio thread; and a warning for each
    /// one not prepared, naming its tracks (never a folder), and for each name that does not
    /// exist. Their tracks play the mallet. Also a warning for each track whose glides can fall
    /// silent, because its `SoundFont` fades out by itself (C04-T11).
    fn prepare_instruments(
        &self,
        compiled: &Compiled,
    ) -> (crate::transport::Instruments, Vec<DiagnosticInfo>) {
        let tracks = |instrument: &str| -> String {
            compiled
                .summary()
                .tracks
                .iter()
                .filter(|track| track.instrument == instrument)
                .map(|track| compiled.track_name(&track.id))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let warning =
            |code: &sonarithm_core::codes::CodeInfo, instrument: Option<&str>, message: String| {
                DiagnosticInfo {
                    severity: "warning".to_owned(),
                    code: code.code.to_owned(),
                    rules: Vec::new(),
                    message,
                    pointer: instrument.map(|name| {
                        format!(
                            "/instruments/{}",
                            name.replace('~', "~0").replace('/', "~1")
                        )
                    }),
                }
            };
        let dir = self.instrument_dir();
        let (table, mut notices) = match sonarithm::prepare_instruments_in(compiled, dir.as_deref())
        {
            Ok(prepared) => {
                // Glides on a SoundFont that fades out by itself (`SNR-ENG-525`).
                let fading = prepared.diagnostics.iter().map(DiagnosticInfo::from);
                let notices = prepared
                    .unresolved
                    .iter()
                    .map(|name| {
                        warning(
                            &codes::INSTRUMENT_UNSAVED,
                            Some(name),
                            format!(
                                "Save the project to play its SoundFonts: track {} plays the \
                                 mallet until then.",
                                tracks(name)
                            ),
                        )
                    })
                    .chain(fading)
                    .collect();
                (prepared.table, notices)
            }
            // The facade's message names the instrument and the file alone (ADR-0012).
            Err(err) => (
                crate::transport::Instruments::new(),
                vec![warning(
                    &codes::INSTRUMENT_UNPREPARED,
                    None,
                    format!(
                        "An instrument could not be prepared, so its tracks play the mallet: {err}."
                    ),
                )],
            ),
        };
        // A name that does not exist (`SNR-RENDER-001`). One the spec defines but that was not
        // read is already in the notices above.
        let defined = |name: &str| compiled.instruments().iter().any(|info| info.name == name);
        let unknown =
            sonarithm_render::unknown_instruments(compiled.score(), &table.clone().into());
        for instrument in unknown
            .iter()
            .filter(|instrument| instrument.track_only || !defined(&instrument.name))
        {
            notices.push(warning(
                &sonarithm_render::codes::UNKNOWN_INSTRUMENT,
                None,
                format!("{instrument} The mallet plays instead, and an export is refused."),
            ));
        }
        (table, notices)
    }

    /// Says the instrument warnings once: again only when they change, not on every
    /// compile (C04-T04).
    fn say_instrument_notices(&mut self, notices: &[DiagnosticInfo]) {
        let text = notices
            .iter()
            .map(|notice| notice.message.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if text == self.instrument_notice {
            return;
        }
        self.instrument_notice.clone_from(&text);
        if !text.is_empty() {
            self.transport
                .announce(sonarithm_audaxis::announce::Announcement::status(
                    text.clone(),
                    text,
                ));
        }
    }

    fn export(&mut self, request: &ExportRequest) -> Result<Reply, IpcError> {
        self.not_while_live("The sound of a live stream cannot be exported.")?;
        let compiled = self.compiled.clone().ok_or_else(|| {
            IpcError::new(
                &codes::NOT_COMPILED,
                "There is no compiled Score to export.",
            )
        })?;
        let path = export_path(&request.path)?;
        // The UI added the extension, so the save dialog asked about another name: never
        // replace a file the user was not asked about. Its name only (ADR-0017 §7).
        if !request.overwrite && path.exists() {
            return Err(IpcError::new(
                &codes::EXPORT_EXISTS,
                format!("{} already exists.", file_name(&path)),
            ));
        }
        let mut options = RenderOptions::new();
        if let Some(rate) = request.sample_rate {
            options = options.with_sample_rate(rate);
        }
        if !request.cues {
            options = options.without_cues();
        }
        if request.preserve_level {
            options = options.with_normalization(Normalization::Preserve);
        }
        // The same folder playback reads instruments from, so the export plays the same
        // files (C04-T04). Unsaved, there is no folder, so the export is refused rather
        // than written with the mallet (ADR-0014 amendment 2026-12-26).
        if let Some(dir) = self.instrument_dir() {
            options = options.with_instrument_dir(dir);
        }
        let snr = self.snr.clone();
        let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let work: Work = Box::new(move |context| {
            if context.cancelled() {
                return Err(Failure::Cancelled);
            }
            let rendered = snr
                .render_to_file(&compiled, &path, &options)
                .map_err(|err| {
                    let message = if matches!(err, sonarithm::Error::Instruments(_)) {
                        "Save the project, then export: its SoundFonts are read from the \
                         project's folder. Nothing was written."
                            .to_owned()
                    } else if matches!(err, sonarithm::Error::UnknownInstruments(_)) {
                        let reasons: Vec<String> = err
                            .diagnostics()
                            .iter()
                            .map(|diagnostic| diagnostic.message.clone())
                            .collect();
                        format!("{} Nothing was written.", reasons.join(" "))
                    } else {
                        scrub(&format!("The export failed: {err}."), &folder)
                    };
                    Failure::Failed(IpcError::new(&codes::EXPORT_FAILED, message))
                })?;
            context.progress(1.0);
            if context.cancelled() {
                // The user no longer wants these files.
                let _ = std::fs::remove_file(&rendered.audio);
                let _ = std::fs::remove_file(&rendered.manifest_path);
                if let Some(cues) = &rendered.cues {
                    let _ = std::fs::remove_file(cues);
                }
                return Err(Failure::Cancelled);
            }
            let output = &rendered.manifest.output;
            Ok(Output::Export(ExportResult {
                audio: file_name(&rendered.audio),
                manifest: file_name(&rendered.manifest_path),
                cues: rendered.cues.as_deref().map(file_name),
                duration_s: rendered.manifest.render.duration_s,
                sample_rate: rendered.manifest.render.sample_rate,
                integrated_lufs: output.integrated_lufs,
                true_peak_dbtp: output.true_peak_dbtp,
                // The render's own; the compile's are in its report.
                diagnostics: rendered
                    .diagnostics
                    .iter()
                    .filter(|found| found.severity == sonarithm_core::Severity::Warning)
                    .map(DiagnosticInfo::from)
                    .collect(),
            }))
        });
        let reply = self.jobs.submit(JobKind::Export, work).map(Reply::Job)?;
        // The filters are playback state: say the export holds every series (B03-T09).
        self.announce_export_scope();
        Ok(reply)
    }

    fn step(&mut self, back: bool) -> Reply {
        let edit = if back {
            self.history.undo()
        } else {
            self.history.redo()
        };
        let mut corrections = None;
        let (token, label) = match edit {
            Some(edit) => {
                match if back { edit.before } else { edit.after } {
                    Snapshot::Spec(spec) => {
                        self.replace_spec(spec);
                    }
                    Snapshot::Corrections { dataset, text } => {
                        corrections = self.restore_corrections(dataset, &text);
                    }
                }
                (Some(edit.token), Some(edit.label))
            }
            None => (None, None),
        };
        Reply::History(HistoryState {
            token,
            label,
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            spec: SpecState {
                text: self.spec.clone(),
                undo_token: None,
            },
            corrections,
        })
    }

    /// The notices held so far. From here on each one is an event.
    fn settings_notices(&mut self) -> Reply {
        Reply::SettingsNotices {
            notices: self.held_notices.take().unwrap_or_default(),
        }
    }

    /// Tells the UI about the settings: at once when it has asked for the notices before,
    /// otherwise when it asks. Commands run one at a time, so none is lost or sent twice.
    fn notice(&mut self, info: SettingsNoticeInfo) {
        if let Some(held) = &mut self.held_notices {
            held.push(info);
        } else {
            let SettingsNoticeInfo { error, notice } = info;
            self.sink.emit(Event::SettingsNotice { error, notice });
        }
    }

    /// Puts `settings` into effect and saves them; every change of the settings goes
    /// through here. Settings that cannot be saved still apply until the app closes:
    /// someone who turns speech off must not hear it go on because of a file (F-286). That
    /// is said once, not at every change, and again only after a save has worked.
    ///
    /// # Errors
    ///
    /// `SNR-APP-013` or `SNR-APP-091` for a value that cannot be used; nothing changes.
    fn change_settings(&mut self, settings: Settings) -> Result<(), IpcError> {
        settings.validate()?;
        match self.store.save(&settings) {
            Ok(()) => self.told_unsaved = false,
            Err(error) => {
                if !self.told_unsaved {
                    self.told_unsaved = true;
                    self.notice(SettingsNoticeInfo {
                        error,
                        notice: SettingsNotice::NotSaved,
                    });
                }
            }
        }
        self.settings = settings;
        Ok(())
    }

    fn settings_set(&mut self, mut settings: Settings) -> Result<Reply, IpcError> {
        // A person who sets the volume knows that it can be set (HS-03).
        if settings.audio.volume_db.to_bits() != self.settings.audio.volume_db.to_bits() {
            settings.audio.first_level = false;
        }
        let active = settings
            .active_profile
            .as_deref()
            .and_then(|id| self.find_profile(id));
        self.refuse_silence(
            modalities::Silencer::Settings,
            &settings,
            active.as_ref(),
            self.project_profile().as_ref(),
        )?;
        self.change_settings(settings)?;
        self.session_prefs = crate::profile::choices_layer(&self.settings.choices);
        self.say_kept_speech();
        self.transport.configure(self.output_config())?;
        // The braille line follows its mode, cell count and modality at once (B03-T10).
        self.send_cursor(None, false);
        Ok(Reply::Settings(self.settings.clone()))
    }

    fn devices(&self) -> Result<Reply, IpcError> {
        let chosen = self.settings.audio.device.as_deref();
        let devices = self
            .transport
            .devices()?
            .into_iter()
            .map(|device| DeviceSummary {
                selected: chosen.map_or(device.is_default, |id| id == device.id),
                id: device.id,
                name: device.name,
                is_default: device.is_default,
            })
            .collect();
        Ok(Reply::Devices { devices })
    }

    fn device_select(&mut self, id: Option<String>) -> Result<Reply, IpcError> {
        if let Some(wanted) = &id
            && !self
                .transport
                .devices()?
                .iter()
                .any(|device| &device.id == wanted)
        {
            return Err(IpcError::new(
                &codes::AUDIO_UNAVAILABLE,
                format!("No output device has the ID {wanted}."),
            ));
        }
        let mut settings = self.settings.clone();
        settings.audio.device = id;
        self.change_settings(settings)?;
        self.transport
            .configure(self.output_config())
            .map(Reply::Transport)
    }
}

/// The validation diagnostics of spec text.
fn diagnose(text: &str) -> (Vec<DiagnosticInfo>, Counts) {
    let diagnostics = match Spec::from_json_str(text) {
        Ok(spec) => spec.validate(),
        Err(err) => err.diagnostics(),
    };
    let infos: Vec<DiagnosticInfo> = diagnostics.iter().map(DiagnosticInfo::from).collect();
    let counts = count(&infos);
    (infos, counts)
}

/// The spec as the compiler reads it, for the inspector (B05-T02): the same migration,
/// parse and defaults as a compile (`sonarithm_spec::prepare::effective`), so what the
/// inspector shows is what will sound.
fn spec_effective(text: Option<&str>) -> Reply {
    let concepts = concept_rows();
    let channels = channel_limits();
    let effective = text.map(sonarithm_spec::prepare::effective);
    let instruments = music::instruments(
        match &effective {
            Some(Ok(effective)) => serde_json::from_str(&effective.canonical).ok(),
            _ => None,
        }
        .as_ref(),
    );
    let reply = match effective {
        None => SpecEffective {
            text: None,
            defaults: Vec::new(),
            migrated: false,
            diagnostics: Vec::new(),
            concepts,
            channels,
            instruments,
        },
        Some(Ok(effective)) => SpecEffective {
            text: Some(effective.canonical),
            defaults: effective
                .applied
                .iter()
                .filter_map(|applied| {
                    applied.location.as_ref().map(|pointer| DefaultInfo {
                        pointer: pointer.as_str().to_owned(),
                        rules: applied.rules.iter().map(ToString::to_string).collect(),
                    })
                })
                .collect(),
            migrated: effective.migrated,
            diagnostics: Vec::new(),
            concepts,
            channels,
            instruments,
        },
        Some(Err(diagnostics)) => SpecEffective {
            text: None,
            defaults: Vec::new(),
            migrated: false,
            diagnostics: diagnostics.iter().map(DiagnosticInfo::from).collect(),
            concepts,
            channels,
            instruments,
        },
    };
    Reply::SpecEffective(reply)
}

/// Every channel's limits, from the validator's table.
fn channel_limits() -> Vec<ChannelLimitsInfo> {
    use sonarithm_spec::track::ChannelName;
    ChannelName::ALL
        .into_iter()
        .map(|name| {
            let limits = sonarithm_spec::validate::channel_limits(name);
            ChannelLimitsInfo {
                channel: name.key().to_owned(),
                units: limits.units.iter().map(|u| u.key().to_owned()).collect(),
                plain: limits.plain,
                min: limits.min,
                max: limits.max,
                min_exclusive: limits.min_exclusive,
                integer: limits.integer,
            }
        })
        .collect()
}

/// NUMISONA's concept table as the inspector lists it; empty if the shipped table could
/// not be read (a build defect its own tests catch).
fn concept_rows() -> Vec<ConceptInfo> {
    use sonarithm_numisona::polarity::{ConceptTable, Polarity, TablePolarity};
    let Ok(table) = ConceptTable::builtin() else {
        return Vec::new();
    };
    table
        .rows()
        .map(|row| ConceptInfo {
            id: row.name.clone(),
            polarity: match row.polarity {
                TablePolarity::Positive => "positive",
                TablePolarity::Negative => "negative",
                TablePolarity::Avoid => "avoid",
                TablePolarity::Unknown => "unknown",
            }
            .to_owned(),
            auto_polarity: match row.default_polarity() {
                Polarity::Positive => "positive",
                Polarity::Negative => "negative",
            }
            .to_owned(),
            flagged: row.flagged,
            rules: row.rules.clone(),
        })
        .collect()
}

fn validation(text: &str) -> Reply {
    let (diagnostics, counts) = diagnose(text);
    Reply::Validation {
        diagnostics,
        counts,
    }
}

fn count(diagnostics: &[DiagnosticInfo]) -> Counts {
    let mut counts = Counts::default();
    for diagnostic in diagnostics {
        match diagnostic.severity.as_str() {
            "error" => counts.errors += 1,
            "warning" => counts.warnings += 1,
            _ => counts.info += 1,
        }
    }
    counts
}

fn hello(protocol: u32) -> Result<Reply, IpcError> {
    if protocol != PROTOCOL_VERSION {
        return Err(IpcError::new(
            &codes::PROTOCOL_MISMATCH,
            format!(
                "The user interface speaks IPC protocol {protocol}, but this host speaks protocol {PROTOCOL_VERSION}."
            ),
        ));
    }
    Ok(Reply::Hello {
        protocol: PROTOCOL_VERSION,
        app_version: sonarithm::VERSION.to_owned(),
    })
}

fn output(settings: &Settings) -> OutputConfig {
    let mut speech = SequencerConfig::default();
    speech.route = settings.speech.route;
    speech.duck_instead_of_pause = settings.speech.duck_instead_of_pause;
    speech.rate = WordsPerMinute(settings.speech.rate_wpm);
    OutputConfig {
        device: settings.audio.device.clone(),
        buffer_frames: settings.audio.buffer_frames,
        volume_db: settings.audio.volume_db,
        calibrated_latency_s: settings.audio.calibrated_latency_s.clone(),
        speech,
        // The effective modalities apply once the app has its layers (`output_config`).
        speech_muted: false,
        sonification_muted: false,
    }
}

/// The locale announcements are composed in until the UI language is a setting (12 §5).
const LOCALE: &str = "en-US";

/// The data that may be sent over the network (C04-T09b): the consent was given for it.
enum OutputData {
    /// Nothing is sent over the network, so there is nothing to compare.
    Any,
    /// Nothing was compiled when the person agreed: the next Score's.
    Next,
    /// This one.
    Agreed(Source),
}

/// Whether two specs read the same data, whatever else they say of it: the same open dataset,
/// the same file or chart, or the same function over the same range. How a file is read, how a
/// chart was corrected and how densely a function is sampled are edits of the same data.
/// Records that are written in the spec are the same only as long as none of them changes.
fn same_data(before: &Source, now: &Source) -> bool {
    match (before, now) {
        (
            Source::File { path, sheet, .. },
            Source::File {
                path: now,
                sheet: now_sheet,
                ..
            },
        ) => path == now && sheet == now_sheet,
        (Source::Chart { path, .. }, Source::Chart { path: now, .. }) => path == now,
        (
            Source::Function {
                expr,
                domain,
                variables,
                ..
            },
            Source::Function {
                expr: now_expr,
                domain: now_domain,
                variables: now_variables,
                ..
            },
        ) => {
            expr == now_expr
                && domain.map(f64::to_bits) == now_domain.map(f64::to_bits)
                && variables == now_variables
        }
        _ => before == now,
    }
}

/// The point of the first series that sounds at `position_s`: the last one starting at or
/// before it, or the first point when the playhead is before them all.
fn point_at(tree: &NavTree, position_s: f64) -> Option<NavNodeId> {
    let series_of = |mut id: NavNodeId| loop {
        let node = tree.node(id)?;
        if matches!(node.kind, NavKind::Series(_)) {
            return Some(id);
        }
        id = node.parent?;
    };
    let first_series = tree
        .iter()
        .find(|(_, node)| matches!(node.kind, NavKind::Series(_)))
        .map(|(id, _)| id)?;
    let mut first = None;
    let mut best: Option<(NavNodeId, f64)> = None;
    for (id, node) in tree.iter() {
        let NavKind::Point(point) = &node.kind else {
            continue;
        };
        if series_of(id) != Some(first_series) {
            continue;
        }
        let Some(t) = point.t else {
            continue;
        };
        first = first.or(Some(id));
        if t.0 <= position_s && best.is_none_or(|(_, at)| t.0 >= at) {
            best = Some((id, t.0));
        }
    }
    best.map(|(id, _)| id).or(first)
}

fn unknown_dataset(id: &str) -> IpcError {
    IpcError::new(
        &codes::UNKNOWN_DATASET,
        format!("No open dataset has the ID {id}."),
    )
}

/// The first error of a facade error, as an IPC error.
/// The first error diagnostic of a failed compile, or the failure itself.
pub(crate) fn first_error(err: &sonarithm::Error) -> IpcError {
    let diagnostics = err.diagnostics();
    diagnostics.iter().find(|d| d.is_error()).map_or_else(
        || IpcError::new(&codes::COMPILE_FAILED, err.to_string()),
        IpcError::from_diagnostic,
    )
}

/// Checks a UI-supplied export path: absolute, `.wav` or `.flac`, in a folder that exists
/// (09 §4: no path traversal from UI strings).
fn export_path(text: &str) -> Result<PathBuf, IpcError> {
    let path = PathBuf::from(text);
    let refuse = |why: &str| IpcError::new(&codes::EXPORT_PATH, why.to_owned());
    if !path.is_absolute() {
        return Err(refuse(
            "The export path must be a full path chosen in the save dialog.",
        ));
    }
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    if !matches!(extension.as_deref(), Some("wav" | "flac")) {
        return Err(refuse("The export file must end in .wav or .flac."));
    }
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(refuse("The export path has no file name."));
    };
    // Canonical, so `..` and links cannot move the target elsewhere (ADR-0017 §7).
    let folder = std::fs::canonicalize(folder)
        .ok()
        .filter(|folder| folder.is_dir())
        .ok_or_else(|| refuse("The export folder does not exist."))?;
    let target = folder.join(name);
    if target.exists() && !target.is_file() {
        return Err(refuse(
            "The export target exists and is not a file; choose another name.",
        ));
    }
    Ok(target)
}

/// The data extensions A04 reads.
const DATA_EXTENSIONS: [&str; 8] = [
    "csv", "tsv", "json", "ndjson", "parquet", "arrow", "xlsx", "ods",
];

/// The extensions of files that hold only charts (C01-T12). A `.json` file may hold a
/// chart (Vega-Lite, Vega, Plotly, Highcharts) or data; an XLSX workbook opens as data, its
/// cells being the chart's data.
const CHART_EXTENSIONS: [&str; 6] = ["pptx", "docx", "svg", "pdf", "html", "htm"];

/// A chart opened as a dataset: its table, the extraction's diagnostics (with the summary),
/// its correction state, and its template spec ([`chart_template`]; C01-T13).
type OpenedChart = (
    DataBundle,
    sonarithm_core::Diagnostics,
    corrections::ChartState,
    Option<String>,
);

/// The chart in `path` as a dataset, with the extraction's diagnostics and its summary
/// sentence (`SNR-ENG-385`, 10 §5), or `None` for a data file. A file with a chart
/// extension that holds no chart is an error; a `.json` file that holds none is data.
fn open_chart(
    path: &Path,
    name: &str,
    bundle: BundleId,
    table: TableId,
) -> Result<Option<OpenedChart>, IpcError> {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let chart_only = CHART_EXTENSIONS.contains(&extension.as_str());
    if !chart_only && extension != "json" {
        return Ok(None);
    }
    let bytes = std::fs::read(path).map_err(|_| {
        IpcError::new(
            &codes::FILE_REFUSED,
            format!("`{name}` cannot be opened: it does not exist or cannot be read."),
        )
    })?;
    let options = sonarithm::ExtractOptions::new().with_ids(bundle, table);
    match sonarithm::read_chart_bytes(&bytes, name, &options) {
        Ok(chart) => {
            let mut diagnostics = sonarithm_core::Diagnostics::new();
            diagnostics.push(sonarithm::summary_diagnostic(&chart));
            for diagnostic in &chart.report().diagnostics {
                diagnostics.push(diagnostic.clone());
            }
            let extractor = chart.report().extractor.clone();
            let version = chart.bundle().source().extractor_version.clone();
            let mut state = corrections::ChartState::new(bytes, name, &extractor, &version);
            state.set_points(chart.data());
            let template = chart_template(&chart, &format!("d{}", bundle.0));
            Ok(Some((chart.into_bundle(), diagnostics, state, template)))
        }
        Err(err) if chart_only => Err(err.diagnostics().iter().next().map_or_else(
            || IpcError::new(&codes::FILE_REFUSED, format!("`{name}` holds no chart.")),
            IpcError::from_diagnostic,
        )),
        Err(_) => Ok(None),
    }
}

/// Checks a UI-supplied data file: it exists, is a regular file (not a directory, device or
/// pipe) and has a data extension. Returns its canonical path (ADR-0017 §7). Errors name
/// the file only, never its folder.
fn data_file(path: &Path) -> Result<PathBuf, IpcError> {
    let name = file_name(path);
    let refuse = |why: &str| IpcError::new(&codes::FILE_REFUSED, format!("`{name}` {why}"));
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    if !extension
        .as_deref()
        .is_some_and(|ext| DATA_EXTENSIONS.contains(&ext) || CHART_EXTENSIONS.contains(&ext))
    {
        return Err(refuse("is not a data file SONARITHM reads."));
    }
    let canonical = std::fs::canonicalize(path)
        .map_err(|_| refuse("cannot be opened: it does not exist or cannot be read."))?;
    let regular = std::fs::metadata(&canonical).is_ok_and(|meta| meta.is_file());
    if !regular {
        return Err(refuse("is not a regular file."));
    }
    Ok(canonical)
}

/// A path's file name alone, for replies and messages (03 §2 `locator_redacted`).
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || "the file".to_owned(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// `text` without any mention of `folder`, in its display forms (a backstop: lower layers
/// already name files alone).
fn scrub(text: &str, folder: &Path) -> String {
    let shown = folder.display().to_string();
    if shown.is_empty() {
        return text.to_owned();
    }
    let mut out = text.to_owned();
    for form in [
        shown.clone(),
        shown.replace('\\', "/"),
        shown.replace('/', "\\"),
    ] {
        out = out.replace(&form, "");
    }
    out
}

fn summarize(
    id: &str,
    name: &str,
    bundle: &DataBundle,
    diagnostics: &sonarithm_core::Diagnostics,
) -> DatasetSummary {
    let table = bundle.primary();
    let fields = table
        .map(|table| {
            table
                .schema()
                .fields()
                .iter()
                .filter(|field| !field.name().starts_with("__snr_"))
                .map(|field| {
                    let meta = table.field_meta(field.name()).unwrap_or_default();
                    FieldSummary {
                        name: field.name().clone(),
                        data_type: field.data_type().to_string(),
                        field_type: meta.ftype.map(|t| t.as_str().to_owned()),
                        role: meta.role.map(|r| r.as_str().to_owned()),
                        unit: meta.unit.map(|u| u.text),
                        concept: meta.concept.map(|c| c.as_str().to_owned()),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    DatasetSummary {
        id: id.to_owned(),
        name: name.to_owned(),
        rows: table.map_or(0, sonarithm_data::Table::num_rows),
        fields,
        diagnostics: diagnostics.iter().map(DiagnosticInfo::from).collect(),
        chart_spec: None,
    }
}

/// Whether a diagnostic is a chart's extraction summary (`SNR-ENG-385`).
fn is_extraction_summary(diagnostic: &DiagnosticInfo) -> bool {
    diagnostic.code == "SNR-ENG-385"
}

/// The spec that plays `chart` through its chart-type template, reading dataset `id` as
/// Quick spec does (`{ "kind": "dataset", "id": … }`), so no path, absolute or not, is in
/// it (rule 9; C01-T13). `None` for a chart type with no template.
pub(crate) fn chart_template(chart: &sonarithm::Chart, id: &str) -> Option<String> {
    let spec = chart.spec()?;
    let mut value: serde_json::Value = serde_json::from_str(spec.text()).ok()?;
    value.get_mut("data")?["source"] = serde_json::json!({ "kind": "dataset", "id": id });
    serde_json::to_string_pretty(&value).ok()
}

fn report<'a>(
    ok: bool,
    diagnostics: impl Iterator<Item = &'a sonarithm_core::Diagnostic>,
    compiled: Option<&Compiled>,
) -> CompileReport {
    let diagnostics: Vec<DiagnosticInfo> = diagnostics.map(DiagnosticInfo::from).collect();
    let counts = count(&diagnostics);
    let score = compiled.map(|compiled| {
        let summary = compiled.summary();
        ScoreInfo {
            duration_s: summary.duration_s,
            mode: serde_json::to_value(summary.mode)
                .ok()
                .and_then(|mode| mode.as_str().map(str::to_owned))
                .unwrap_or_default(),
            spec_hash: summary.spec_hash,
            score_hash: summary.score_hash,
            tracks: summary
                .tracks
                .iter()
                .map(|track| TrackInfo {
                    id: track.id.clone(),
                    instrument: track.instrument.clone(),
                    events: u64::try_from(track.events).unwrap_or(u64::MAX),
                    estimated: u64::try_from(track.estimated).unwrap_or(u64::MAX),
                })
                .collect(),
            engines: summary.engines,
        }
    });
    CompileReport {
        ok,
        diagnostics,
        counts,
        score,
    }
}
