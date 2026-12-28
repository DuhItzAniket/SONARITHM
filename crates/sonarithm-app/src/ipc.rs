// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The IPC protocol v1 ([ADR-0017](../../docs/decisions/0017-ipc-protocol-v1.md)): every
//! request the UI can send, every reply and event it receives, and the typed error.
//!
//! A request is `{"command": "<name>", "args": {...}}` (no `args` for commands without
//! any); a reply is tagged by `reply` and an event by `event`. Field names are camelCase.
//! [`crate::App::dispatch`] is the only entry point; a host only moves this JSON. The one
//! exceptions are [`Request::TableFind`], which a host runs with [`crate::App::table_search`],
//! and [`Request::Announce`], which it hands to [`crate::UiTexts`] without its lock.
//!
//! ```
//! use sonarithm_app::ipc::Request;
//!
//! let request: Request = serde_json::from_str(r#"{"command": "transport_seek", "args": {"seconds": 2.5}}"#)?;
//! assert_eq!(request, Request::TransportSeek { seconds: 2.5 });
//! let play: Request = serde_json::from_str(r#"{"command": "transport_play"}"#)?;
//! assert_eq!(play, Request::TransportPlay);
//! # Ok::<(), serde_json::Error>(())
//! ```

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sonarithm_core::codes::CodeInfo;
use sonarithm_core::{Diagnostic, Severity};
use ts_rs::TS;

use crate::settings::Settings;

/// The protocol version host and UI must share (ADR-0017 §5). Adding a command, an
/// optional field, a reply or an event keeps it; a breaking change increments it.
pub const PROTOCOL_VERSION: u32 = 1;

pub mod binary;
pub mod meters;
pub mod typescript;

/// Every command with the [`Reply`] variant it answers with, in [`Request`] order. The
/// TypeScript client's `ReplyFor<C>` is generated from it; the contract test checks it
/// against [`crate::App::dispatch`].
pub const COMMANDS: &[(&str, &str)] = &[
    ("hello", "hello"),
    ("dataset_open", "dataset"),
    ("dataset_close", "datasets"),
    ("dataset_list", "datasets"),
    ("dataset_relink_check", "relink_check"),
    ("dataset_relink", "relinked"),
    ("spec_get", "spec"),
    ("spec_set", "spec"),
    ("spec_apply", "spec_patch"),
    ("spec_validate", "validation"),
    ("spec_effective", "spec_effective"),
    ("compile", "compile"),
    ("transport_state", "transport"),
    ("transport_play", "transport"),
    ("transport_pause", "transport"),
    ("transport_stop", "transport"),
    ("transport_seek", "transport"),
    ("transport_seek_by", "transport"),
    ("transport_set_speed", "transport"),
    ("transport_set_loop", "transport"),
    ("stop_all", "transport"),
    ("export_render", "job"),
    ("job_status", "job"),
    ("job_cancel", "job"),
    ("job_list", "jobs"),
    ("history_undo", "history"),
    ("history_redo", "history"),
    ("settings_get", "settings"),
    ("settings_set", "settings"),
    ("settings_notices", "settings_notices"),
    ("devices_list", "devices"),
    ("device_select", "transport"),
    ("project_get", "project"),
    ("project_new", "project"),
    ("project_open", "project"),
    ("tutorial_open", "project"),
    ("project_open_recent", "project"),
    ("project_save", "project"),
    ("project_data_choice", "project"),
    ("project_save_as", "project"),
    ("project_recent", "recent"),
    ("project_recovery", "recovery"),
    ("project_recover", "project"),
    ("project_discard_recovery", "recovery"),
    ("announce_repeat", "announce"),
    ("stream_offer", "stream_offer"),
    ("stream_connect", "streams"),
    ("stream_pause", "streams"),
    ("stream_resume", "streams"),
    ("stream_hide", "streams"),
    ("stream_set", "streams"),
    ("stream_stop", "streams"),
    ("stream_list", "streams"),
    ("stream_fields", "stream_fields"),
    ("live_start", "transport"),
    ("live_stop", "transport"),
    ("profile_list", "profiles"),
    ("profile_get", "profile"),
    ("profile_activate", "profiles"),
    ("profile_save", "profiles"),
    ("profile_import", "profiles"),
    ("profile_export", "profiles"),
    ("profile_flip_polarity", "compile"),
    ("settings_effective", "effective"),
    ("spec_quick", "spec"),
    ("spec_live", "spec"),
    ("corrections_get", "corrections"),
    ("corrections_apply", "corrections"),
    ("corrections_export", "corrections"),
    ("corrections_import", "corrections_import"),
    ("cursor_set", "cursor"),
    ("cursor_get", "cursor"),
    ("function_check", "function_check"),
    ("function_open", "function"),
    ("function_info", "function_details"),
    ("audify_calculate", "audify_readout"),
    ("chart_raster_open", "raster_chart"),
    ("chart_calibration_check", "calibration_check"),
    ("chart_calibration_apply", "dataset"),
    ("chart_raster_close", "raster_closed"),
    ("chart_points", "chart_points"),
    ("chart_point_edit", "corrections"),
    ("nav_move", "nav"),
    ("nav_where", "announce"),
    ("modality_toggle", "effective"),
    ("choices_reset", "effective"),
    ("braille_route", "cursor"),
    ("nav_query", "announce"),
    ("lint_list", "lint"),
    ("lint_fixes", "lint_fixes"),
    ("suggest_mappings", "suggestions"),
    ("insight_list", "insights"),
    ("table_find", "table_match"),
    ("announce", "announce"),
    ("music_scales", "music_scales"),
    ("instrument_preview", "instrument_preview"),
    ("live_outputs", "live_outputs"),
    ("live_output_offer", "live_output_offer"),
    ("live_output_open", "live_outputs"),
    ("live_output_close", "live_outputs"),
];

/// The commands whose reply is a binary view (ADR-0017 §6), sent with
/// [`crate::App::dispatch_binary`] and the transport's `binary`.
pub const BINARY_COMMANDS: &[&str] = &["view_get", "table_page", "playhead_map"];

/// Every event kind with the channel that carries it ([`Event::channel`]).
pub const EVENTS: &[(&str, &str)] = &[
    ("clock", "clock"),
    ("job_progress", "jobs"),
    ("job_done", "jobs"),
    ("playback_finished", "app"),
    ("device_changed", "app"),
    ("audio_failed", "app"),
    ("settings_notice", "app"),
    ("announcement", "announcements"),
    ("live_notice", "app"),
    ("cursor", "cursor"),
    ("corrections_changed", "app"),
    ("files_dropped", "app"),
    ("project_changed", "app"),
    ("close_requested", "app"),
    ("live_output_closed", "app"),
];

/// A command from the UI (09 §2.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "command",
    content = "args",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[non_exhaustive]
pub enum Request {
    /// The first request: checks the protocol version. Replies [`Reply::Hello`].
    Hello {
        /// The UI's [`PROTOCOL_VERSION`].
        protocol: u32,
    },
    /// Reads a data file and keeps it open in the session. Replies [`Reply::Dataset`].
    DatasetOpen {
        /// The file the user chose. Only its name is kept in summaries and logs.
        path: String,
    },
    /// Closes an open dataset. Replies [`Reply::Datasets`].
    DatasetClose {
        /// The dataset's ID, such as `d1`.
        id: String,
    },
    /// Lists the open datasets. Replies [`Reply::Datasets`].
    DatasetList,
    /// Reads an unavailable linked dataset's file again so the user can check it, without
    /// using the data (RFC-0008 §6, ADR-0017 "Relinking linked data"). Replies
    /// [`Reply::RelinkCheck`].
    DatasetRelinkCheck {
        /// The dataset's ID, such as `d2`.
        id: String,
    },
    /// Reads an unavailable linked dataset's file again and makes it available, marking the
    /// project unsaved (RFC-0008 §6). Replies [`Reply::Relinked`].
    DatasetRelink {
        /// The dataset's ID.
        id: String,
    },
    /// The session's spec. Replies [`Reply::Spec`].
    SpecGet,
    /// Replaces the session's spec text; undoable. Replies [`Reply::Spec`].
    SpecSet {
        /// The spec as JSON text.
        text: String,
    },
    /// Applies a JSON Patch (RFC 6902) to the session's spec, all or nothing, as one undoable
    /// edit. Replies [`Reply::SpecPatch`] with the validation diagnostics of the result.
    SpecApply {
        /// The operations, in order.
        patch: Vec<crate::patch::PatchOp>,
        /// A name for the edit in the history, such as `Set pitch range`.
        label: Option<String>,
        /// The generation an edit was worked out for ([`Reply::LintFixes`]). When the spec has
        /// changed or was compiled since, it is refused with `SNR-APP-040`. Without it the
        /// patch applies to the spec there is (C05-T11, additive).
        #[serde(default)]
        #[ts(optional = nullable)]
        generation: Option<u64>,
    },
    /// Validates spec text without changing the session. Replies [`Reply::Validation`].
    SpecValidate {
        /// The spec as JSON text.
        text: String,
    },
    /// The session's spec with every data-independent default the compiler applies written
    /// in, which defaults those are, and NUMISONA's concept table, for the inspector
    /// (B05-T02, ADR-0017 "Spec effective values"). Changes nothing. Replies
    /// [`Reply::SpecEffective`].
    SpecEffective,
    /// Compiles the session's spec against the open datasets. Replies [`Reply::Compile`].
    ///
    /// A spec whose source is a stream is checked against the rows received so far, and
    /// listening goes on with the spec it started with: the change is heard once listening
    /// stops and starts again. Before any row has come there is nothing to check it against,
    /// so the report is `ok` with no `score` ("Listen live", approved by the coordinator on
    /// 2026-12-26).
    /// Compiling never starts playback (A11Y-15).
    Compile,
    /// The authoritative transport state. Replies [`Reply::Transport`].
    TransportState,
    /// Starts or resumes playback, opening the audio device on first use.
    TransportPlay,
    /// Pauses at the current position.
    TransportPause,
    /// Stops and returns to the start.
    TransportStop,
    /// Moves the playhead to a position: at most the Score's duration, and while live
    /// inside `TransportState.liveBand`. The reply's position is where it went.
    TransportSeek {
        /// Seconds from the start of the Score, at most its duration.
        seconds: f64,
    },
    /// Moves the playhead by `deltaS` seconds from where it really is now, not from the
    /// last state the UI saw (B06-T06 review; additive, approved by the coordinator on
    /// 2026-11-28). Clamped to the Score, and while live to `TransportState.liveBand`;
    /// the reply's position is where it went.
    TransportSeekBy {
        /// Seconds to move: negative is back, positive is forward.
        delta_s: f64,
    },
    /// Changes the playback speed without changing pitch.
    TransportSetSpeed {
        /// The speed, 0.25 to 4.
        speed: f64,
    },
    /// Loops a range of the Score, or stops looping.
    TransportSetLoop {
        /// The range, or `null` to stop looping.
        range: Option<LoopSpan>,
    },
    /// Fades out every sound, cues included, and pauses: "stop all audio" (A11Y-15).
    StopAll,
    /// Renders the last compiled Score to a file in the background. Replies [`Reply::Job`].
    ExportRender {
        /// What to write.
        options: ExportRequest,
    },
    /// One job's state. Replies [`Reply::Job`].
    JobStatus {
        /// The job's ID.
        id: u64,
    },
    /// Cancels a job. Replies [`Reply::Job`].
    JobCancel {
        /// The job's ID.
        id: u64,
    },
    /// Every job of the session. Replies [`Reply::Jobs`].
    JobList,
    /// Undoes the last edit. Replies [`Reply::History`].
    HistoryUndo,
    /// Redoes the last undone edit. Replies [`Reply::History`].
    HistoryRedo,
    /// The settings. Replies [`Reply::Settings`].
    SettingsGet,
    /// Replaces the settings and saves them. Replies [`Reply::Settings`].
    SettingsSet {
        /// The new settings.
        settings: Settings,
    },
    /// Takes the notices about the settings held so far (ADR-0017 "Settings notices"). The
    /// UI sends it once it listens to the `app` channel; from then on each notice is a
    /// `settings_notice` event. Replies [`Reply::SettingsNotices`].
    SettingsNotices,
    /// The output devices. Replies [`Reply::Devices`].
    DevicesList,
    /// Chooses the output device (`null` for the system default) and saves it in the
    /// settings. Playback that was running pauses (sound-design §12 HS-05). Replies
    /// [`Reply::Transport`].
    DeviceSelect {
        /// The device's ID from `devices_list`, or `null`.
        id: Option<String>,
    },
    /// The project as it is; changes nothing (ADR-0017 "Project state, saving and
    /// closing"). Replies [`Reply::Project`].
    ProjectGet,
    /// Starts an empty, unsaved project. Replies [`Reply::Project`].
    ProjectNew,
    /// Opens a `.sonarithm` project the user chose, replacing the session (RFC-0002).
    /// Replies [`Reply::Project`] with warnings for linked data that is unavailable.
    ProjectOpen {
        /// The project file.
        path: String,
    },
    /// Replaces the session with the tutorial's project, which is built into the app (ADR-0017
    /// "The tutorial"). It plays nothing and asks nothing: the UI asks about unsaved work
    /// first. Replies [`Reply::Project`] with [`ProjectSummary::tutorial`] set.
    TutorialOpen {
        /// Which data.
        data: TutorialData,
    },
    /// Opens a project from the recent list by its position. Replies [`Reply::Project`].
    ProjectOpenRecent {
        /// The position in `project_recent`'s list.
        index: u32,
    },
    /// Saves the project to its file, keeping each dataset stored as it is. Refused with
    /// `SNR-APP-101` while [`ProjectSummary::needs_data_choice`] is set. Replies
    /// [`Reply::Project`].
    ProjectSave,
    /// Records the user's choice for data that is new to the project, for the saves that
    /// follow (RFC-0002 §15). Writes nothing. Replies [`Reply::Project`].
    ProjectDataChoice {
        /// Copy it into the project file; otherwise link the files it came from.
        embed_data: bool,
    },
    /// Saves the project to a new file the user chose. Replies [`Reply::Project`].
    ProjectSaveAs {
        /// The project file, ending in `.sonarithm`.
        path: String,
        /// Embed every dataset; otherwise data opened from files is linked.
        embed_data: bool,
        /// Replace the file if it exists (default yes, for callers that asked already). The
        /// UI sends `false`; an existing file is then refused with `SNR-APP-023`, naming the
        /// file alone, by the write itself, and the UI asks before sending `true`.
        #[serde(default = "yes")]
        overwrite: bool,
    },
    /// The recently opened or saved projects, by file name. Replies [`Reply::Recent`].
    ProjectRecent,
    /// The newest autosave of each earlier session that did not end cleanly, never this
    /// session's or another running copy's (RFC-0002 §15). Replies [`Reply::Recovery`].
    ProjectRecovery,
    /// Opens an autosave as an unsaved project. It is deleted once this session has
    /// autosaved the work itself. Replies [`Reply::Project`].
    ProjectRecover {
        /// The autosave's ID from `project_recovery`.
        id: u64,
    },
    /// Deletes every autosave `project_recovery` lists. Replies [`Reply::Recovery`].
    ProjectDiscardRecovery,
    /// Speaks the last announcement again (keyboard `nav.repeat`, R). During playback it
    /// pauses first, or ducks with "duck instead of pause" (keyboard §9.2). Replies
    /// [`Reply::Announce`].
    AnnounceRepeat,
    /// Describes a live stream source without opening it, for the consent prompt
    /// (ADR-0012, A11Y-16). Replies [`Reply::StreamOffer`] with a one-time token.
    StreamOffer {
        /// `websocket`, `osc`, `serial`, `mqtt` or `tail` (RFC-0001 stream sources).
        transport: String,
        /// The URL, for `websocket` and `mqtt`.
        #[serde(default)]
        url: Option<String>,
        /// The port, for `osc` and `serial`.
        #[serde(default)]
        port: Option<String>,
        /// The topic, for `mqtt`.
        #[serde(default)]
        topic: Option<String>,
        /// The file to follow, for `tail`: an absolute path the user chose.
        #[serde(default)]
        path: Option<String>,
    },
    /// Opens an offered stream. Send it only from the user's confirmation of that offer:
    /// one approval opens one connection. Replies [`Reply::Streams`].
    StreamConnect {
        /// The token from `stream_offer`.
        token: u64,
    },
    /// Pauses a stream: its data is discarded and its notices wait (A11Y-16). Replies
    /// [`Reply::Streams`].
    StreamPause {
        /// The stream's ID.
        id: String,
    },
    /// Resumes a paused or hidden stream. Replies [`Reply::Streams`].
    StreamResume {
        /// The stream's ID.
        id: String,
    },
    /// Hides a stream's notices: they go to the log only (A11Y-16). Replies
    /// [`Reply::Streams`].
    StreamHide {
        /// The stream's ID.
        id: String,
    },
    /// Sets a stream's pause and hide together, so turning one off never lifts the other
    /// for a moment (B06-T06 review; additive, approved by the coordinator on 2026-11-28).
    /// Both off resumes it. Replies [`Reply::Streams`].
    StreamSet {
        /// The stream's ID.
        id: String,
        /// Paused: its data is discarded and its notices wait.
        paused: bool,
        /// Hidden: its notices go to the log only.
        hidden: bool,
    },
    /// Stops and closes a stream. Replies [`Reply::Streams`].
    StreamStop {
        /// The stream's ID.
        id: String,
    },
    /// The open streams. Replies [`Reply::Streams`].
    StreamList,
    /// What a stream's rows hold, for the setup of listening: its fields, how fast rows
    /// come, and a suggested first sound. Read from the rows kept now; it opens and changes
    /// nothing. Before the first row the reply has no fields. Replies
    /// [`Reply::StreamFields`]. Added in protocol 1 ("Listen live"; additive, approved by the
    /// coordinator on 2026-12-26).
    StreamFields {
        /// The stream's ID.
        id: String,
    },
    /// Plays an open stream live through the session's spec, whose source must be a
    /// stream (B06-T07). About once a second the newest window is compiled and swapped in;
    /// playback follows about 2 s behind the newest data and never stops at a window's
    /// end. The Score that was loaded is unloaded at once, so nothing of it can sound as if
    /// it were the stream. Another stream's listening ends. Replies [`Reply::Transport`].
    LiveStart {
        /// The stream's ID.
        stream: String,
        /// Whether to play as soon as the first window comes: the user pressed "Listen
        /// live", which is the command that starts the sound (A11Y-15). Until then the
        /// transport is `playing` with `liveWaiting`, so Pause, Stop and Stop all audio
        /// cancel it. Without it nothing sounds until `transport_play`. Added in protocol 1
        /// ("Listen live"; additive, approved by the coordinator on 2026-12-26).
        #[serde(default)]
        play: bool,
    },
    /// Stops listening: the last window is unloaded, and the stream's connection stays open.
    /// `transport_stop` does the same while listening. Replies [`Reply::Transport`].
    LiveStop,
    /// The profiles: the presets, the user's, and the project's (ADR-0020). Replies
    /// [`Reply::Profiles`].
    ProfileList,
    /// One profile. Replies [`Reply::Profile`].
    ProfileGet {
        /// Its ID from `profile_list`.
        id: String,
    },
    /// Makes a profile active, or none. Replies [`Reply::Profiles`].
    ProfileActivate {
        /// Its ID, or `None` for no profile.
        id: Option<String>,
    },
    /// Saves a user profile, or the project's (`id` `project`). Presets cannot be changed.
    /// Replies [`Reply::Profiles`].
    ProfileSave {
        /// The profile to replace, or `None` for a new one.
        #[serde(default)]
        id: Option<String>,
        /// The profile.
        profile: Box<crate::profile::Profile>,
    },
    /// Imports a profile file the user chose as a new user profile. Replies
    /// [`Reply::Profiles`] with any warnings.
    ProfileImport {
        /// The file, ending in `.json`.
        path: String,
    },
    /// Exports a profile to a file the user chose. Replies [`Reply::Profiles`].
    ProfileExport {
        /// The profile's ID.
        id: String,
        /// The file, ending in `.json`, in an existing folder.
        path: String,
    },
    /// The one-key polarity flip (SDR-15, FR-032): toggles `field` in the active profile
    /// (a copy, when a preset or nothing is active), saves it and recompiles. Replies
    /// [`Reply::Compile`].
    ProfileFlipPolarity {
        /// The field mapped to pitch.
        field: String,
    },
    /// Every effective setting with the layer it came from (12 §3). Replies
    /// [`Reply::Effective`].
    SettingsEffective,
    /// A quick spec over an open dataset: x along time, y as pitch, the marks the
    /// profile prefers (11 §1, SDR-38). An undoable edit. Replies [`Reply::Spec`].
    SpecQuick {
        /// The dataset's ID.
        dataset: String,
        /// The x field; by default the template's choice.
        #[serde(default)]
        x: Option<String>,
        /// The y field.
        y: String,
    },
    /// A spec that plays an open stream, set as one undoable edit, as `spec_quick` is for a
    /// dataset. It replaces the session's spec, or with no `sound` changes only its data
    /// source. The source names no folder, user name, password or query (AGENTS rule 9),
    /// because `live_start` takes the stream by its ID. A mode it changes is not announced:
    /// listening says itself what starts. It neither compiles nor plays. Replies
    /// [`Reply::Spec`]. Added in protocol 1 ("Listen live"; additive, approved by the
    /// coordinator on 2026-12-26).
    SpecLive {
        /// The stream's ID.
        stream: String,
        /// What to hear. `null` keeps the sound of the session's spec, which must play a
        /// stream already, and changes only which stream it reads: a reopened project whose
        /// stream now has another address (`SNR-APP-073` otherwise).
        sound: Option<LiveSound>,
    },
    /// The corrections of a dataset opened from a chart (C02-T06, RFC-0005). Replies
    /// [`Reply::Corrections`].
    CorrectionsGet {
        /// The dataset's ID.
        dataset: String,
    },
    /// Applies a JSON Patch (RFC 6902) to a chart dataset's correction document, all or
    /// nothing, as one undoable edit; the dataset is re-extracted with the corrections
    /// (RFC-0005 §9). Replies [`Reply::Corrections`].
    CorrectionsApply {
        /// The dataset's ID.
        dataset: String,
        /// The operations on the correction document (RFC-0005 §2), in order.
        patch: Vec<crate::patch::PatchOp>,
        /// A name for the edit in the history, such as `Move Series 2#4 to 64`.
        label: Option<String>,
    },
    /// Writes a dataset's corrections to a correction file (RFC-0005 §5, §6, §11). The file
    /// holds no paths, names or times. Replies [`Reply::Corrections`].
    CorrectionsExport {
        /// The dataset's ID.
        dataset: String,
        /// The file, ending in `.json`, in an existing folder.
        path: String,
        /// Whether the person's notes go with the edits.
        #[serde(default = "yes")]
        notes: bool,
        /// Whether the chart's pixels go too (PNG charts only; off unless asked).
        #[serde(default)]
        include_image: bool,
        /// Replace the file if it exists (default yes, for callers that asked already). The
        /// UI sends `false`; an existing file is then refused with `SNR-APP-023`, naming the
        /// file alone, and the UI asks before sending `true` (ADR-0017 "Chart points and
        /// edits", the cross-lane review of C02-T11).
        #[serde(default = "yes")]
        overwrite: bool,
    },
    /// Reads a correction file made on this chart and previews what it would do; with
    /// `confirm`, appends what applies as one undoable edit (RFC-0005 §11). Replies
    /// [`Reply::CorrectionsImport`].
    CorrectionsImport {
        /// The dataset's ID.
        dataset: String,
        /// The correction file (`.json`).
        path: String,
        /// Apply it, rather than only preview it.
        #[serde(default)]
        confirm: bool,
    },
    /// Moves the one cursor to a row of a dataset (B04-T06, ADR-0017 "Cursor"). Replies
    /// [`Reply::Cursor`] and sends a `cursor` event, which every view follows.
    CursorSet {
        /// The dataset's ID.
        dataset: String,
        /// The zero-based row in the dataset's first table: a table page's `__snr_row`.
        row: u64,
        /// Where the move came from; it decides what is spoken.
        origin: CursorOrigin,
    },
    /// Where the cursor is. Replies [`Reply::Cursor`].
    CursorGet,
    /// Reads a function's expression without sampling it, for live diagnostics (C03-T08,
    /// ADR-0017 "Functions"). Replies [`Reply::FunctionCheck`]; a bad expression is a
    /// result, not an error.
    FunctionCheck {
        /// The expression in `x` (ADR-0028), at most 4096 bytes (`SNR-APP-088`).
        expr: String,
        /// Named constants, at most 64.
        #[serde(default)]
        variables: BTreeMap<String, f64>,
    },
    /// Samples a function and opens it as a dataset, like `dataset_open` (C03-T08).
    /// Replies [`Reply::Function`]. Sampling errors are `SNR-ENG-400` to `404`.
    FunctionOpen {
        /// The expression in `x` (ADR-0028), at most 4096 bytes.
        expr: String,
        /// `[min, max]` of `x`.
        domain: [f64; 2],
        /// The number of samples; default 1000. Exclusive with `step`.
        #[serde(default)]
        samples: Option<u32>,
        /// The sampling step, instead of `samples`.
        #[serde(default)]
        step: Option<f64>,
        /// Named constants, at most 64.
        #[serde(default)]
        variables: BTreeMap<String, f64>,
        /// A name for the dataset; by default `f(x) = ` and the canonical expression.
        #[serde(default)]
        name: Option<String>,
    },
    /// The function behind an open dataset, by its ID (C03-T08b; #498 review): its summary
    /// and critical points, so the Inspector shows them for any function dataset, one opened
    /// earlier or reopened from a project, not only the last one `function_open` returned.
    /// Replies [`Reply::FunctionDetails`], whose `function` is `None` for a dataset that is
    /// not a function.
    FunctionInfo {
        /// The dataset's ID.
        dataset: String,
    },
    /// The audification calculator (SDR-31) for the series a track with the `audify` mark
    /// would play from a dataset, on the encoder's own grid (C03-T08). Replies
    /// [`Reply::AudifyReadout`].
    AudifyCalculate {
        /// The dataset's ID.
        dataset: String,
        /// The time field; by default the field with the x role.
        #[serde(default)]
        time: Option<String>,
        /// The speed-up k; by default from `topHz`, else SDR-44's 4 kHz top.
        #[serde(default)]
        k: Option<f64>,
        /// Where the top of the band should land, in Hz.
        #[serde(default)]
        top_hz: Option<f64>,
    },
    /// Opens a PNG or JPEG chart image to calibrate it (C02-T10, ADR-0017 "Raster
    /// calibration"): decodes it under the raster budgets and keeps it in a session, reading
    /// no data yet. Replies [`Reply::RasterChart`].
    ChartRasterOpen {
        /// The file the user chose. Only its name is kept or reported.
        path: String,
    },
    /// Checks a calibration as it is entered: fits each axis with two anchors or more, runs
    /// the 10 §3.1 checks and reads the values at `at`, without extracting. Replies
    /// [`Reply::CalibrationCheck`].
    ChartCalibrationCheck {
        /// The session from `chart_raster_open`.
        id: u64,
        /// The anchors so far.
        calibration: RasterCalibration,
        /// A pixel position to read the values at (a pixel's centre is `i + 0.5`).
        #[serde(default)]
        at: Option<[f64; 2]>,
        /// The fit keys whose per-pixel values the dialog already holds; values come for
        /// any other fit.
        #[serde(default)]
        have: FitKeys,
    },
    /// Reads the chart through `calibration` and opens it as a dataset, recording the
    /// calibration in its correction document; the session ends. Replies [`Reply::Dataset`].
    ChartCalibrationApply {
        /// The session from `chart_raster_open`.
        id: u64,
        /// The calibration: two anchors or more on each axis.
        calibration: RasterCalibration,
    },
    /// Ends a calibration session without reading the chart. Replies [`Reply::RasterClosed`].
    ChartRasterClose {
        /// The session from `chart_raster_open`.
        id: u64,
    },
    /// A page of the points of a dataset read from a chart, after its corrections, with
    /// each point's stable ID and table row (C02-T11; ADR-0017 "Chart points and edits").
    /// Replies [`Reply::ChartPoints`].
    ChartPoints {
        /// The dataset's ID.
        dataset: String,
        /// The first point, counted from 0 in table order.
        #[serde(default)]
        offset: u32,
        /// The most points to send; at most 2 000, and 500 when absent.
        #[serde(default)]
        limit: Option<u32>,
        /// Whether to send the image with the first page; true when absent. The view asks
        /// for it once per dataset.
        #[serde(default = "yes")]
        image: bool,
    },
    /// Corrects one point of a dataset read from a chart: the app core writes the RFC-0005
    /// edit with its `was` guard from the point's current value and applies it as
    /// `corrections_apply` does, as one undoable edit (C02-T11). Replies
    /// [`Reply::Corrections`].
    ChartPointEdit {
        /// The dataset's ID.
        dataset: String,
        /// The change.
        edit: PointEdit,
        /// A name for the edit in the history; one is made from the change when absent.
        #[serde(default)]
        label: Option<String>,
    },
    /// Moves the one cursor with a chart explorer verb (B03-T09, ADR-0017 "Navigation";
    /// keyboard-and-navigation §4.2). Replies [`Reply::Nav`], sends a `cursor` event with
    /// origin `nav` and announces the outcome.
    NavMove {
        /// The verb.
        verb: NavVerb,
    },
    /// Announces where the cursor is: every level with its position, the neighbours and the
    /// excluded series (keyboard §6, A11Y-07). The cursor does not move. Replies
    /// [`Reply::Announce`].
    NavWhere,
    /// Turns a modality on or off, or switches the verbosity (keyboard §5.5, B03-T09),
    /// flipping its effective value in the explicit-UI-action layer, which is saved. The
    /// change is announced with `E-MODE`: before speech goes off, after it comes on. A
    /// change that would leave speech, sonification and braille all off is refused
    /// (`SNR-APP-094`). Replies [`Reply::Effective`].
    ModalityToggle {
        /// What to flip.
        modality: ToggleTarget,
    },
    /// Clears the toggles' choices, back to the profile's values. Replies
    /// [`Reply::Effective`].
    ChoicesReset,
    /// A braille routing-key press on cell `cell` of the braille field (B03-T10, keyboard
    /// §14). In sparkline mode it moves the one cursor to the point under the cell, with
    /// origin `braille`; in review mode it changes nothing. Replies [`Reply::Cursor`].
    BrailleRoute {
        /// The cell, from 0.
        cell: u32,
    },
    /// Answers a query of the query menu about the cursor's series (keyboard §7, B03-T09):
    /// announced as a response; the cursor does not move. Replies [`Reply::Announce`].
    NavQuery {
        /// The question.
        query: NavQuery,
        /// The track of the series to answer about; by default the cursor's series, as
        /// before (C05-T11, additive).
        #[serde(default)]
        #[ts(optional = nullable)]
        series: Option<String>,
    },
    /// Queues a text the UI composed with the app core's own announcements (ADR-0017
    /// "Announcements from the UI"). It comes back as an [`AnnouncementInfo`] with the same
    /// `ticket` when it may be said; only then does the UI say it. Replies
    /// [`Reply::Announce`]. A host passes it on with [`crate::UiTexts`], without its lock.
    Announce {
        /// The text, already localized, of at most 2,000 characters. It can hold a file's
        /// name, never a path, and is not written to diagnostics logs.
        text: String,
        /// What it is, which decides when it is said.
        kind: TextKind,
        /// A number the UI counts up, to know its texts again.
        ticket: u32,
    },
    /// The perceptual lint's findings in the last compile, as `sonarithm lint` selects them
    /// (C05-T11, ADR-0017 "Checks"). It compiles and changes nothing. Replies
    /// [`Reply::Lint`].
    LintList,
    /// Works out the one edit that settles each fixable finding of `lint_list`, by compiling
    /// the spec with it (C05-T11). It changes nothing. Replies [`Reply::LintFixes`]. A host
    /// runs it with [`crate::App::lint_fixes`], so that other commands need not wait for it.
    LintFixes,
    /// What the design rules suggest for the session's spec and data (C05-T09, C05-T11). It
    /// changes nothing. Replies [`Reply::Suggestions`].
    SuggestMappings,
    /// The compiled Score's insights in words, in the order the next-insight verb visits them
    /// (A11Y-24, C05-T11). It moves nothing. Replies [`Reply::Insights`].
    InsightList,
    /// Finds the next cell of a dataset that matches, in the order the data table shows, or
    /// the previous one (keyboard §5.18, ADR-0017 "Finding a cell"). Nothing moves and
    /// nothing is announced. Replies [`Reply::TableMatch`]. A host runs it with
    /// [`crate::App::table_search`], so that other commands need not wait for it. Added in
    /// protocol 1 (additive, approved by the coordinator on 2026-12-27).
    TableFind {
        /// The dataset's ID.
        dataset: String,
        /// What to find.
        query: TableQuery,
        /// The one field to search; by default all.
        field: Option<String>,
        /// The order shown, as in [`Request::TablePage`].
        sort: Option<TableSort>,
        /// The cell to search from, which comes last itself; by default the search starts at
        /// the first cell, or with `backward` at the last.
        from: Option<TableCell>,
        /// Whether to find the previous match.
        backward: bool,
    },
    /// What each scale costs in the pitch range of a track, before one is chosen (C04-T09,
    /// SDR-10; ADR-0017 "Musical settings"). Changes nothing. Replies [`Reply::MusicScales`].
    MusicScales {
        /// The track's ID.
        track: String,
        /// The note the scales start on, such as `C` or `F#`.
        tonic: String,
    },
    /// Plays three notes as a track will play them: its instrument, its pitch range and its
    /// scale, if it has one (C04-T09; ADR-0017 "Musical settings"). Only ever on a person's
    /// request (A11Y-15). Changes nothing. Replies [`Reply::InstrumentPreview`].
    InstrumentPreview {
        /// The track's ID.
        track: String,
    },
    /// The outputs to other programs that are open (C04-T09; ADR-0017 "Live output").
    /// Replies [`Reply::LiveOutputs`].
    LiveOutputs {
        /// Also list the names of the MIDI ports. It asks the system's MIDI service and opens
        /// no port; a UI does it only when somebody is choosing one.
        ports: bool,
    },
    /// Describes an output for the question, and keeps it under a one-time token. It reads
    /// only the text: nothing is opened or sent, and no name is looked up (ADR-0012). A
    /// newer offer makes this one void. Replies [`Reply::LiveOutputOffer`].
    LiveOutputOffer {
        /// Where the notes would go.
        target: LiveOutputTarget,
    },
    /// Opens the output of the newest offer. A UI sends it only from the person's own choice:
    /// "Start sending" in the question for OSC, the button beside the port for MIDI. Notes go
    /// out only while the sound plays. Replies [`Reply::LiveOutputs`].
    LiveOutputOpen {
        /// The offer's token.
        token: u64,
    },
    /// Closes the output of one kind, or both, after ending the notes that sound. Replies
    /// [`Reply::LiveOutputs`].
    LiveOutputClose {
        /// Which one; `null` for both.
        kind: Option<LiveOutputKind>,
    },
    /// A downsampled view of two fields of a dataset for drawing (03 §7). Binary: a view of
    /// kind `m4Tile` or `lttbTile` with the columns `row`, `x` and `y` (ADR-0017 §6).
    ViewGet {
        /// The dataset's ID.
        dataset: String,
        /// The x field: numbers, dates or timestamps.
        x: String,
        /// The y field.
        y: String,
        /// The x range to draw; by default all of x.
        range: Option<ViewRange>,
        /// The plot's width in device pixels.
        px_width: u32,
        /// M4 for plots (pixel-exact, used when zooming), LTTB for overviews.
        method: ViewMethod,
    },
    /// A page of a dataset's rows for the data table. Binary: a `tablePage` view whose
    /// first column, `__snr_row`, holds each row's index.
    TablePage {
        /// The dataset's ID.
        dataset: String,
        /// The first row of the page, in sort order.
        offset: u64,
        /// The most rows, at most 10 000.
        limit: u32,
        /// The order; by default the table's.
        sort: Option<TableSort>,
    },
    /// Where the playhead is on a plot of a dataset (B04-T04, ADR-0017 §6): which x value
    /// plays at which Score time. Binary: a `playheadMap` view with the columns `t` (seconds,
    /// ascending) and `x`; between two rows the line moves evenly, after the last it stays.
    /// It has no rows when nothing of the dataset plays, when `x` is not a number or a time,
    /// and while a live stream is heard: then there is no playhead to show. Ask again after
    /// each compile. Times are Score time, whatever the playback speed. Added in protocol 1
    /// (additive, approved by the coordinator on 2026-12-26).
    PlayheadMap {
        /// The dataset's ID.
        dataset: String,
        /// The plot's x field.
        x: String,
        /// The plot's y field: the series that plays it, else the first that is heard.
        y: String,
        /// The x range drawn; by default all of x.
        range: Option<ViewRange>,
        /// The plot's width in device pixels: at most two points are kept per visit to a pixel
        /// column.
        px_width: u32,
    },
}

/// An x range for [`Request::ViewGet`], in the x field's units (seconds for times).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ViewRange {
    /// The left edge.
    pub start: f64,
    /// The right edge.
    pub end: f64,
}

/// How a view is downsampled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ViewMethod {
    /// Min, max, first and last per pixel column: pixel-exact lines (M4, VLDB 2014).
    M4,
    /// Largest-Triangle-Three-Buckets: `pxWidth` representative points.
    Lttb,
}

/// The order of a table page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableSort {
    /// The field to sort by.
    pub field: String,
    /// Largest first.
    pub descending: bool,
}

/// What [`Request::TableFind`] looks for. A cell matches if any part does; the app core never
/// sees localized words or number formats, which the UI turns into the last three.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableQuery {
    /// Text and dates match when they contain this, ignoring case. At most 256 characters
    /// (`SNR-APP-105`); blank text finds nothing.
    pub text: String,
    /// The number the text is in the user's locale, as plain decimal text: digits, with a
    /// minus sign or a fraction if it has them (`-1234.5`). Text, because a JavaScript number
    /// cannot hold every 64-bit integer.
    pub number: Option<String>,
    /// Set when the text is the word shown for true or for false.
    pub truth: Option<bool>,
    /// Whether the text is the word shown for a missing value.
    pub missing: bool,
}

/// A cell of the data table, as shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableCell {
    /// The row's index in the dataset, `__snr_row`, as in [`Request::CursorSet`].
    pub row: u64,
    /// 0 is the row number, 1 to n the fields, n + 1 the provenance.
    pub column: u32,
}

/// The cell [`Request::TableFind`] found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FoundCell {
    /// The row's place in the order shown, from 0: the `offset` of a page that starts there.
    pub position: u64,
    /// The field.
    pub field: String,
    /// The match's number in the order shown, from 1.
    pub index: u64,
    /// Whether the search went on from the other end of the table.
    pub wrapped: bool,
}

impl Request {
    /// The command name on the wire, such as `transport_seek`.
    #[must_use]
    #[expect(clippy::too_many_lines, reason = "one line per command")]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Hello { .. } => "hello",
            Self::DatasetOpen { .. } => "dataset_open",
            Self::DatasetClose { .. } => "dataset_close",
            Self::DatasetList => "dataset_list",
            Self::DatasetRelinkCheck { .. } => "dataset_relink_check",
            Self::DatasetRelink { .. } => "dataset_relink",
            Self::SpecGet => "spec_get",
            Self::SpecSet { .. } => "spec_set",
            Self::SpecApply { .. } => "spec_apply",
            Self::SpecValidate { .. } => "spec_validate",
            Self::SpecEffective => "spec_effective",
            Self::Compile => "compile",
            Self::TransportState => "transport_state",
            Self::TransportPlay => "transport_play",
            Self::TransportPause => "transport_pause",
            Self::TransportStop => "transport_stop",
            Self::TransportSeek { .. } => "transport_seek",
            Self::TransportSeekBy { .. } => "transport_seek_by",
            Self::TransportSetSpeed { .. } => "transport_set_speed",
            Self::TransportSetLoop { .. } => "transport_set_loop",
            Self::StopAll => "stop_all",
            Self::ExportRender { .. } => "export_render",
            Self::JobStatus { .. } => "job_status",
            Self::JobCancel { .. } => "job_cancel",
            Self::JobList => "job_list",
            Self::HistoryUndo => "history_undo",
            Self::HistoryRedo => "history_redo",
            Self::SettingsGet => "settings_get",
            Self::SettingsSet { .. } => "settings_set",
            Self::SettingsNotices => "settings_notices",
            Self::DevicesList => "devices_list",
            Self::DeviceSelect { .. } => "device_select",
            Self::ProjectGet => "project_get",
            Self::ProjectNew => "project_new",
            Self::ProjectOpen { .. } => "project_open",
            Self::TutorialOpen { .. } => "tutorial_open",
            Self::ProjectOpenRecent { .. } => "project_open_recent",
            Self::ProjectSave => "project_save",
            Self::ProjectDataChoice { .. } => "project_data_choice",
            Self::ProjectSaveAs { .. } => "project_save_as",
            Self::ProjectRecent => "project_recent",
            Self::ProjectRecovery => "project_recovery",
            Self::ProjectRecover { .. } => "project_recover",
            Self::ProjectDiscardRecovery => "project_discard_recovery",
            Self::AnnounceRepeat => "announce_repeat",
            Self::StreamOffer { .. } => "stream_offer",
            Self::StreamConnect { .. } => "stream_connect",
            Self::StreamPause { .. } => "stream_pause",
            Self::StreamResume { .. } => "stream_resume",
            Self::StreamHide { .. } => "stream_hide",
            Self::StreamSet { .. } => "stream_set",
            Self::StreamStop { .. } => "stream_stop",
            Self::StreamList => "stream_list",
            Self::StreamFields { .. } => "stream_fields",
            Self::LiveStart { .. } => "live_start",
            Self::LiveStop => "live_stop",
            Self::ProfileList => "profile_list",
            Self::ProfileGet { .. } => "profile_get",
            Self::ProfileActivate { .. } => "profile_activate",
            Self::ProfileSave { .. } => "profile_save",
            Self::ProfileImport { .. } => "profile_import",
            Self::ProfileExport { .. } => "profile_export",
            Self::ProfileFlipPolarity { .. } => "profile_flip_polarity",
            Self::SettingsEffective => "settings_effective",
            Self::SpecQuick { .. } => "spec_quick",
            Self::SpecLive { .. } => "spec_live",
            Self::CorrectionsGet { .. } => "corrections_get",
            Self::CorrectionsApply { .. } => "corrections_apply",
            Self::CorrectionsExport { .. } => "corrections_export",
            Self::CorrectionsImport { .. } => "corrections_import",
            Self::CursorSet { .. } => "cursor_set",
            Self::CursorGet => "cursor_get",
            Self::FunctionCheck { .. } => "function_check",
            Self::FunctionOpen { .. } => "function_open",
            Self::FunctionInfo { .. } => "function_info",
            Self::AudifyCalculate { .. } => "audify_calculate",
            Self::ChartRasterOpen { .. } => "chart_raster_open",
            Self::ChartCalibrationCheck { .. } => "chart_calibration_check",
            Self::ChartCalibrationApply { .. } => "chart_calibration_apply",
            Self::ChartRasterClose { .. } => "chart_raster_close",
            Self::ChartPoints { .. } => "chart_points",
            Self::ChartPointEdit { .. } => "chart_point_edit",
            Self::NavMove { .. } => "nav_move",
            Self::NavWhere => "nav_where",
            Self::ModalityToggle { .. } => "modality_toggle",
            Self::ChoicesReset => "choices_reset",
            Self::BrailleRoute { .. } => "braille_route",
            Self::NavQuery { .. } => "nav_query",
            Self::LintList => "lint_list",
            Self::LintFixes => "lint_fixes",
            Self::SuggestMappings => "suggest_mappings",
            Self::InsightList => "insight_list",
            Self::TableFind { .. } => "table_find",
            Self::Announce { .. } => "announce",
            Self::MusicScales { .. } => "music_scales",
            Self::InstrumentPreview { .. } => "instrument_preview",
            Self::LiveOutputs { .. } => "live_outputs",
            Self::LiveOutputOffer { .. } => "live_output_offer",
            Self::LiveOutputOpen { .. } => "live_output_open",
            Self::LiveOutputClose { .. } => "live_output_close",
            Self::ViewGet { .. } => "view_get",
            Self::TablePage { .. } => "table_page",
            Self::PlayheadMap { .. } => "playhead_map",
        }
    }
}

/// A successful reply.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "reply",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[non_exhaustive]
pub enum Reply {
    /// The protocol versions agree.
    Hello {
        /// The host's [`PROTOCOL_VERSION`].
        protocol: u32,
        /// The SONARITHM version of the host.
        app_version: String,
    },
    /// One dataset.
    Dataset(DatasetSummary),
    /// The open datasets, in the order they were opened.
    Datasets {
        /// The datasets.
        datasets: Vec<DatasetSummary>,
    },
    /// The session's spec.
    Spec(SpecState),
    /// The spec after a patch.
    SpecPatch(SpecPatchResult),
    /// The spec as the compiler reads it (B05-T02).
    SpecEffective(SpecEffective),
    /// The lint findings of the last compile (C05-T11).
    Lint {
        /// The findings, in the compile's order.
        findings: Vec<FindingInfo>,
        /// Whether the spec turns the experimental rules on (`lint.experimental`).
        experimental: bool,
        /// The generation of the spec and its last compile, as [`Reply::LintFixes`] has it.
        generation: u64,
    },
    /// The fixes of the last compile's findings (C05-T11).
    LintFixes {
        /// One for each finding that has a fix. A fixable finding without one has none.
        fixes: Vec<FixInfo>,
        /// The generation they are for: `spec_apply` takes it and refuses an older one. A
        /// change of the spec and a compile each begin a new one.
        generation: u64,
    },
    /// The mapping suggestions (C05-T11).
    Suggestions {
        /// The suggestions, in a fixed order that says nothing about importance.
        list: Vec<SuggestionInfo>,
        /// What to say about the list as a whole.
        notes: Vec<String>,
    },
    /// The compiled Score's insights (C05-T11).
    Insights {
        /// The insights, series by series.
        list: Vec<InsightInfo>,
    },
    /// The diagnostics of spec text.
    Validation {
        /// Every diagnostic, in the validator's order.
        diagnostics: Vec<DiagnosticInfo>,
        /// Errors, warnings and infos.
        counts: Counts,
    },
    /// The result of a compile.
    Compile(CompileReport),
    /// The transport, after the command.
    Transport(TransportState),
    /// The one cursor (B04-T06).
    Cursor(CursorState),
    /// An expression read without sampling it (C03-T08).
    FunctionCheck {
        /// Whether it reads.
        ok: bool,
        /// Its canonical form, when it reads.
        canonical: Option<String>,
        /// Why it does not: one diagnostic, `SNR-ENG-400` to `403`.
        diagnostics: Vec<DiagnosticInfo>,
        /// Where reading stopped, `[at, len]` in characters as the message counts them,
        /// when the error has a place.
        span: Option<[u32; 2]>,
    },
    /// A function opened as a dataset (C03-T08).
    Function {
        /// The dataset, as `dataset_open` gives it.
        dataset: DatasetSummary,
        /// The function and its critical points.
        function: FunctionInfo,
    },
    /// The function behind a dataset (C03-T08b), for `function_info`.
    FunctionDetails {
        /// The dataset's ID.
        dataset: String,
        /// The function and its critical points; `None` when the dataset is not a function.
        function: Option<FunctionInfo>,
    },
    /// The audification calculator (SDR-31, C03-T08).
    AudifyReadout {
        /// The speed-up.
        k: f64,
        /// The series' own rate: samples per second, per unit of the time field, or per row.
        fs_hz: f64,
        /// The samples on the uniform grid.
        samples: u64,
        /// The field it plays.
        series: String,
        /// How long it plays, T/k, in seconds.
        duration_s: f64,
        /// The band it sounds in, `[k/T, k·fs/2]`, in Hz.
        band_hz: [f64; 2],
        /// The part of the band inside 20 Hz to 20 kHz, if any.
        audible_hz: Option<[f64; 2]>,
        /// `SNR-ENG-461` when part of the band is inaudible, `462` when all of it is.
        codes: Vec<String>,
    },
    /// A chart image open for calibration (C02-T10).
    RasterChart {
        /// The session, for the calibration commands.
        id: u64,
        /// The file name alone.
        name: String,
        /// The image's width in pixels.
        width_px: u32,
        /// The image's height in pixels.
        height_px: u32,
        /// The image as a `data:` URL, its media type from the bytes' signature.
        image: String,
        /// The plot area the axis lines bound, in pixels, when both lines are found.
        plot_area: Option<PlotAreaInfo>,
    },
    /// A calibration checked as it stands (C02-T10).
    CalibrationCheck {
        /// Why an axis does not fit, and the warnings of one that does, x first.
        diagnostics: Vec<DiagnosticInfo>,
        /// The x axis's fit, once it has two anchors that fit.
        x: Option<AxisFitInfo>,
        /// The y axis's fit.
        y: Option<AxisFitInfo>,
        /// The values at `at`, when it was given and each axis fits.
        value_at: Option<ValueAt>,
        /// Each fitted axis's value at every pixel column (x) or row (y), so the dialog says
        /// a crosshair step's value in the same moment as its pixel. The values come once
        /// per fit: a check whose fit this session was already sent gives the fit's key
        /// without them.
        values: AxisValues,
    },
    /// A calibration session ended (C02-T10).
    RasterClosed {
        /// The session that ended.
        id: u64,
    },
    /// A page of a chart dataset's points (C02-T11).
    ChartPoints(ChartPointsPage),
    /// What a chart explorer verb did (B03-T09).
    Nav(NavResult),
    /// One job.
    Job(JobInfo),
    /// Every job.
    Jobs {
        /// The jobs, oldest first.
        jobs: Vec<JobInfo>,
    },
    /// The result of an undo or redo.
    History(HistoryState),
    /// The settings in effect.
    Settings(Settings),
    /// The notices about the settings that were waiting for the UI.
    SettingsNotices {
        /// Oldest first; empty when there are none, or when they were taken already.
        notices: Vec<SettingsNoticeInfo>,
    },
    /// The output devices.
    Devices {
        /// The devices, the system default marked.
        devices: Vec<DeviceSummary>,
    },
    /// The project after opening or saving.
    Project(ProjectSummary),
    /// What relinking a linked dataset would use (RFC-0008 §6): the dialog's facts.
    RelinkCheck {
        /// The file name alone.
        name: String,
        /// The file's rows now.
        rows: u64,
        /// The rows the project recorded.
        recorded_rows: u64,
        /// Why the data could not be verified.
        reason: RelinkReason,
    },
    /// A linked dataset relinked (RFC-0008 §6).
    Relinked {
        /// The dataset, as `dataset_open` gives it; `rows` is its row count now.
        dataset: DatasetSummary,
        /// The project, unsaved, with the dataset available.
        project: ProjectSummary,
    },
    /// The recent projects.
    Recent {
        /// Most recent first.
        projects: Vec<RecentProject>,
    },
    /// Autosaves that can be recovered.
    Recovery {
        /// Newest first.
        autosaves: Vec<AutosaveInfo>,
    },
    /// Whether an announcement was queued.
    Announce {
        /// `false` when there was nothing to repeat, or the app core is closing.
        queued: bool,
    },
    /// A stream source, described for the consent prompt.
    StreamOffer(StreamOfferInfo),
    /// The open streams.
    Streams {
        /// In the order they were opened.
        streams: Vec<StreamInfo>,
    },
    /// What a stream's rows hold.
    StreamFields(StreamFieldsInfo),
    /// The profiles.
    Profiles {
        /// Presets first, then the user's by ID, then the project's.
        profiles: Vec<ProfileInfo>,
        /// Warnings from the last import or activation.
        warnings: Vec<DiagnosticInfo>,
    },
    /// One profile.
    Profile {
        /// Its ID.
        id: String,
        /// The profile.
        profile: crate::profile::Profile,
    },
    /// The effective settings.
    Effective {
        /// Each setting with its value and layer.
        settings: Vec<crate::profile::EffectiveSetting>,
    },
    /// A chart dataset's corrections.
    Corrections(CorrectionsState),
    /// What a correction file would do, or did.
    CorrectionsImport(ImportPreview),
    /// What a search in the data table found.
    TableMatch {
        /// The cell to go to; `None` when none matches.
        found: Option<FoundCell>,
        /// How many cells match.
        matches: u64,
    },
    /// What each scale costs in a track's pitch range (C04-T09).
    MusicScales {
        /// The lowest pitch of the range, in Hz.
        low_hz: f64,
        /// The highest pitch of the range, in Hz.
        high_hz: f64,
        /// The modes of RFC-0004 §7 on the tonic that was asked for, in the table's order; a
        /// name is the mode's, such as `major pentatonic`.
        scales: Vec<ScaleInfo>,
        /// The scale that the spec has, by its whole name; `null` without one.
        current: Option<ScaleInfo>,
    },
    /// Whether an instrument was played (C04-T09).
    InstrumentPreview {
        /// Whether it sounds.
        played: bool,
        /// Why it does not.
        reason: Option<PreviewRefusal>,
        /// What is different from what the spec says, such as a `SoundFont` that could not be
        /// read, for which the mallet plays.
        diagnostics: Vec<DiagnosticInfo>,
    },
    /// The outputs to other programs (C04-T09).
    LiveOutputs {
        /// The open ones, at most one of each kind.
        outputs: Vec<LiveOutputInfo>,
        /// The names of the MIDI ports in the system's order, if they were asked for.
        ports: Option<Vec<String>>,
        /// Why they are not there, if they were asked for.
        ports_error: Option<IpcError>,
    },
    /// An output that was described and not opened (C04-T09).
    LiveOutputOffer(LiveOutputOfferInfo),
}

/// The kind of an output to other programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum LiveOutputKind {
    /// A MIDI port of this computer.
    Midi,
    /// OSC over UDP.
    Osc,
}

/// Where an output sends. Shown in the dialog alone: never in an event, an announcement, a
/// log, a project or the settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[non_exhaustive]
pub enum LiveOutputTarget {
    /// A MIDI port of the list that `live_outputs` gave.
    Midi {
        /// Its place in the list, from 0.
        port: u32,
        /// Its name there. A port that has another name by now is not opened.
        name: String,
    },
    /// An OSC receiver.
    Osc {
        /// An IP address and a port, such as `127.0.0.1:57120`, or `localhost:57120`.
        address: String,
    },
}

impl LiveOutputTarget {
    /// The kind of the output.
    #[must_use]
    pub const fn kind(&self) -> LiveOutputKind {
        match self {
            Self::Midi { .. } => LiveOutputKind::Midi,
            Self::Osc { .. } => LiveOutputKind::Osc,
        }
    }
}

/// An output to other programs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LiveOutputInfo {
    /// Where it sends.
    pub target: LiveOutputTarget,
    /// Whether that is another computer, so that the question says "over the network".
    pub network: bool,
}

/// An output described for the question, before anything is opened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LiveOutputOfferInfo {
    /// The one-time token for `live_output_open`.
    pub token: u64,
    /// Where it would send, as it was understood.
    pub target: LiveOutputTarget,
    /// Whether that is another computer.
    pub network: bool,
}

/// Why an output closed without `live_output_close`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum LiveOutputEnd {
    /// It broke off, such as a device that was unplugged.
    Failed,
    /// The Score has more notes at once than MIDI can play (`SNR-ENG-520`).
    TooManyNotes,
    /// The data is not the data that was open when the person agreed: another project, or for
    /// an address on the network also a Score of other data, or its data was closed.
    OtherData,
}

/// What a scale costs in one pitch range (SDR-10).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ScaleInfo {
    /// The scale's name.
    pub name: String,
    /// How many different pitches are left. With 0 no pitch of the scale lies in the range,
    /// and the pitches stay as they are.
    pub pitches: u32,
    /// The largest shift of a pitch, in cents.
    pub largest_shift_cents: f64,
    /// Values closer together than this part of the range (0 to 1) can get the same pitch.
    /// `null` when the mapping is not even, so that no one number holds for all of it.
    pub same_within: Option<f64>,
}

/// Why an instrument was not played.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PreviewRefusal {
    /// Something plays already.
    Playing,
    /// A live stream is listened to.
    Live,
    /// Sonification is off.
    SonificationOff,
    /// No output could be opened.
    NoOutput,
}

/// A chart dataset's corrections (C02-T06, RFC-0005).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CorrectionsState {
    /// The dataset's ID.
    pub dataset: String,
    /// The correction document, as a correction file holds it (RFC-0005 §2).
    pub text: String,
    /// The number of edits.
    pub edits: usize,
    /// The IDs of edits that did not apply to the current extraction (`SNR-ENG-386`).
    pub not_applied: Vec<String>,
    /// Whether corrections can change: the chart's file is open. A reopened project keeps
    /// them read-only until the chart is opened again.
    pub editable: bool,
    /// The undo token of the edit just made, if any.
    pub undo_token: Option<u64>,
    /// The dataset after the corrections.
    pub summary: DatasetSummary,
}

/// What importing a correction file does (RFC-0005 §11).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ImportPreview {
    /// The dataset's ID.
    pub dataset: String,
    /// The file's edits that apply, by their IDs in the file.
    pub applies: Vec<String>,
    /// The file's edits whose points the session already changed: listed, never applied.
    pub conflicts: Vec<String>,
    /// The file's edits the session already has: skipped.
    pub duplicates: Vec<String>,
    /// Whether the file's calibration differs from the session's (it is not taken).
    pub calibration_differs: bool,
    /// Whether the edits were applied (`confirm`).
    pub applied: bool,
    /// The corrections after the import, when applied.
    pub state: Option<CorrectionsState>,
}

/// A command that could not run (ADR-0017 §3, 12 §1). Spec and data problems are not
/// errors: they come back as diagnostics in a [`CompileReport`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("{code}: {message}")]
pub struct IpcError {
    /// The stable code, such as `SNR-APP-002`.
    pub code: String,
    /// The cause, in one or two sentences.
    pub message: String,
    /// How to fix it, if there is a known way.
    pub hint: Option<String>,
    /// A JSON pointer into the spec, when the error concerns one.
    pub pointer: Option<String>,
}

impl IpcError {
    /// An error with a registered code, its help as the hint.
    #[must_use]
    pub fn new(code: &CodeInfo, message: impl Into<String>) -> Self {
        Self {
            code: code.code.to_owned(),
            message: message.into(),
            hint: Some(code.help.to_owned()),
            pointer: None,
        }
    }

    /// An error from a diagnostic, such as a data layer failure.
    #[must_use]
    pub fn from_diagnostic(diagnostic: &Diagnostic) -> Self {
        Self {
            code: diagnostic.code.as_str().to_owned(),
            message: diagnostic.message.clone(),
            hint: None,
            pointer: diagnostic
                .location
                .as_ref()
                .map(|pointer| pointer.as_str().to_owned()),
        }
    }
}

/// One notice about the settings, as in the `settings_notice` event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SettingsNoticeInfo {
    /// The code and the message in English, for a log.
    pub error: IpcError,
    /// What happened, for the UI's own sentence.
    pub notice: SettingsNotice,
}

/// What happened to the settings (ADR-0017 "Settings notices"). The UI has a sentence for
/// each in `ui.ftl`; the code alone cannot choose it. `keptAs` is a file name, never a path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[non_exhaustive]
pub enum SettingsNotice {
    /// The settings file was damaged, and the last good copy is in use.
    Restored {
        /// Whether a copy of the damaged file was kept. If not, it was not replaced.
        kept: bool,
        /// The name of that copy, in the settings folder.
        kept_as: Option<String>,
    },
    /// The settings file could not be used and there is no good copy, so the defaults are
    /// in use.
    Reset {
        /// Whether a copy of the old file was kept. If not, it was not replaced.
        kept: bool,
        /// The name of that copy, in the settings folder.
        kept_as: Option<String>,
    },
    /// The settings file is from a newer version. It is left alone, and the defaults are in
    /// use.
    Newer,
    /// The settings file could not be read, such as one another program has locked. It is
    /// left alone, and the defaults are in use for this session.
    Unreadable,
    /// Commands lost their own keys, because the keys are reserved (keyboard §13 rule 6).
    KeysRefused {
        /// Where the keys were set.
        source: KeySource,
        /// The commands' IDs.
        commands: Vec<String>,
    },
    /// A project's profile sets keys, which are never applied (keyboard §13).
    ProjectKeys,
    /// A project, or the settings and the profile, turn speech, sonification and braille all
    /// off, so speech stays on (`SNR-APP-094`).
    SpeechKept {
        /// Whether it is the project that does so, not the user's own settings.
        project: bool,
    },
    /// The settings could not be written. Changes last until the app closes.
    NotSaved,
}

impl SettingsNotice {
    /// Whether it says that changes to the settings last only until the app closes.
    pub(crate) fn unsaved(&self) -> bool {
        match self {
            Self::Restored { kept, .. } | Self::Reset { kept, .. } => !kept,
            Self::Newer | Self::Unreadable | Self::NotSaved => true,
            Self::KeysRefused { .. } | Self::ProjectKeys | Self::SpeechKept { .. } => false,
        }
    }
}

/// Where refused keys were set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum KeySource {
    /// The user's settings; the keys were removed from them.
    Settings,
    /// The active profile; its file is as it was.
    Profile,
}

/// An event pushed to the UI on one of the channels of ADR-0017 §4.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "event",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[non_exhaustive]
pub enum Event {
    /// A transport clock anchor: on every change and every 2 s while playing (06 §9).
    Clock(ClockAnchor),
    /// A job made progress (at most 10 per second per job).
    JobProgress {
        /// The job's ID.
        id: u64,
        /// Done so far, 0 to 1.
        progress: f32,
    },
    /// A job finished, failed or was cancelled.
    JobDone(JobInfo),
    /// Playback reached the end of the Score and stopped.
    PlaybackFinished {
        /// The Score's duration in seconds.
        duration_s: f64,
    },
    /// Playback moved to another device and is paused (HS-05). The UI announces it.
    DeviceChanged {
        /// The new device's name.
        device: String,
    },
    /// The audio device failed; playback is paused.
    AudioFailed {
        /// What happened.
        error: IpcError,
    },
    /// A notice about the settings, such as a recovery from a damaged file. Sent only after
    /// the first `settings_notices`; earlier ones are in its reply.
    SettingsNotice {
        /// The code and the message in English, for a log.
        error: IpcError,
        /// What happened, for the UI's own sentence.
        notice: SettingsNotice,
    },
    /// Text for the announcer (08 §4), in the order it may be spoken.
    Announcement(AnnouncementInfo),
    /// A live window did not compile (`SNR-APP-074`); playback goes on with the last one
    /// that did. Sent once per distinct problem. Also a warning about the spec when listening
    /// starts, sent once: that it has no window (`SNR-SPEC-049`). While it plays, also that
    /// many values are outside the range that is heard (`SNR-APP-103`, once for each end) and
    /// that some were not played (`SNR-APP-104`, once): the app core says these two itself.
    LiveNotice {
        /// What happened.
        error: IpcError,
    },
    /// The one cursor moved, or the data under it changed (B04-T06, ADR-0017 "Cursor").
    Cursor(CursorState),
    /// A chart dataset's corrections changed, by an edit, an undo or redo, or an import:
    /// views of its points read them again (C02-T11).
    CorrectionsChanged {
        /// The dataset's ID.
        dataset: String,
    },
    /// Files were dropped on the window (C01-T13). The host sends it on the existing
    /// subscription, so the UI needs no event permission; the UI opens the first with
    /// `dataset_open` and shows and says file names only, never these paths.
    FilesDropped {
        /// The dropped files' paths, in the order the OS gave them.
        paths: Vec<String>,
    },
    /// The project differs from the last one sent: another project, a change, a save (ADR-0017
    /// "Project state, saving and closing"). Compared after each command, never on the audio
    /// path.
    ProjectChanged {
        /// The project now.
        project: ProjectSummary,
    },
    /// The user asked to close the window. The host sends it and keeps the window open: the
    /// UI answers with the host's `close_window`, at once that it has the request and later
    /// that the window may close.
    CloseRequested,
    /// An output to other programs closed by itself (C04-T09). The app core says it. Where it
    /// sent to is not in here.
    LiveOutputClosed {
        /// Which one.
        kind: LiveOutputKind,
        /// Why.
        reason: LiveOutputEnd,
        /// The reason with its code.
        error: IpcError,
    },
}

impl Event {
    /// The channel that carries the event.
    #[must_use]
    pub fn channel(&self) -> Channel {
        match self {
            Self::Clock(_) => Channel::Clock,
            Self::JobProgress { .. } | Self::JobDone(_) => Channel::Jobs,
            Self::PlaybackFinished { .. }
            | Self::DeviceChanged { .. }
            | Self::AudioFailed { .. }
            | Self::SettingsNotice { .. }
            | Self::LiveNotice { .. }
            | Self::CorrectionsChanged { .. }
            | Self::FilesDropped { .. }
            | Self::ProjectChanged { .. }
            | Self::CloseRequested
            | Self::LiveOutputClosed { .. } => Channel::App,
            Self::Announcement(_) => Channel::Announcements,
            Self::Cursor(_) => Channel::Cursor,
        }
    }
}

/// The event channels of ADR-0017 §4.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Channel {
    /// Transport clock anchors.
    Clock,
    /// Job progress and results.
    Jobs,
    /// Diagnostics outside a reply.
    Diagnostics,
    /// Text for the announcer (B03).
    Announcements,
    /// Rare app-wide notices.
    App,
    /// Binary meter frames (B01-T04).
    Meters,
    /// The one cursor (B04-T06).
    Cursor,
}

/// An announcement, sequenced with sonification (B03-T07). The host sends `speech` to the
/// screen reader unless SONARITHM already spoke it (`selfVoiced`), and shows `display`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent wire flags of one announcement: urgency, interruption, who spoke it, muted"
)]
pub struct AnnouncementInfo {
    /// Its order.
    pub seq: u64,
    /// The text to speak, with spoken unit names.
    pub speech: String,
    /// The text to show and to send to braille, with unit symbols.
    pub display: String,
    /// Its class (keyboard §9.1).
    pub class: AnnouncementClass,
    /// Errors, device loss and alarms only (08 §4); everything else is polite.
    pub assertive: bool,
    /// It cuts off speech in progress (navigation, responses, earcon text).
    pub interrupt: bool,
    /// SONARITHM spoke it through self-voicing: show it, but do not send it to the
    /// screen reader.
    pub self_voiced: bool,
    /// The navigation node it describes, if any.
    pub node: Option<u32>,
    /// Show and log it, but do not speak it: speech is off (B03-T09), it repeats an alarm
    /// that is still on, or its stream's notices are hidden (keyboard §9.1). Errors and an
    /// alarm's first announcement are never muted (INFER, OD-30).
    pub muted: bool,
    /// The [`Request::Announce`] ticket of a text the UI composed: the UI says it now, and has
    /// it in its history already. `None` for the app core's own announcements.
    pub ticket: Option<u32>,
}

/// What a text of the UI is (ADR-0017 "Announcements from the UI"; keyboard §9.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum TextKind {
    /// A result. Said over the ducked sound while data plays.
    Message,
    /// A text that would disturb listening, such as a step of the tutorial. It waits until
    /// nothing sounds.
    AfterSound,
    /// What the next key makes stale: only the newest is said. It never pauses playback, and
    /// "repeat" does not repeat it.
    Passing,
    /// The answer to a key that cannot do anything now: polite, at once, never muted.
    Refusal,
    /// Something failed or is missing: polite, at once, never muted.
    Failure,
    /// An error that interrupts: assertive, at once, never muted.
    Alert,
}

/// Why a linked dataset could not be verified against its project (RFC-0008 §6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum RelinkReason {
    /// The project was saved before RFC-0008 and records nothing to verify the file with.
    OlderBuild,
    /// The file's size or SHA-256 no longer matches the recorded ones.
    Changed,
    /// The file matches its recorded size and SHA-256, but this version reads another table
    /// from it (RFC-0008 §13).
    ReadDifferently,
    /// The file matches its recorded size and SHA-256 and gives the same table: it was only
    /// unavailable when the project was opened, such as a file that was missing (RFC-0008
    /// §14).
    Unchanged,
}

/// Where a cursor move came from (B04-T06, ADR-0017 "Cursor"). It decides what is spoken:
/// a move from the table is not announced, because the screen reader already reads the
/// focused row (INFER, OD-30); plot and explorer moves are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum CursorOrigin {
    /// The data table's focused row.
    Table,
    /// A click or a key on the plot.
    Plot,
    /// The chart explorer's movement verbs (B03-T09).
    Nav,
    /// A braille display's routing key on the sparkline (B03-T10, keyboard §14). Treated
    /// like the table: nothing is announced, because the display and the screen reader
    /// already show the field (INFER, OD-30).
    Braille,
}

/// What the braille field shows (B03-T10, keyboard §10; A11Y-21).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum BrailleMode {
    /// The cursor's value, unit, x and position.
    #[default]
    Review,
    /// One 8-dot cell per point of the cursor's segment (Shift+B).
    Sparkline,
}

/// The braille line for the cursor (B03-T10; keyboard §10, §14). The UI shows `text` in a
/// read-only text field with the caret at `caret`; a routing-key press there sends
/// `braille_route` with the caret's cell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct BrailleState {
    /// Review line or sparkline.
    pub mode: BrailleMode,
    /// The line: symbol-form text, or 8-dot braille cells (U+2800 to U+28FF).
    pub text: String,
    /// The caret's cell: the cursor's point in a sparkline, 0 in review mode.
    pub caret: u32,
    /// The display's cell count from the settings; `None` when the line is not fitted and
    /// the screen reader pans it.
    pub cells: Option<u16>,
}

/// A level of the cursor's path, which the UI names through its own catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum PathLevel {
    /// The dataset.
    Dataset,
    /// A series (a data track).
    Series,
    /// A segment of a series.
    Segment,
    /// A point.
    Point,
    /// The axes group (B03-T09).
    Axes,
    /// One axis.
    Axis,
    /// The insights group.
    Insights,
    /// A group of insights of one kind.
    InsightGroup,
    /// One insight.
    Insight,
    /// The filters group.
    Filters,
    /// The filter of one series.
    Filter,
}

/// One step of the cursor's path, from the dataset down (the breadcrumb).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CursorPathItem {
    /// The level.
    pub level: PathLevel,
    /// A data name, shown as it is: the dataset's file name, a series' track or field, a
    /// segment's span or a point's x. Dates and instants are worded as in announcements.
    pub label: String,
}

/// The one cursor (B04-T06; ADR-0017 "Cursor"): Rust's, the only one (A11Y-10). The table,
/// the plot, the breadcrumb and the readout show it, and the chart explorer's movement
/// verbs (B03-T09) read and move this same cursor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CursorState {
    /// Its order: higher is newer.
    pub seq: u64,
    /// The dataset's ID; `None` when there is no cursor.
    pub dataset: Option<String>,
    /// The zero-based row.
    pub row: Option<u64>,
    /// The point's x value when the row is a point of the compiled Score.
    pub x: Option<f64>,
    /// The cursor's navigation node: the row's point, or, after an explorer move, any
    /// node (a series, a segment, an axis, an insight, a filter, ADR-0017 "Navigation").
    pub node: Option<u32>,
    /// From the dataset down to the node; only the dataset without a compiled Score.
    pub path: Vec<CursorPathItem>,
    /// The series the explorer's filters took out of playback and view, in node order.
    /// Exports still render every series: the filter is session state (B03-T09).
    pub excluded: Vec<SeriesRef>,
    /// Where the move came from; `None` when Rust moved it (data changed under it).
    pub origin: Option<CursorOrigin>,
    /// The braille line, when braille output is on and the cursor is on a node (B03-T10).
    pub braille: Option<BrailleState>,
}

/// A series named for the UI: its navigation node and its data name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SeriesRef {
    /// The series' navigation node.
    pub node: u32,
    /// Its track or field name, shown as it is.
    pub label: String,
}

/// A chart explorer verb (B03-T09, ADR-0017 "Navigation"): the AUDAXIS verbs one to one,
/// with their keys in keyboard-and-navigation §4.2.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "verb",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[non_exhaustive]
pub enum NavVerb {
    /// The next node at this level (Right).
    Next,
    /// The previous node at this level (Left).
    Previous,
    /// Forward by 10 % of the nodes at this level (Jump+Right).
    JumpForward,
    /// Back by 10 % (Jump+Left).
    JumpBack,
    /// The first node at this level (Home).
    First,
    /// The last node at this level (End).
    Last,
    /// Into the child at the current x (Down).
    Into,
    /// Out to the parent (Up, Backspace).
    Out,
    /// Enter: a point's full description, a filter's toggle, else Into.
    Activate,
    /// The next series at the same x (`PageDown`).
    NextSeries,
    /// The previous series (`PageUp`).
    PreviousSeries,
    /// The current series' maximum (Jump+Up).
    Maximum,
    /// The current series' minimum (Jump+Down).
    Minimum,
    /// The next insight of the series (N).
    NextInsight,
    /// The previous insight (Shift+N).
    PreviousInsight,
    /// A landmark (X, Y, I, F, D).
    Landmark {
        /// Which.
        landmark: NavLandmark,
    },
    /// The point nearest an x value (G).
    GoTo {
        /// The x value.
        x: NavX,
    },
    /// The next point equal to or crossing a value (Primary+F in the explorer).
    FindValue {
        /// The value.
        value: f64,
    },
}

/// What [`Request::ModalityToggle`] flips (keyboard §5.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum ToggleTarget {
    /// Speech and text announcements (T).
    Speech,
    /// Sonification: point cues and playback (S).
    Sonification,
    /// Braille output (B).
    Braille,
    /// The visual highlight (V).
    Visual,
    /// Terse or verbose announcements (Shift+T).
    Verbosity,
}

/// A question of the query menu (keyboard-and-navigation §7; the B03 subset).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "query",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[non_exhaustive]
pub enum NavQuery {
    /// The series' name, points and range.
    Summary,
    /// Its smallest value and where it is.
    Minimum,
    /// Its largest value and where it is.
    Maximum,
    /// Its range and span.
    Range,
    /// The value at the point nearest an x.
    ValueAt {
        /// The x value.
        x: NavX,
    },
    /// The mean of the series' values (C05-T06).
    Mean,
    /// Their median, citing the middle row or rows.
    Median,
    /// Their mode: discrete fields only; continuous values have none worth stating.
    Mode,
    /// Their sample standard deviation.
    StandardDeviation,
    /// Their sum.
    Sum,
    /// How many values there are, and how many are missing.
    Count,
}

/// A landmark of [`NavVerb::Landmark`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum NavLandmark {
    /// The x axis (X).
    XAxis,
    /// The first value axis (Y).
    YAxis,
    /// The insights group (I).
    Insights,
    /// The filters group (F).
    Filters,
    /// The dataset root (D).
    Dataset,
}

/// Where [`NavVerb::GoTo`] goes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum NavX {
    /// A number, a date (days since 1970-01-01) or an instant (seconds since the epoch).
    Number(f64),
    /// A category label, compared without case.
    Category(String),
}

/// What kind of thing a verb did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum NavOutcome {
    /// The cursor moved.
    Moved,
    /// The cursor stayed: the move would leave the structure.
    Boundary,
    /// The cursor stayed: the verb does not apply here.
    Invalid,
    /// Enter on a point: its full description was spoken; the cursor stayed.
    Describe,
    /// Enter on a filter: its series is now in or out of playback and view.
    Toggled,
}

/// The result of `nav_move` (B03-T09; 09 §3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct NavResult {
    /// The cursor after the verb, as the `cursor` event sent with it.
    pub cursor: CursorState,
    /// What the verb did.
    pub outcome: NavOutcome,
    /// For a boundary: `first`, `last`, `top` or `bottom` (keyboard §11).
    pub edge: Option<String>,
    /// For an invalid verb, why, such as `noInsights` or `notHere`.
    pub reason: Option<String>,
    /// For a toggle: whether the series is now included.
    pub included: Option<bool>,
    /// The earcon of the outcome, such as `E-BOUNDARY` (A11Y-08).
    pub earcon: Option<String>,
    /// The x span to highlight: the node's, when it has one.
    pub highlight: Option<NavSpan>,
    /// Whether the move played the point's cue (A11Y-10, A11Y-20): a move onto a point with
    /// sonification on, while playback is not playing (the transport drops the cue then,
    /// keyboard §9.2 item 3) and an output could open. `false` otherwise.
    pub cue: bool,
    /// Whether the outcome was announced (on the `announcements` channel, never here).
    pub announced: bool,
}

/// An x span, inclusive.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct NavSpan {
    /// The first x.
    pub start: f64,
    /// The last x.
    pub end: f64,
}

/// A stream source described for the consent prompt; nothing is open yet. Files are named
/// alone, never with their folders (ADR-0017 §7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StreamOfferInfo {
    /// The one-time token for `stream_connect`.
    pub token: u64,
    /// The transport: `websocket`, `osc`, `serial`, `mqtt` or `tail`.
    pub transport: String,
    /// What it connects to: a URL, a port, or a file name.
    pub target: String,
    /// The MQTT topic, if any.
    pub topic: Option<String>,
    /// The host a file to follow is read from over the network (`\\host\share\…`), so
    /// the prompt can say that host will be contacted; `null` for a local file and for
    /// the other transports, whose target says where they connect. Read from the path's
    /// text alone (B06-T06 review; additive, approved by the coordinator on 2026-11-28).
    pub host: Option<String>,
}

/// A profile in the list (ADR-0020).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ProfileInfo {
    /// Its ID: `preset:…`, a user profile's, or `project`.
    pub id: String,
    /// Its name.
    pub name: String,
    /// A built-in preset: read-only, and a proposal until co-design (B07).
    pub preset: bool,
    /// Whether it is the active profile.
    pub active: bool,
}

/// An open stream (A11Y-16).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StreamInfo {
    /// The stream's ID, such as `s1`.
    pub id: String,
    /// The transport.
    pub transport: String,
    /// What it connects to: a URL without its user name, password and query, a port, or a
    /// file name. It is shown, spoken and saved with a project, and a query can hold a
    /// token (AGENTS rule 9; since 2026-12-26 for the query). The consent prompt's offer
    /// still shows the query: there the user checks what will be opened.
    pub target: String,
    /// The MQTT topic, if any: two streams of one broker differ only by it. Added in
    /// protocol 1, as `playable` and `quiet` (additive, approved by the coordinator on
    /// 2026-12-26).
    pub topic: Option<String>,
    /// The connection.
    pub connection: StreamConnection,
    /// Whether its notices are spoken, waiting or logged only.
    pub notices: StreamNotices,
    /// Messages received.
    pub received: u64,
    /// Messages dropped because they did not fit the schema, and lines that could not be
    /// read.
    pub invalid: u64,
    /// Rows kept although something in them did not fit a followed file's columns: a value
    /// is missing, a short row was filled up or extra fields were left out. Added in
    /// protocol 1 (additive, approved by the coordinator on 2026-12-26).
    pub repaired: u64,
    /// Whether the session's spec plays this stream, so `live_start` can start with no
    /// setup: its source is a stream with this transport, target and topic, and its pace
    /// has a fixed place for new rows.
    pub playable: bool,
    /// Whether it is connected but no row has come for a while: three times the usual gap
    /// between its rows, from 10 seconds to 5 minutes (a proposal), or 10 seconds while that
    /// gap is not known. Never while it is paused or its connection is
    /// lost: `connection` says that.
    pub quiet: bool,
}

/// What a stream's rows hold (`stream_fields`), from the rows kept now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StreamFieldsInfo {
    /// The stream's ID.
    pub id: String,
    /// The rows kept now; 0 until the first one has come.
    pub rows: u64,
    /// How many rows come each second, over the time they have been coming; `None` until
    /// that can be measured. The spec's pace follows it for a stream without a time field.
    pub rows_per_s: Option<f64>,
    /// The fields, in the order of the stream's columns; empty until the first row.
    pub fields: Vec<StreamFieldInfo>,
    /// What the setup starts with. `None` when no field has numbers, and until rows have
    /// come long enough to tell how fast and which field is the time: about 2 seconds, at
    /// most 10 after the first row. A setup that fills its fields once waits for it. When the
    /// session's spec plays this stream already, it is what that spec plays, in the range of
    /// what has come; not for a spec the setup cannot show, such as one with two tracks.
    pub suggested: Option<LiveSound>,
}

/// A field of a stream's rows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StreamFieldInfo {
    /// Its name.
    pub name: String,
    /// What it holds. Only numbers can be heard.
    pub kind: StreamFieldKind,
    /// Its smallest and largest finite value so far; `None` for a field without one.
    pub range: Option<[f64; 2]>,
    /// The lowest and highest value to start with when this field is heard: `range` without
    /// lone values far from all others, with some room while few seconds of rows have come,
    /// rounded outwards, and never empty (F-311, F-312). `None` when `range` is.
    pub domain: Option<[f64; 2]>,
    /// Whether it can be the time: numbers in seconds that only rise, about one for each
    /// second in which rows come. Milliseconds and dates as text cannot: the spec's
    /// `window` reads numbers as seconds.
    pub time: bool,
}

/// What a field of a stream holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum StreamFieldKind {
    /// Numbers.
    Number,
    /// Text, dates written as text among it.
    Text,
    /// True or false.
    Boolean,
}

/// What to hear of a stream (`spec_live`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LiveSound {
    /// The field to hear, as pitch.
    pub y: String,
    /// The field with the time in seconds; `None` plays the rows as they arrive, at the
    /// rate they have been coming.
    pub time: Option<String>,
    /// The lowest and highest value, as numbers. It is always written into the spec, so a
    /// value keeps its pitch from one window to the next. Values outside sound at the
    /// nearest end.
    pub domain: [f64; 2],
    /// Whether unusual values also chime (the `outliers` detector).
    pub events: bool,
    /// How the value is heard: single notes or one continuous sound (SDR-38). Omitted, the
    /// app core chooses it. A suggestion always has it. Added in protocol 1 (additive,
    /// approved by the coordinator on 2026-12-27).
    #[serde(default)]
    pub mark: Option<LiveMark>,
}

/// How a value of a stream is heard (`LiveSound`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LiveMark {
    /// A single note for each row (the `tone` mark).
    Tone,
    /// One continuous sound, whose pitch slides from row to row (the `glide` mark).
    Glide,
}

/// Where a stream's connection is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum StreamConnection {
    /// Opening for the first time.
    Connecting,
    /// Receiving.
    Connected,
    /// Connected, discarding data until resumed.
    Paused,
    /// Lost; trying again.
    Reconnecting,
    /// Stopped.
    Stopped,
}

/// What happens to a stream's notices (A11Y-16).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum StreamNotices {
    /// Spoken, at most one every 5 s, summed up.
    Active,
    /// Waiting until the stream resumes; stale ones are dropped.
    Paused,
    /// Logged only.
    Hidden,
}

/// The class of an announcement (keyboard §9.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum AnnouncementClass {
    /// A cursor move.
    Navigation,
    /// The answer to a command: where am I, repeat, the value on pause.
    Response,
    /// A status change or an error.
    Status,
    /// A stream notice.
    Stream,
    /// The text of an earcon.
    EarconText,
}

/// An open dataset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DatasetSummary {
    /// The session's ID for it, such as `d1`; specs name it as a `dataset` source.
    pub id: String,
    /// The file name, without directories (P8).
    pub name: String,
    /// The number of rows in its first table.
    pub rows: u64,
    /// Its fields, in column order.
    pub fields: Vec<FieldSummary>,
    /// What the reader inferred or changed, as diagnostics.
    pub diagnostics: Vec<DiagnosticInfo>,
    /// For a chart, in the reply that opens it: the spec that plays it through its
    /// chart-type template, reading this dataset by its ID (as Quick spec does), never a
    /// path (rule 9). The UI applies it with `spec_set`, one undoable step (C01-T13).
    /// `null` for data, for a chart type with no template, and in every other reply.
    #[serde(default)]
    pub chart_spec: Option<String>,
}

/// A raster calibration as the dialog enters it (C02-T10): the spec's
/// `data.source.calibration` (RFC-0004 §5), with each axis allowed fewer than two anchors
/// while it is being entered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RasterCalibration {
    /// The plot area, in pixels. When absent, `area` says which area is read.
    #[serde(default)]
    pub plot_area: Option<PlotAreaInfo>,
    /// The area read when `plotArea` is absent: the anchors' box by default (#516).
    #[serde(default)]
    pub area: ReadArea,
    /// The horizontal axis.
    pub x: RasterAxis,
    /// The vertical axis.
    pub y: RasterAxis,
}

/// The area of a chart image that is read (C02-T10, #516).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum ReadArea {
    /// The box the anchors span, widened as the extraction widens it: the default, because
    /// a detected plot area can be wrong (an area chart's fill).
    #[default]
    Anchors,
    /// The plot area the axis lines bound, when one was found.
    Detected,
    /// The whole image.
    Image,
}

/// One axis of a [`RasterCalibration`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RasterAxis {
    /// The scale kind.
    pub kind: RasterAxisKind,
    /// The anchors, in the order they were entered.
    pub anchors: Vec<RasterAnchor>,
}

/// A raster axis's scale kind (RFC-0004 §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum RasterAxisKind {
    /// Numbers at equal distances per equal step.
    Linear,
    /// Positive numbers at equal distances per equal ratio.
    Log,
    /// ISO 8601 dates.
    Date,
    /// Labels (the x axis only).
    Category,
}

/// A pixel position and the value it stands for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RasterAnchor {
    /// The pixel position (y down; a pixel's centre is `i + 0.5`).
    pub at: [f64; 2],
    /// A number (linear, log), or the text of a date or label, read by the app core.
    pub value: AnchorText,
}

/// A page of a chart dataset's points, after its corrections (C02-T11).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ChartPointsPage {
    /// The dataset's ID.
    pub dataset: String,
    /// How many points the dataset has.
    pub total: u32,
    /// The first point of this page, in table order.
    pub offset: u32,
    /// The points, in table order.
    pub points: Vec<ChartPointInfo>,
    /// The chart image, for a chart read from a PNG or JPEG, on the first page only:
    /// the overlay draws the points on it.
    pub image: Option<ChartImageInfo>,
    /// Whether the points can be corrected: the chart file is open. A reopened project
    /// keeps them read-only until the chart is opened again.
    pub editable: bool,
}

/// One point of a chart dataset (C02-T11).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ChartPointInfo {
    /// The stable ID an edit names it by (RFC-0005 §4): `Series 2#4`, or `+e7` when added.
    pub id: String,
    /// Its row in the dataset's table, for the shared cursor.
    pub row: u32,
    /// Its series.
    pub series: String,
    /// Its x: a number, or a category label or a date (ISO 8601) as text.
    pub x: AnchorText,
    /// Its value; `null` where the chart has a gap.
    pub y: Option<f64>,
    /// Its provenance class (03 §4): `exact`, `vector`, `cv_estimate`, `user_edited`, ….
    pub provenance: String,
    /// Its confidence, when it has one.
    pub confidence: Option<f32>,
    /// Whether it lies in its series' lowest-confidence stretch: the stretch announcements
    /// name ("lowest confidence around …"; C02-T09, OD-07, a relative rule).
    pub lowest: bool,
    /// Its pixel position on the chart image through the calibration, for a raster chart.
    pub at: Option<[f64; 2]>,
}

/// A raster chart's image for the correction view's overlay (C02-T11).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ChartImageInfo {
    /// A `data:` URL of the image's bytes, its media type from their signature.
    pub image: String,
    /// The width in pixels.
    pub width_px: u32,
    /// The height in pixels.
    pub height_px: u32,
}

/// One correction of a chart point (C02-T11). The app core writes the RFC-0005 edit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "camelCase")]
#[non_exhaustive]
pub enum PointEdit {
    /// Gives a point a new value.
    Move {
        /// The point's stable ID.
        point: String,
        /// The value the user saw; the edit is refused (`SNR-APP-098`) when the point's
        /// value is no longer that. `null` for a gap.
        was: Option<f64>,
        /// Its new value.
        y: f64,
    },
    /// Adds a point to a series.
    Add {
        /// The series.
        series: String,
        /// Its x: a number, or a label or date as text.
        x: AnchorText,
        /// Its value.
        y: f64,
    },
    /// Removes a point.
    Delete {
        /// The point's stable ID.
        point: String,
        /// The value the user saw, as for `move`.
        was: Option<f64>,
    },
}

/// An anchor's value: a number, or text the app core reads (a date, a label).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[non_exhaustive]
pub enum AnchorText {
    /// A number.
    Number(f64),
    /// A date (ISO 8601 and the forms tick labels use) or a label.
    Text(String),
}

/// A rectangle in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PlotAreaInfo {
    /// The corner with the smaller coordinates.
    pub min: [f64; 2],
    /// The corner with the larger coordinates.
    pub max: [f64; 2],
}

/// How well one axis's anchors fit (C02-T10).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AxisFitInfo {
    /// The anchors fitted.
    pub anchors: u32,
    /// The anchors' root-mean-square distance from the fit, as a share of their span.
    pub residual: f64,
    /// The confidence values read through the axis get.
    pub confidence: f64,
}

/// Each axis's value at every pixel along it, once the axis fits (C02-T10).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AxisValues {
    /// The x axis's values at each pixel column; `null` while it does not fit, or when the
    /// image is over 10 000 pixels wide.
    pub x: Option<AxisTable>,
    /// The y axis's values at each pixel row; `null` likewise.
    pub y: Option<AxisTable>,
}

/// The fit keys whose per-pixel values a calibration dialog holds (C02-T10).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct FitKeys {
    /// The x axis's fit key, if the dialog holds its values.
    #[serde(default)]
    pub x: Option<String>,
    /// The y axis's fit key.
    #[serde(default)]
    pub y: Option<String>,
}

/// One fitted axis's values at every pixel along it (C02-T10).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AxisTable {
    /// The fit's key: the same while the axis's scale and anchors are the same.
    pub fit: String,
    /// The values, numbers or dates (ISO 8601) or labels; `null` when the dialog said it
    /// holds this fit (`have`).
    pub values: Option<Vec<AnchorText>>,
}

/// The values at a pixel, each once its axis fits (C02-T10).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ValueAt {
    /// The x value: a number, or a date (ISO 8601) or label as text.
    pub x: Option<AnchorText>,
    /// The y value.
    pub y: Option<AnchorText>,
}

/// A function opened as a dataset (C03-T08).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct FunctionInfo {
    /// The expression in its canonical form.
    pub canonical: String,
    /// One sentence to read: the expression, the domain and how many of each feature.
    pub summary: String,
    /// The same to announce: what was found first, then the function, a long expression
    /// shortened and called so.
    pub spoken: String,
    /// Its critical points and spans in increasing `x`: the text equivalent of its cues
    /// (A11Y-24, A11Y-28).
    pub critical_points: Vec<CriticalPointInfo>,
}

/// One critical point or span of a function (C03-T08).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CriticalPointInfo {
    /// CURVASONA's stable label: `zero`, `local maximum`, `vertical asymptote`, …
    pub kind: String,
    /// Where it is, or where its span starts.
    pub x: f64,
    /// Where its span ends, for spans.
    pub end: Option<f64>,
    /// Its value, where it has one.
    pub y: Option<f64>,
    /// The dataset row its insight covers first: `cursor_set` goes there.
    pub row: Option<u64>,
    /// The entry as text, such as `local maximum at x = 1.5708, y = 1`.
    pub text: String,
}

/// One field of a dataset, with its inferred semantics (03 §3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct FieldSummary {
    /// The field name.
    pub name: String,
    /// The Arrow data type, such as `Float64`.
    pub data_type: String,
    /// The field type: `quantitative`, `temporal`, `ordinal` or `nominal`.
    pub field_type: Option<String>,
    /// The role, such as `x` or `y`.
    pub role: Option<String>,
    /// The unit, as written.
    pub unit: Option<String>,
    /// The concept, such as `temperature`.
    pub concept: Option<String>,
}

/// A diagnostic for the UI (05 §7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DiagnosticInfo {
    /// `error`, `warning` or `info`.
    pub severity: String,
    /// The stable code.
    pub code: String,
    /// The design rules involved.
    pub rules: Vec<String>,
    /// The cause and the fix.
    pub message: String,
    /// A JSON pointer into the spec.
    pub pointer: Option<String>,
}

impl From<&Diagnostic> for DiagnosticInfo {
    fn from(diagnostic: &Diagnostic) -> Self {
        let severity = match diagnostic.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        };
        Self {
            severity: severity.to_owned(),
            code: diagnostic.code.as_str().to_owned(),
            rules: diagnostic.rules.iter().map(ToString::to_string).collect(),
            message: diagnostic.message.clone(),
            pointer: diagnostic
                .location
                .as_ref()
                .map(|pointer| pointer.as_str().to_owned()),
        }
    }
}

/// One edit of the spec with its name (C05-T11). A host sends `patch` with `spec_apply` when
/// a person says so; it tests what it changes, so a spec edited there since refuses it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SpecEditInfo {
    /// What will be true afterwards, in the user's language.
    pub label: String,
    /// The edit.
    pub patch: Vec<crate::patch::PatchOp>,
}

/// A finding of the perceptual lint (C05-T11, ADR-0017 "Checks").
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct FindingInfo {
    /// The finding, with its rules.
    pub diagnostic: DiagnosticInfo,
    /// Whether there is an edit to try: `lint_fixes` says whether it settles the finding.
    pub fixable: bool,
    /// The rule that `lint.suppress` names to turn the finding off, one of those it cites;
    /// `null` for a note of another engine, an error, and a rule that is off already.
    pub rule: Option<String>,
    /// Where the value comes from when it is not the spec's but a profile's, so there is
    /// nothing in the spec to fix (ADR-0020).
    pub note: Option<String>,
}

/// The fix of a finding (C05-T11): compiled with it, the finding is gone and no other has
/// come.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct FixInfo {
    /// The finding's place in the list of `lint_list` with the same generation, from 0.
    pub finding: u32,
    /// The edit.
    pub edit: SpecEditInfo,
}

/// A mapping suggestion in words (C05-T11, FR-132).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SuggestionInfo {
    /// What it would do.
    pub title: String,
    /// Why, one sentence each, with the rule IDs.
    pub reasons: Vec<String>,
    /// The design rules it rests on.
    pub rules: Vec<String>,
    /// Whether one of them is an inference that no study with listeners has tested.
    pub experimental: bool,
    /// The ways to follow it, none of them the default.
    pub options: Vec<SpecEditInfo>,
}

/// An insight in words (C05-T11, A11Y-24).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct InsightInfo {
    /// The detector, such as `extrema`.
    pub kind: String,
    /// The series it is in, shown as it is; `null` when it is about no point of one.
    pub series: Option<String>,
    /// What it is, its value and its place, ending with `qualifier` when there is one.
    pub text: String,
    /// That it rests on estimates, if it does (AGENTS rule 7).
    pub qualifier: Option<String>,
    /// The open dataset its point is in, for `cursor_set`; `null` for a spec that holds its
    /// own data.
    pub dataset: Option<String>,
    /// The row of its point now; `null` without one, or when the point was deleted since.
    pub row: Option<u64>,
}

/// The session's spec.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SpecState {
    /// The spec text, or `null` before one is set.
    pub text: Option<String>,
    /// The undo token of the edit that produced it, when the request was an edit. `null` when
    /// `spec_set` received the text the spec already had: nothing was recorded.
    pub undo_token: Option<u64>,
}

/// The spec after an applied patch (09 §2.1 `SpecPatchResult`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SpecPatchResult {
    /// The edit's undo token.
    pub undo_token: u64,
    /// The spec text after the patch.
    pub text: String,
    /// The validation diagnostics of the patched spec (an invalid spec is kept, so editing
    /// can pass through invalid states).
    pub diagnostics: Vec<DiagnosticInfo>,
    /// Errors, warnings and infos.
    pub counts: Counts,
}

/// The session's spec as the compiler reads it (B05-T02): what an inspector shows,
/// defaults included, without copying a research default into the UI (AGENTS rule 5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SpecEffective {
    /// The spec with every data-independent default written in, in canonical form, from
    /// the same functions a compile uses (`sonarithm_spec::prepare::effective`). `null`
    /// before a spec is set, or when the session's text is not a spec.
    pub text: Option<String>,
    /// Each value that came from a default: its JSON pointer and the design rules it
    /// implements.
    pub defaults: Vec<DefaultInfo>,
    /// Whether the spec was migrated from an older version in memory. Its pointers then
    /// differ from the session text's, so an inspector shows it without patching it.
    pub migrated: bool,
    /// Why there is no text: the syntax, version or shape diagnostic.
    pub diagnostics: Vec<DiagnosticInfo>,
    /// NUMISONA's concept table, by name, for a concept selector.
    pub concepts: Vec<ConceptInfo>,
    /// The values each channel accepts, from the validator's own table, so an inspector
    /// states a range without copying it.
    pub channels: Vec<ChannelLimitsInfo>,
    /// The instruments a track can name (C04-T09): the library's, then those the spec
    /// defines.
    pub instruments: Vec<InstrumentInfo>,
}

/// An instrument that a track can name (C04-T09).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct InstrumentInfo {
    /// The name the spec writes, such as `mallet`.
    pub name: String,
    /// `library`, or the kind of the spec's own definition, such as `soundfont`.
    pub kind: String,
    /// The design rules behind a library instrument.
    pub rules: Vec<String>,
    /// Whether it is a sound-design proposal that nobody has tested yet.
    pub proposal: bool,
    /// Whether it plays for a track that names none.
    pub default: bool,
}

/// The values one channel accepts (`sonarithm_spec::validate::channel_limits`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ChannelLimitsInfo {
    /// The channel's key, such as `pitch`.
    pub channel: String,
    /// The unit keys a range or value may carry, such as `hz`.
    pub units: Vec<String>,
    /// Whether a plain number is accepted.
    pub plain: bool,
    /// The lowest value in the base unit (Hz, s, dB or plain), if bounded.
    pub min: Option<f64>,
    /// The highest value in the base unit, if bounded.
    pub max: Option<f64>,
    /// Whether `min` itself is excluded.
    pub min_exclusive: bool,
    /// Whether only whole numbers are accepted.
    pub integer: bool,
}

/// A value that came from a default (`SNR-SPEC-080`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DefaultInfo {
    /// Where the default was written, as a JSON pointer.
    pub pointer: String,
    /// The design rules it implements, such as `SDR-08`.
    pub rules: Vec<String>,
}

/// One row of NUMISONA's concept table (SDR-12..14, SDR-41).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ConceptInfo {
    /// The concept's name, such as `temperature`.
    pub id: String,
    /// The table's direction: `positive`, `negative`, `avoid` or `unknown`.
    pub polarity: String,
    /// The polarity `auto` gives the concept: `positive` or `negative`.
    pub auto_polarity: String,
    /// Whether listeners disagree or no study exists, so a compile warns.
    pub flagged: bool,
    /// The design rules the row implements.
    pub rules: Vec<String>,
}

/// The result of a compile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CompileReport {
    /// Whether the spec compiled. When `false`, the previous Score stays loaded. A spec that
    /// plays a stream is `ok` with no `score` until the stream has rows to compile.
    pub ok: bool,
    /// Every diagnostic, applied defaults included.
    pub diagnostics: Vec<DiagnosticInfo>,
    /// Errors, warnings and infos.
    pub counts: Counts,
    /// The Score's facts, when one was produced.
    pub score: Option<ScoreInfo>,
}

/// Diagnostic counts by severity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Counts {
    /// Errors.
    pub errors: u32,
    /// Warnings.
    pub warnings: u32,
    /// Infos (applied defaults).
    pub info: u32,
}

/// Facts about a compiled Score.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ScoreInfo {
    /// The length in seconds.
    pub duration_s: f64,
    /// The mode: `analysis`, `presentation` or `monitoring` (SDR-36).
    pub mode: String,
    /// SHA-256 of the canonical spec.
    pub spec_hash: String,
    /// The canonical Score hash.
    pub score_hash: Option<String>,
    /// One entry per track.
    pub tracks: Vec<TrackInfo>,
    /// The engines that contributed, with their versions.
    pub engines: BTreeMap<String, String>,
}

/// One track of a Score.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TrackInfo {
    /// The track ID.
    pub id: String,
    /// The instrument that plays it.
    pub instrument: String,
    /// Its events.
    pub events: u64,
    /// Notes from estimated data (03 §4).
    pub estimated: u64,
}

/// Whether the transport is playing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PlaybackStatus {
    /// At the start, silent.
    #[default]
    Stopped,
    /// Sounding.
    Playing,
    /// Silent at a position.
    Paused,
}

/// Where a seek may go while playback is live (B06-T06): the band behind the newest data
/// that the transport keeps the playhead in. A seek outside it is moved back to it. While the
/// playhead catches up from further behind, the band starts at the playhead.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LiveBand {
    /// The earliest position, in seconds.
    pub start_s: f64,
    /// The latest position, in seconds.
    pub end_s: f64,
}

/// A loop range in seconds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LoopSpan {
    /// Where the loop starts.
    pub start_s: f64,
    /// Where playback wraps to the start.
    pub end_s: f64,
}

/// Which output the sound leaves the app through (ADR-0016): what can still change it after
/// SONARITHM's limiter. For a diagnosis; the UI does not announce it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum OutputMode {
    /// Windows, RAW mode: the device gets the sound as it was sent.
    Raw,
    /// Windows, normal mode, because the device refused RAW or lost it at once: sound
    /// enhancements of the computer can make it louder, depending on the pitch (F-032).
    Normal,
    /// The cross-platform library: the usual output on macOS and Linux. On Windows the last
    /// resort, with the same enhancements as `normal`.
    Cpal,
    /// A device without sound, for tests.
    Silent,
}

impl OutputMode {
    /// The mode of an open stream. The app never opens a device exclusively, so that has none.
    pub(crate) fn of(path: sonarithm_audio::OutputPath) -> Option<Self> {
        use sonarithm_audio::OutputPath;
        match path {
            OutputPath::Raw => Some(Self::Raw),
            OutputPath::Normal => Some(Self::Normal),
            OutputPath::Cpal => Some(Self::Cpal),
            OutputPath::Silent => Some(Self::Silent),
            _ => None,
        }
    }
}

/// The authoritative transport state (09 §3): the UI renders it and never assumes an intent
/// succeeded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of one state, as the UI reads them"
)]
pub struct TransportState {
    /// Stopped, playing or paused.
    pub status: PlaybackStatus,
    /// The playhead in seconds.
    pub position_s: f64,
    /// The Score's duration in seconds; 0 before a compile.
    pub duration_s: f64,
    /// The speed. While live, the app core changes it by itself for a short time to stay near
    /// the newest data without leaving any out: 1.5 while the playhead is more than 4 s
    /// behind, 0.5 while it is nearly at the end (proposals).
    pub speed: f64,
    /// The loop, if any.
    pub loop_range: Option<LoopSpan>,
    /// Whether a compiled Score is loaded.
    pub loaded: bool,
    /// The output device's name once the device is open.
    pub device: Option<String>,
    /// Which output the device plays through, `None` while no device is open. Added in
    /// protocol 1 (additive, approved by the coordinator on 2026-12-27).
    pub output: Option<OutputMode>,
    /// Whether playback follows a live stream (`live_start`).
    pub live: bool,
    /// While live, the band behind the newest data the playhead is kept in, so a seek
    /// (scrubbing, B06-T06) can stay inside it; `None` otherwise. Added in protocol 1
    /// (additive, approved by the coordinator on 2026-11-28).
    pub live_band: Option<LiveBand>,
    /// The ID of the stream listened to; `None` unless `live`. Added in protocol 1, as
    /// `liveWaiting` ("Listen live"; additive, approved by the coordinator on 2026-12-26).
    pub live_stream: Option<String>,
    /// While live, whether no window has come yet, so there is nothing to hear and `loaded`
    /// is `false`. With `status` `playing` the sound starts by itself when the first one
    /// comes; Pause, Stop and Stop all audio cancel that (A11Y-15).
    pub live_waiting: bool,
    /// Underruns the output reported since the session started (PB-02, PB-11).
    pub xruns: u64,
    /// Sonification is off (B03-T09): the output is silent until it is turned on again.
    pub muted: bool,
    /// The compiled Score's tracks that playback leaves out, because the explorer's filters
    /// took their series out (B03-T09, ADR-0017 "Navigation"). Empty when the transport
    /// plays the compiled Score as it is; exports always render it whole.
    pub excluded_tracks: Vec<String>,
}

/// A transport clock anchor (06 §9): the UI extrapolates the playhead from it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ClockAnchor {
    /// The transport at the anchor.
    pub transport: TransportState,
    /// The device's playback time of the anchor's block in seconds, when the backend
    /// reports one.
    pub host_time_s: Option<f64>,
    /// How far the heard sound lags the engine's position, in seconds (B04-T04, 06 §9): the
    /// UI's playhead shows `positionS − outputLatencyS × speed`. In order of precedence:
    /// the device's calibrated latency where one is stored (ADR-0016, per-device latency
    /// calibration: `audio.calibratedLatencyS` in the settings), then the backend's reported
    /// latency, then `None`, which the UI takes as "no correction", never as a guess. It is
    /// computed on the control thread when the anchor is built, never in the audio
    /// callback. Added in protocol 1 (additive, approved by the coordinator on 2026-10-30).
    pub output_latency_s: Option<f64>,
    /// Counts up with every anchor.
    pub seq: u64,
}

/// What to export.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ExportRequest {
    /// The audio file the user chose: `.wav` or `.flac`. The manifest and cues go beside it.
    pub path: String,
    /// The sample rate in hertz; by default the spec's.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub sample_rate: Option<u32>,
    /// Write the `WebVTT` cue sidecar (default yes).
    #[serde(default = "yes")]
    pub cues: bool,
    /// Keep the rendered level instead of normalizing loudness.
    #[serde(default)]
    pub preserve_level: bool,
    /// Replace the audio file if it exists (default yes: the OS save dialog has asked). The UI
    /// sends `false` when it added the extension itself, because then the dialog asked about
    /// another name; an existing file is then refused with `SNR-APP-023` (ADR-0033).
    #[serde(default = "yes")]
    pub overwrite: bool,
}

impl ExportRequest {
    /// An export to `path` with every default.
    #[must_use]
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            sample_rate: None,
            cues: true,
            preserve_level: false,
            overwrite: true,
        }
    }
}

const fn yes() -> bool {
    true
}

/// What an export wrote.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ExportResult {
    /// The audio file.
    pub audio: String,
    /// The render manifest.
    pub manifest: String,
    /// The cue sidecar, if written.
    pub cues: Option<String>,
    /// The length in seconds.
    pub duration_s: f64,
    /// The sample rate in hertz.
    pub sample_rate: u32,
    /// Integrated loudness in LUFS, `null` for silence.
    pub integrated_lufs: Option<f64>,
    /// True peak in dBTP.
    pub true_peak_dbtp: f64,
    /// What the render warned about, in the order reported; empty when nothing. Not what the
    /// compile said already (C04-T11).
    pub diagnostics: Vec<DiagnosticInfo>,
}

/// What kind of work a job does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum JobKind {
    /// An offline render to a file.
    Export,
}

/// Where a job is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum JobState {
    /// Waiting for the worker.
    Queued,
    /// Working.
    Running,
    /// Done; the result is set.
    Finished,
    /// Failed; the error is set.
    Failed,
    /// Cancelled before it finished.
    Cancelled,
}

impl JobState {
    /// Whether the job is over.
    #[must_use]
    pub const fn is_done(self) -> bool {
        matches!(self, Self::Finished | Self::Failed | Self::Cancelled)
    }
}

/// A job and its outcome.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct JobInfo {
    /// The job's ID, counting from 1.
    pub id: u64,
    /// What it does.
    pub kind: JobKind,
    /// Where it is.
    pub state: JobState,
    /// Done so far, 0 to 1.
    pub progress: f32,
    /// The export's result, once finished.
    pub export: Option<ExportResult>,
    /// Why it failed.
    pub error: Option<IpcError>,
}

/// The history after an undo or redo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct HistoryState {
    /// The token of the edit undone or redone; `null` when there was nothing to do.
    pub token: Option<u64>,
    /// The edit's label, such as `Set spec`.
    pub label: Option<String>,
    /// Whether another undo is possible.
    pub can_undo: bool,
    /// Whether a redo is possible.
    pub can_redo: bool,
    /// The spec after the step.
    pub spec: SpecState,
    /// The corrections after the step, when it undid or redid a correction (C02-T06).
    #[serde(default)]
    pub corrections: Option<CorrectionsState>,
}

/// A project (RFC-0002 §9). Files are named alone, never with their folders (ADR-0017 §7).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of one project, as the UI reads them"
)]
pub struct ProjectSummary {
    /// The display name.
    pub name: String,
    /// The project file's name, once saved.
    pub file_name: Option<String>,
    /// Whether there are changes since the last save.
    pub unsaved: bool,
    /// Whether closing or replacing the project now would lose something the user made: the
    /// UI asks first. Files only opened, with no spec or other work on them, are not work.
    pub unsaved_work: bool,
    /// What a save does with data that is new to the project: copies it into the file
    /// (`true`), links it (`false`), or nothing yet, since the user has not chosen
    /// (RFC-0002 §15).
    pub embeds_data: Option<bool>,
    /// Whether a save must ask first: there is new data and no choice.
    pub needs_data_choice: bool,
    /// Whether the session is the tutorial's project as it was opened, which is not the
    /// user's work (ADR-0017 "The tutorial"): it is never unsaved, autosaved or asked about.
    /// It ends with the first own data, edit or save.
    pub tutorial: bool,
    /// The spec IDs, in order.
    pub specs: Vec<String>,
    /// The spec the session edits.
    pub active_spec: Option<String>,
    /// The datasets.
    pub datasets: Vec<ProjectDatasetInfo>,
    /// Warnings from opening: unavailable linked data, newer format parts.
    pub diagnostics: Vec<DiagnosticInfo>,
}

/// The tutorial's data (ADR-0017 "The tutorial").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum TutorialData {
    /// Twelve made-up monthly temperatures: one rise and one fall.
    Year,
    /// Twelve monthly temperatures made from `seed`, for one round of practice: one rise and
    /// one fall, warmest at the start, in the middle or at the end. The same seed gives the
    /// same temperatures, and it is written in the spec.
    Practice {
        /// Any whole number of 32 bits. The caller chooses it; the app core draws none.
        seed: u32,
    },
}

/// A dataset of a project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ProjectDatasetInfo {
    /// The ID specs name it by.
    pub id: String,
    /// The original file name.
    pub name: String,
    /// Linked to a file rather than embedded, as saved or as the next save would store it;
    /// `false` while the user has not chosen.
    pub linked: bool,
    /// Whether it came from a file a project can link. Other data is copied into the
    /// project whatever the user chooses.
    pub can_link: bool,
    /// Whether its data is loaded (linked data can be missing or changed).
    pub available: bool,
}

/// A recent project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RecentProject {
    /// The position for `project_open_recent`.
    pub index: u32,
    /// The file name.
    pub name: String,
}

/// An autosave (RFC-0002 §8).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AutosaveInfo {
    /// The ID for `project_recover`.
    pub id: u64,
    /// When it was written: the file system's time, in seconds since 1970.
    pub modified_s: f64,
}

/// An output device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DeviceSummary {
    /// The ID for `device_select`.
    pub id: String,
    /// The name to show and announce.
    pub name: String,
    /// Whether it is the system default.
    pub is_default: bool,
    /// Whether SONARITHM is set to use it.
    pub selected: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_event_travels_on_its_declared_channel() {
        let transport = TransportState {
            status: PlaybackStatus::Stopped,
            position_s: 0.0,
            duration_s: 1.0,
            speed: 1.0,
            loop_range: None,
            loaded: true,
            device: None,
            output: None,
            live: false,
            live_band: None,
            live_stream: None,
            live_waiting: false,
            xruns: 0,
            muted: false,
            excluded_tracks: Vec::new(),
        };
        let job = JobInfo {
            id: 1,
            kind: JobKind::Export,
            state: JobState::Finished,
            progress: 1.0,
            export: None,
            error: None,
        };
        let error = IpcError {
            code: "SNR-APP-011".into(),
            message: "m".into(),
            hint: None,
            pointer: None,
        };
        let events = [
            Event::Clock(ClockAnchor {
                transport,
                host_time_s: None,
                output_latency_s: None,
                seq: 1,
            }),
            Event::JobProgress {
                id: 1,
                progress: 0.5,
            },
            Event::JobDone(job),
            Event::PlaybackFinished { duration_s: 1.0 },
            Event::DeviceChanged {
                device: "null".into(),
            },
            Event::AudioFailed {
                error: error.clone(),
            },
            Event::SettingsNotice {
                error: error.clone(),
                notice: SettingsNotice::NotSaved,
            },
            Event::Announcement(AnnouncementInfo {
                seq: 1,
                speech: "Paused. 12.5".into(),
                display: "Paused. 12.5".into(),
                class: AnnouncementClass::Response,
                assertive: false,
                interrupt: true,
                self_voiced: false,
                node: Some(7),
                muted: false,
                ticket: None,
            }),
            Event::LiveNotice {
                error: error.clone(),
            },
            Event::Cursor(CursorState::default()),
            Event::CorrectionsChanged {
                dataset: "d1".to_owned(),
            },
            Event::FilesDropped {
                paths: vec!["rain.json".to_owned()],
            },
            Event::ProjectChanged {
                project: ProjectSummary::default(),
            },
            Event::CloseRequested,
            Event::LiveOutputClosed {
                kind: LiveOutputKind::Midi,
                reason: LiveOutputEnd::Failed,
                error,
            },
        ];
        assert_eq!(events.len(), EVENTS.len());
        for (event, (name, channel)) in events.iter().zip(EVENTS) {
            let json = serde_json::to_value(event).unwrap();
            assert_eq!(json["event"], *name);
            assert_eq!(serde_json::to_value(event.channel()).unwrap(), *channel);
        }
    }

    /// The names the UI chooses its sentence by.
    #[test]
    fn f_286_settings_notices_have_their_names_on_the_wire() {
        let json = |notice: SettingsNotice| serde_json::to_value(notice).unwrap();
        assert_eq!(
            json(SettingsNotice::Restored {
                kept: true,
                kept_as: Some("settings.damaged.json".to_owned()),
            }),
            serde_json::json!({
                "kind": "restored", "kept": true, "keptAs": "settings.damaged.json"
            })
        );
        assert_eq!(
            json(SettingsNotice::Reset {
                kept: false,
                kept_as: None,
            }),
            serde_json::json!({ "kind": "reset", "kept": false, "keptAs": null })
        );
        assert_eq!(
            json(SettingsNotice::KeysRefused {
                source: KeySource::Profile,
                commands: vec!["nav.next".to_owned()],
            }),
            serde_json::json!({
                "kind": "keys_refused", "source": "profile", "commands": ["nav.next"]
            })
        );
        for (notice, kind) in [
            (SettingsNotice::Newer, "newer"),
            (SettingsNotice::Unreadable, "unreadable"),
            (SettingsNotice::ProjectKeys, "project_keys"),
            (SettingsNotice::NotSaved, "not_saved"),
        ] {
            assert_eq!(json(notice), serde_json::json!({ "kind": kind }));
        }
    }
}
