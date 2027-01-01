// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Versioned settings with migrations and crash-safe writes (12 §3, 09 §5, NFR-11).
//!
//! Settings live in `settings.json` in the folder the host names (the OS app-config
//! folder). Every write goes to `settings.json.tmp`, is flushed to the disk, then replaces
//! `settings.json` in one rename, after the previous file is copied to `settings.json.bak`.
//! A crash at any point leaves a readable `settings.json` or `settings.json.bak`; a stray
//! temporary file is ignored and removed by the next write.
//!
//! Reading migrates older versions step by step to [`SETTINGS_VERSION`]. A file from a
//! newer version is never overwritten: the defaults are used and the notice says why.
//!
//! Nor is a file this version cannot use ever lost (F-286). It is copied to
//! `settings.damaged.json` before anything replaces it, and stays where it is while that
//! copy fails. A file that cannot be read at all, such as one another program has locked,
//! is not damaged: it is left alone and the defaults are used for the session.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use sonarithm_speech::WordsPerMinute;

use crate::codes;
use crate::ipc::{IpcError, KeySource, SettingsNotice, SettingsNoticeInfo};
pub use crate::speech::SpeechRoute;

/// The current settings format version.
pub const SETTINGS_VERSION: u32 = 1;

/// The settings file's name.
pub const FILE: &str = "settings.json";
const BACKUP: &str = "settings.json.bak";

/// How many copies of settings files that could not be used are kept. With all of them
/// taken, a new one replaces the last, so the first always survives.
const KEPT_COPIES: u32 = 5;

/// A file another program holds for a moment, such as a virus scanner, is tried this often,
/// this far apart: at most 450 ms of waiting in all.
const READ_ATTEMPTS: u32 = 10;
const READ_PAUSE: Duration = Duration::from_millis(50);

/// The sonification volume range in dB (A11Y-15). 0 dB is the level the Score was
/// mastered at; the volume only ever lowers it.
pub const VOLUME_RANGE_DB: (f64, f64) = (-60.0, 0.0);

/// The speaking rates a user may set, in words per minute: a sanity bound on the setting,
/// not a research value.
pub const SPEECH_RATE_RANGE: (f64, f64) = (WordsPerMinute::MIN.0, 1_000.0);

/// The buffer sizes a user may request, in frames.
pub const BUFFER_RANGE: (u32, u32) = (16, 8192);

/// The volume of the first start, and of a start whose settings are lost, in dB (sound-design
/// HS-03, F-374). INFER: no study gives this number.
pub const FIRST_VOLUME_DB: f64 = -20.0;

/// The recent list's file in the app-config folder: absolute paths, local only, never in a
/// project and never sent over the protocol (ADR-0017 §7).
pub(crate) const RECENT_FILE: &str = "recent-projects.json";

/// The calibrated output latencies a user may store, in seconds: a sanity bound on the
/// setting (an output a second late is a broken device), not a research value.
pub const LATENCY_RANGE_S: (f64, f64) = (0.0, 1.0);

/// Every user setting (12 §3). Unknown fields are refused, so a typo is an error and not a
/// silently ignored setting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct Settings {
    /// The format version, [`SETTINGS_VERSION`].
    pub settings_version: u32,
    /// Audio output.
    pub audio: AudioSettings,
    /// The UI theme.
    pub theme: Theme,
    /// Announcement verbosity (08 §4).
    pub verbosity: Verbosity,
    /// Which output modalities are on; they share one cursor (A11Y-10).
    pub modalities: Modalities,
    /// Keymap overrides: command ID → keys (keyboard-and-navigation §13): chords separated
    /// by spaces, or the empty string to unbind the command. Reserved chords are refused
    /// (`SNR-APP-091`, §13 rule 6).
    pub keymap: BTreeMap<String, String>,
    /// Keyboard choices beyond single bindings (B03-T09).
    #[serde(default)]
    pub keyboard: KeyboardSettings,
    /// Consent for features that use the network (ADR-0012). `None` means not asked yet.
    pub consent: Consent,
    /// How announcements are spoken and sequenced with sonification (08 §4).
    #[serde(default)]
    pub speech: SpeechSettings,
    /// The active profile's ID (ADR-0020), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_profile: Option<String>,
    /// The explicit-UI-action layer (12 §3, ADR-0020 §3): what the explorer's toggles chose
    /// (B03-T09). It sits on top of the profile, so a profile never overrides a toggle, and
    /// it is kept here so the choices survive a restart; `choices_reset` clears it.
    #[serde(default)]
    pub choices: UiChoices,
    /// Which GPU the webview draws plots with (B04-T02, F-044). Read by the host when it
    /// starts, so a change applies after a restart.
    #[serde(default)]
    pub gpu: GpuPreference,
    /// The braille line's mode and the display's cell count (B03-T10). Added after
    /// settings version 1 was written, so files without it read the default.
    #[serde(default)]
    pub braille: BrailleSettings,
    /// The spec editor's behaviour (B05-T03). Added after settings version 1 was written,
    /// so files without it read the default.
    #[serde(default)]
    pub editor: EditorSettings,
    /// Where the person is in the tutorial (B07-T01). Added after settings version 1 was
    /// written, so files without it read the default.
    #[serde(default)]
    pub tutorial: TutorialSettings,
}

/// Where the person is in the tutorial (ADR-0017 "The tutorial"). How they did is never
/// stored: no answers, no times and no number of tries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct TutorialSettings {
    /// Whether it was started or ended.
    pub state: TutorialState,
    /// The step the person is at, or `None` for the first. A name in the file that this
    /// version does not know reads as `None`, so it never makes the settings unusable.
    #[serde(default)]
    pub step: Option<TutorialStep>,
}

/// Whether the tutorial was started or ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum TutorialState {
    /// Never started: the app offers it.
    #[default]
    New,
    /// Started, and not ended by the person: the next start offers to continue.
    Running,
    /// Ended or refused by the person: not offered again. The palette has it.
    Ended,
    /// The last step was done.
    Finished,
}

/// A step of the tutorial, by name, so that steps can be added and moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum TutorialStep {
    /// A comfortable level.
    Level,
    /// Start and stop.
    StartStop,
    /// High is more.
    HighIsMore,
    /// Read a value.
    ReadValue,
    /// Move through the chart.
    Move,
    /// Ask.
    Ask,
    /// Your own data.
    YourData,
}

/// Spec editor settings (B05-T03, keyboard-and-navigation §5.9).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct EditorSettings {
    /// Whether the completion list opens on its own while typing. Off by default: a list
    /// that opens while typing interrupts the screen reader's speech, so completion opens on
    /// request (Primary+I). INFER: to be checked in the OD-30 walkthrough with NVDA.
    #[serde(default)]
    pub auto_complete: bool,
}

/// Braille output settings (B03-T10, keyboard §10). They belong to the user's device, not to
/// a profile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct BrailleSettings {
    /// Review line or sparkline (Shift+B).
    pub mode: crate::ipc::BrailleMode,
    /// The display's cell count. A web page cannot read it, so the user sets it; `None`
    /// fits nothing and the screen reader pans the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cells: Option<u16>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            settings_version: SETTINGS_VERSION,
            audio: AudioSettings::default(),
            theme: Theme::System,
            verbosity: Verbosity::Terse,
            modalities: Modalities::default(),
            keymap: BTreeMap::new(),
            keyboard: KeyboardSettings::default(),
            consent: Consent::default(),
            speech: SpeechSettings::default(),
            active_profile: None,
            gpu: GpuPreference::default(),
            choices: UiChoices::default(),
            braille: BrailleSettings::default(),
            editor: EditorSettings::default(),
            tutorial: TutorialSettings::default(),
        }
    }
}

impl Settings {
    /// Checks every value's range.
    ///
    /// # Errors
    ///
    /// `SNR-APP-013` naming the first invalid value.
    pub fn validate(&self) -> Result<(), IpcError> {
        let (low, high) = VOLUME_RANGE_DB;
        let volume = self.audio.volume_db;
        if !(low..=high).contains(&volume) {
            return Err(IpcError::new(
                &codes::SETTINGS_VALUE,
                format!("The sonification volume {volume} dB is outside −60 to 0 dB."),
            ));
        }
        if let Some(frames) = self.audio.buffer_frames
            && !(BUFFER_RANGE.0..=BUFFER_RANGE.1).contains(&frames)
        {
            return Err(IpcError::new(
                &codes::SETTINGS_VALUE,
                format!("A buffer of {frames} frames is outside 16 to 8192 frames."),
            ));
        }
        let (low, high) = LATENCY_RANGE_S;
        if let Some(latency) = self
            .audio
            .calibrated_latency_s
            .values()
            .find(|latency| !(low..=high).contains(*latency))
        {
            // The device is not named: its ID can contain a person's name (rule 9).
            return Err(IpcError::new(
                &codes::SETTINGS_VALUE,
                format!("A calibrated output latency of {latency} s is outside 0 to 1 s."),
            ));
        }
        let rate = self.speech.rate_wpm;
        if !(SPEECH_RATE_RANGE.0..=SPEECH_RATE_RANGE.1).contains(&rate) {
            return Err(IpcError::new(
                &codes::SETTINGS_VALUE,
                format!("A speaking rate of {rate} words per minute is outside 30 to 1000."),
            ));
        }
        if self.braille.cells == Some(0) {
            return Err(IpcError::new(
                &codes::SETTINGS_VALUE,
                "A braille display has at least one cell; leave the cell count unset to fit nothing.",
            ));
        }
        if let Some((command, chord)) = crate::keymap::first_reserved(&self.keymap) {
            return Err(IpcError::new(
                &codes::KEYMAP_RESERVED,
                format!(
                    "{chord} is reserved and cannot be bound to {command} (keyboard §13 rule 6)."
                ),
            ));
        }
        if self.settings_version != SETTINGS_VERSION {
            return Err(IpcError::new(
                &codes::SETTINGS_VALUE,
                format!(
                    "Settings version {} is not the current version {SETTINGS_VERSION}.",
                    self.settings_version
                ),
            ));
        }
        Ok(())
    }
}

/// The choices made with the explorer's toggles (keyboard §5.5, B03-T09): each one, when
/// set, overrides every lower layer. Unset means "as the profile has it".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct UiChoices {
    /// Terse or verbose announcements (Shift+T).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verbosity: Option<Verbosity>,
    /// Speech and text announcements (T).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speech: Option<bool>,
    /// Sonification: point cues and playback (S).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sonification: Option<bool>,
    /// Braille output (B).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub braille: Option<bool>,
    /// The visual highlight (V).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual: Option<bool>,
}

/// Keyboard choices beyond single bindings (keyboard-and-navigation §13).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct KeyboardSettings {
    /// The group switch of KB-02 and §13 rule 3: "Single-key commands in the chart
    /// explorer". Off unbinds every single-character binding there (letters, Shift+letters,
    /// punctuation); arrows, Home, End, Page Up, Page Down, Space and Escape stay. On by
    /// default: focus scoping already satisfies WCAG 2.1.4.
    pub single_key_commands: bool,
}

impl Default for KeyboardSettings {
    fn default() -> Self {
        Self {
            single_key_commands: true,
        }
    }
}

/// Audio output settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct AudioSettings {
    /// The output device's ID, or `None` for the system default.
    pub device: Option<String>,
    /// The buffer size to request, or `None` for the device's default.
    pub buffer_frames: Option<u32>,
    /// The sonification volume in dB, independent of the system volume (A11Y-15).
    pub volume_db: f64,
    /// Whether the volume is the app's own low one ([`FIRST_VOLUME_DB`]) and the person has
    /// not been told so yet (HS-03; ADR-0017 "The tutorial"). A change of the volume ends it.
    #[serde(default)]
    pub first_level: bool,
    /// The measured output latency of each device, in seconds, by device ID (ADR-0016,
    /// per-device latency calibration; B04-T04). For a device listed here, clock anchors
    /// carry this instead of the backend's reported latency (ADR-0017 "Clock anchors").
    ///
    /// Privacy (ADR-0012, AGENTS rule 9): a device ID or name can contain a person's name
    /// (a headset named after its owner), so this map lives only in the local settings
    /// file. It is never written to logs, manifests, projects or exported diagnostics, and
    /// no error message names a device from it.
    #[serde(default)]
    pub calibrated_latency_s: BTreeMap<String, f64>,
}

/// The UI theme (design-language §5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Theme {
    /// Follow the operating system.
    #[default]
    System,
    /// Dark.
    Dark,
    /// Light.
    Light,
    /// High contrast, dark.
    HighContrastDark,
    /// High contrast, light.
    HighContrastLight,
}

/// Announcement verbosity (08 §4).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Verbosity {
    /// Values only.
    #[default]
    Terse,
    /// Values with units and context.
    Verbose,
}

/// Output modalities (A11Y-10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each modality is an independent switch (A11Y-10)"
)]
pub struct Modalities {
    /// Sonification.
    pub sonification: bool,
    /// Speech and text announcements.
    pub speech: bool,
    /// Braille output.
    pub braille: bool,
    /// The visual plot.
    pub visual: bool,
}

impl Default for Modalities {
    fn default() -> Self {
        Self {
            sonification: true,
            speech: true,
            braille: true,
            visual: true,
        }
    }
}

/// How announcements are spoken (08 §4, keyboard-and-navigation §9.2; B03-T07).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct SpeechSettings {
    /// Where announcements are spoken: the screen reader (the default, A11Y-19) or
    /// SONARITHM's own voice.
    pub route: SpeechRoute,
    /// A speaking command during playback ducks sonification 20 dB instead of pausing it
    /// (keyboard §9.2 item 4; A11Y-20).
    pub duck_instead_of_pause: bool,
    /// The speaking rate that sequencing estimates assume, in words per minute.
    pub rate_wpm: f64,
    /// How the host hands announcements to the screen reader (OD-05, B03-T04). Added after
    /// settings version 1 was written, so files without it read the default.
    #[serde(default)]
    pub announcer: AnnouncerRoute,
}

impl Default for SpeechSettings {
    fn default() -> Self {
        Self {
            route: SpeechRoute::ScreenReader,
            duck_instead_of_pause: false,
            rate_wpm: WordsPerMinute::DEFAULT.0,
            announcer: AnnouncerRoute::default(),
        }
    }
}

/// How the host passes announcements to the screen reader when [`SpeechRoute::ScreenReader`]
/// is the route (08 §4; OD-05, decided provisionally on 2026-10-29).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum AnnouncerRoute {
    /// The managed ARIA live-region pair in the webview: the default, spoken by NVDA in the
    /// A02 walkthrough.
    #[default]
    LiveRegion,
    /// The platform's notification API (UI Automation on Windows). NVDA did not speak it in
    /// the A02 walkthrough (#382); hosts without one use live regions.
    Native,
}

/// Which GPU the webview's plots use (B04-T02, F-044; approved by the coordinator on
/// 2026-10-30). Only WebView2 (Windows) can be asked: the host passes
/// `--force_high_performance_gpu` on top of its default browser arguments. Other webviews
/// ignore it, and the UI says so. There is no detection and no telemetry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum GpuPreference {
    /// The webview's own choice: on a hybrid laptop, usually the integrated GPU.
    #[default]
    Default,
    /// The discrete, high-performance GPU of a hybrid laptop, for dense plots (F-044).
    HighPerformance,
}

/// Consent to network features (ADR-0012). Each is `None` until the user answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct Consent {
    /// The anonymous update check (12 §7).
    pub update_check: Option<bool>,
}

/// What [`SettingsStore::load`] found.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Loaded {
    /// The settings in effect.
    pub settings: Settings,
    /// The version of the file that was read, before migration; `None` when no file could
    /// be used.
    pub migrated_from: Option<u32>,
    /// Notices for the UI, such as a recovery or a newer file left alone.
    pub notices: Vec<SettingsNoticeInfo>,
}

/// Where a write is interrupted, for fault-injection tests of crash safety.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Write half of the temporary file, then stop as if the process died.
    PartialTemp,
    /// Write the temporary file completely, then stop before the rename.
    BeforeRename,
}

/// The settings file in one folder.
#[derive(Debug)]
pub struct SettingsStore {
    dir: PathBuf,
    /// Why nothing is written in this session, if so.
    read_only: Option<ReadOnly>,
    fault: Option<Fault>,
}

/// A settings file that this session must not touch.
#[derive(Clone, Copy, Debug)]
enum ReadOnly {
    /// It is from a newer version.
    Newer,
    /// It could not be read, so nobody knows what a write would destroy.
    Unreadable,
}

impl ReadOnly {
    fn error(self) -> IpcError {
        match self {
            Self::Newer => IpcError::new(
                &codes::SETTINGS_NEWER,
                "The settings file is from a newer version of SONARITHM, so it is not overwritten.",
            ),
            Self::Unreadable => {
                write_error("the file could not be read at the start, so it is left as it is")
            }
        }
    }
}

impl SettingsStore {
    /// The store in `dir`, the OS app-config folder the host chose. The folder is created
    /// on the first write.
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            read_only: None,
            fault: None,
        }
    }

    /// Interrupts the next writes at `fault` (fault-injection tests).
    #[doc(hidden)]
    pub fn inject_fault(&mut self, fault: Option<Fault>) {
        self.fault = fault;
    }

    /// The settings file's path.
    #[must_use]
    pub fn path(&self) -> PathBuf {
        self.dir.join(FILE)
    }

    /// Reads the settings: the file, else its last good copy, else the defaults. Older
    /// versions are migrated (and written back in the current version). A file that cannot
    /// be used is kept under another name and replaced, so its notice comes once.
    #[must_use]
    pub fn load(&mut self) -> Loaded {
        self.read_only = None;
        let mut loaded = Loaded {
            settings: Settings::default(),
            migrated_from: None,
            notices: Vec::new(),
        };
        let (found, damaged) = match read_settings(&self.path()) {
            Read::Damaged(bytes) => (read_settings(&self.dir.join(BACKUP)), Some(bytes)),
            found => (found, None),
        };
        let mut write = false;
        let mut restored = false;
        let mut refused = Vec::new();
        match found {
            Read::Unreadable => {
                self.read_only = Some(ReadOnly::Unreadable);
                loaded.settings.audio.volume_db = FIRST_VOLUME_DB;
                loaded.notices.push(unreadable_notice());
                return loaded;
            }
            Read::Newer(version) => {
                self.read_only = Some(ReadOnly::Newer);
                loaded.settings.audio.volume_db = FIRST_VOLUME_DB;
                loaded.migrated_from = Some(version);
                loaded.notices.push(newer_notice(version));
                return loaded;
            }
            // Without a file: the first start, or the file was deleted. Someone who saved
            // projects but never changed a setting keeps the volume they had.
            Read::Missing if damaged.is_none() => {
                if self.dir.join(BACKUP).exists() || !self.dir.join(RECENT_FILE).exists() {
                    loaded.settings.audio.volume_db = FIRST_VOLUME_DB;
                    loaded.settings.audio.first_level = true;
                    write = true;
                }
            }
            // The settings are lost: the volume was perhaps lower than the default (F-374).
            // The notice says that it starts low.
            Read::Missing | Read::Damaged(_) => {
                loaded.settings.audio.volume_db = FIRST_VOLUME_DB;
            }
            Read::Usable(usable) => {
                // A file that lost a reserved binding is written back, so it is said once.
                write = usable.version < SETTINGS_VERSION || !usable.refused.is_empty();
                restored = true;
                refused = usable.refused;
                loaded.migrated_from = Some(usable.version);
                loaded.settings = usable.settings;
            }
        }
        if let Some(bytes) = damaged {
            let kept = self.keep(&bytes).ok();
            // Nothing replaces a file of which there is no copy.
            write = kept.is_some();
            loaded.notices.push(damaged_notice(restored, kept));
        }
        if !refused.is_empty() {
            loaded
                .notices
                .push(keys_notice(KeySource::Settings, refused));
        }
        if write && let Err(error) = self.save(&loaded.settings) {
            loaded.notices.push(SettingsNoticeInfo {
                error,
                notice: SettingsNotice::NotSaved,
            });
        }
        loaded
    }

    /// Validates and writes `settings`, crash-safely. A file this version cannot use is
    /// copied first ([`SettingsStore::load`]).
    ///
    /// # Errors
    ///
    /// `SNR-APP-013` for an invalid value, `SNR-APP-012` when the file on disk is from a
    /// newer version, `SNR-APP-010` when the file cannot be written, or cannot be read or
    /// copied first; the previous file stays.
    pub fn save(&self, settings: &Settings) -> Result<(), IpcError> {
        settings.validate()?;
        if let Some(why) = self.read_only {
            return Err(why.error());
        }
        let mut text =
            serde_json::to_string_pretty(settings).map_err(|err| write_error(&err.to_string()))?;
        text.push('\n');
        // What is there now decides, not what was there at the start: another copy of the app
        // or an editor may have written it since.
        let good = match read_settings(&self.path()) {
            Read::Missing => false,
            Read::Usable(_) => true,
            Read::Damaged(bytes) => {
                self.keep(&bytes).map_err(|detail| {
                    write_error(&format!(
                        "the file there cannot be used and could not be copied ({detail})"
                    ))
                })?;
                false
            }
            Read::Newer(_) => return Err(ReadOnly::Newer.error()),
            Read::Unreadable => return Err(write_error("the file there cannot be read")),
        };
        self.write_atomic(text.as_bytes(), good)
    }

    /// Keeps `bytes`, a settings file that cannot be used, beside it, and returns the copy's
    /// name. The copy is read back before it gets its name. The same bytes are kept once.
    fn keep(&self, bytes: &[u8]) -> Result<String, String> {
        let mut free = None;
        for n in 1..=KEPT_COPIES {
            let name = copy_name(n);
            match read_bytes(&self.dir.join(&name)) {
                Bytes::Found(old) if old == bytes => return Ok(name),
                Bytes::Missing if free.is_none() => free = Some(name),
                Bytes::Found(_) | Bytes::Missing | Bytes::Unreadable => {}
            }
        }
        let name = free.unwrap_or_else(|| copy_name(KEPT_COPIES));
        let target = self.dir.join(&name);
        let temp = temp_path(&target);
        let checked = || match std::fs::read(&temp) {
            Ok(back) if back == bytes => Ok(()),
            Ok(_) => Err("the copy is not the same as the file".to_owned()),
            Err(err) => Err(err.to_string()),
        };
        write_atomically_with(&target, bytes, None, checked).inspect_err(|_| {
            let _ = std::fs::remove_file(&temp);
        })?;
        Ok(name)
    }

    /// Writes the file; `good` says that the one there can be used, so it becomes the last
    /// good copy.
    fn write_atomic(&self, bytes: &[u8], good: bool) -> Result<(), IpcError> {
        let io = |err: std::io::Error| write_error(&err.to_string());
        std::fs::create_dir_all(&self.dir).map_err(io)?;
        let target = self.dir.join(FILE);
        let backup = || -> Result<(), String> {
            // Keep the last good copy; a damaged main file falls back to it.
            if good {
                std::fs::copy(&target, self.dir.join(BACKUP)).map_err(|err| err.to_string())?;
            }
            Ok(())
        };
        write_atomically_with(&target, bytes, self.fault, backup)
            .map_err(|detail| write_error(&detail))
    }
}

/// Writes `bytes` to `target` crash-safely: `<target>.tmp`, flushed, then renamed over the
/// target. A crash at any point leaves the previous file whole (NFR-11). `fault` interrupts
/// the write, for fault-injection tests.
///
/// # Errors
///
/// The file system's error, in words; the previous file stays.
pub(crate) fn write_atomically(
    target: &Path,
    bytes: &[u8],
    fault: Option<Fault>,
) -> Result<(), String> {
    write_atomically_with(target, bytes, fault, || Ok(()))
}

/// Why [`write_new_atomically`] wrote nothing.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WriteNew {
    /// There is a file at the target already.
    Exists,
    /// The file system's error, in words.
    Failed(String),
}

/// Writes `bytes` to `target` only if no file is there. The operating system creates the
/// target in one step that fails when it exists; the flushed temporary file then takes its
/// place, so the whole content appears at once.
pub(crate) fn write_new_atomically(target: &Path, bytes: &[u8]) -> Result<(), WriteNew> {
    let (mut exists, mut created) = (false, false);
    let result = write_atomically_with(target, bytes, None, || {
        match std::fs::File::create_new(target).map(drop) {
            Ok(()) => {
                created = true;
                Ok(())
            }
            Err(err) => {
                exists = err.kind() == std::io::ErrorKind::AlreadyExists;
                Err(err.to_string())
            }
        }
    });
    result.map_err(|detail| {
        let _ = std::fs::remove_file(temp_path(target));
        // Our own empty file goes too; one that someone has filled meanwhile stays.
        if created && std::fs::metadata(target).is_ok_and(|m| m.len() == 0) {
            let _ = std::fs::remove_file(target);
        }
        if exists {
            WriteNew::Exists
        } else {
            WriteNew::Failed(detail)
        }
    })
}

/// The temporary file beside `target`.
fn temp_path(target: &Path) -> PathBuf {
    let mut temp = target.as_os_str().to_owned();
    temp.push(".tmp");
    PathBuf::from(temp)
}

fn write_atomically_with(
    target: &Path,
    bytes: &[u8],
    fault: Option<Fault>,
    before_rename: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let io = |err: std::io::Error| err.to_string();
    let temp = temp_path(target);
    {
        let mut file = std::fs::File::create(&temp).map_err(io)?;
        if fault == Some(Fault::PartialTemp) {
            let half = bytes.get(..bytes.len() / 2).unwrap_or_default();
            file.write_all(half).map_err(io)?;
            return Err("interrupted (fault injection)".to_owned());
        }
        file.write_all(bytes).map_err(io)?;
        file.sync_all().map_err(io)?;
    }
    if fault == Some(Fault::BeforeRename) {
        return Err("interrupted (fault injection)".to_owned());
    }
    before_rename()?;
    std::fs::rename(&temp, target).map_err(io)?;
    if let Some(dir) = target.parent() {
        sync_dir(dir);
    }
    Ok(())
}

fn write_error(detail: &str) -> IpcError {
    IpcError::new(
        &codes::SETTINGS_WRITE,
        format!("The settings file could not be written: {detail}."),
    )
}

/// Makes the rename durable where the OS needs the folder flushed too.
fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    if let Ok(handle) = std::fs::File::open(dir) {
        let _ = handle.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// The name of the `n`th kept copy, from 1.
fn copy_name(n: u32) -> String {
    if n == 1 {
        "settings.damaged.json".to_owned()
    } else {
        format!("settings.damaged-{n}.json")
    }
}

/// The notice for a settings file that could not be used. `restored` says whether the last
/// good copy took its place, and `kept` is the name its copy has, if there is one.
fn damaged_notice(restored: bool, kept: Option<String>) -> SettingsNoticeInfo {
    let used = if restored {
        "The settings file is damaged, so the last good copy is in use."
    } else {
        "The settings file cannot be used, so the default settings are in use."
    };
    let message = match &kept {
        Some(name) => format!("{used} The old file was kept as {name}."),
        None => format!("{used} The old file could not be copied, so it was not replaced."),
    };
    SettingsNoticeInfo {
        error: IpcError::new(&codes::SETTINGS_RECOVERED, message),
        notice: if restored {
            SettingsNotice::Restored {
                kept: kept.is_some(),
                kept_as: kept,
            }
        } else {
            SettingsNotice::Reset {
                kept: kept.is_some(),
                kept_as: kept,
            }
        },
    }
}

fn newer_notice(version: u32) -> SettingsNoticeInfo {
    SettingsNoticeInfo {
        error: IpcError::new(
            &codes::SETTINGS_NEWER,
            format!(
                "The settings file has version {version}; this version of SONARITHM reads up to version {SETTINGS_VERSION}, so it uses its default settings."
            ),
        ),
        notice: SettingsNotice::Newer,
    }
}

fn unreadable_notice() -> SettingsNoticeInfo {
    SettingsNoticeInfo {
        error: IpcError::new(
            &codes::SETTINGS_RECOVERED,
            "The settings file could not be read, so the default settings are in use and the file is left as it is.",
        ),
        notice: SettingsNotice::Unreadable,
    }
}

/// The notice for key bindings that were left out because their keys are reserved. It names
/// the commands, not the chords the file holds (#513 review).
pub(crate) fn keys_notice(source: KeySource, commands: Vec<String>) -> SettingsNoticeInfo {
    let holder = match source {
        KeySource::Settings => "The settings file",
        KeySource::Profile => "Your profile",
    };
    SettingsNoticeInfo {
        error: IpcError::new(
            &codes::KEYMAP_RESERVED,
            format!(
                "{holder} gives reserved keys to {}, so those keys are not used. Set new keys in Preferences › Keyboard.",
                commands.join(", ")
            ),
        ),
        notice: SettingsNotice::KeysRefused { source, commands },
    }
}

/// What is in a file.
enum Bytes {
    Missing,
    /// It is there but cannot be read, after [`READ_ATTEMPTS`] tries.
    Unreadable,
    Found(Vec<u8>),
}

fn read_bytes(path: &Path) -> Bytes {
    for attempt in 0..READ_ATTEMPTS {
        if attempt > 0 {
            std::thread::sleep(READ_PAUSE);
        }
        match std::fs::read(path) {
            Ok(bytes) => return Bytes::Found(bytes),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Bytes::Missing,
            Err(_) => {}
        }
    }
    Bytes::Unreadable
}

/// A settings file as this version sees it.
enum Read {
    Missing,
    Unreadable,
    /// From a newer version, with that version.
    Newer(u32),
    /// Not JSON, or with a field or value this version cannot use; its bytes.
    Damaged(Vec<u8>),
    Usable(Box<Usable>),
}

struct Usable {
    /// The settings, migrated and valid.
    settings: Settings,
    /// The version the file has.
    version: u32,
    /// The commands whose bindings were left out, because their keys are reserved.
    refused: Vec<String>,
}

fn read_settings(path: &Path) -> Read {
    let bytes = match read_bytes(path) {
        Bytes::Missing => return Read::Missing,
        Bytes::Unreadable => return Read::Unreadable,
        Bytes::Found(bytes) => bytes,
    };
    let Ok(value @ Value::Object(_)) = serde_json::from_slice::<Value>(&bytes) else {
        return Read::Damaged(bytes);
    };
    let version = version_of(&value);
    if version > SETTINGS_VERSION {
        return Read::Newer(version);
    }
    let settings = migrate(value, version)
        .map(known_step)
        .and_then(|value| serde_json::from_value::<Settings>(value).ok());
    let Some(mut settings) = settings else {
        return Read::Damaged(bytes);
    };
    let refused = crate::keymap::remove_reserved(&mut settings.keymap);
    if settings.validate().is_err() {
        return Read::Damaged(bytes);
    }
    Read::Usable(Box::new(Usable {
        settings,
        version,
        refused,
    }))
}

/// Takes a tutorial step away that this version does not know: the tutorial starts at its
/// first step then, and the other settings stay usable.
fn known_step(mut value: Value) -> Value {
    if let Some(step) = value.pointer_mut("/tutorial/step")
        && serde_json::from_value::<Option<TutorialStep>>(step.clone()).is_err()
    {
        *step = Value::Null;
    }
    value
}

/// The version of a settings document: `settingsVersion`, or 0 for the unversioned layout.
/// A number too large for a version is a newer one, never the unversioned layout.
fn version_of(value: &Value) -> u32 {
    value
        .get("settingsVersion")
        .and_then(Value::as_u64)
        .map_or(0, |version| u32::try_from(version).unwrap_or(u32::MAX))
}

/// Migrates a document from `version` to [`SETTINGS_VERSION`], one step at a time.
fn migrate(mut value: Value, version: u32) -> Option<Value> {
    let mut at = version;
    while at < SETTINGS_VERSION {
        value = match at {
            0 => v0_to_v1(value)?,
            _ => return None,
        };
        at += 1;
    }
    Some(value)
}

/// Version 0 is the flat, unversioned layout (`theme`, `outputDevice`, `bufferSize`,
/// `volume`, `verbose`, `keymap`). No release wrote it; it keeps the migration chain
/// exercised from the first version on.
fn v0_to_v1(value: Value) -> Option<Value> {
    let Value::Object(old) = value else {
        return None;
    };
    let text = |key: &str| old.get(key).and_then(Value::as_str).map(str::to_owned);
    let mut audio = Map::new();
    audio.insert(
        "device".into(),
        text("outputDevice").map_or(Value::Null, Value::String),
    );
    audio.insert(
        "bufferFrames".into(),
        old.get("bufferSize")
            .and_then(Value::as_u64)
            .map_or(Value::Null, Value::from),
    );
    audio.insert(
        "volumeDb".into(),
        Value::from(old.get("volume").and_then(Value::as_f64).unwrap_or(0.0)),
    );
    let theme = match text("theme").as_deref() {
        Some("dark") => "dark",
        Some("light") => "light",
        Some("contrast") => "highContrastDark",
        _ => "system",
    };
    let verbose = old.get("verbose").and_then(Value::as_bool).unwrap_or(false);
    let mut new = Map::new();
    new.insert("settingsVersion".into(), Value::from(1));
    new.insert("audio".into(), Value::Object(audio));
    new.insert("theme".into(), Value::from(theme));
    new.insert(
        "verbosity".into(),
        Value::from(if verbose { "verbose" } else { "terse" }),
    );
    new.insert(
        "modalities".into(),
        serde_json::to_value(Modalities::default()).ok()?,
    );
    new.insert(
        "keymap".into(),
        old.get("keymap")
            .cloned()
            .filter(Value::is_object)
            .unwrap_or_else(|| Value::Object(Map::new())),
    );
    new.insert(
        "consent".into(),
        serde_json::to_value(Consent::default()).ok()?,
    );
    Some(Value::Object(new))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    use crate::testing::TempDir;

    #[test]
    fn defaults_round_trip_through_json() {
        let settings = Settings::default();
        let text = serde_json::to_string(&settings).unwrap_or_default();
        let back: Settings = serde_json::from_str(&text).unwrap_or_default();
        assert_eq!(back, settings);
    }

    /// B05-T09: the write itself refuses, so a file that appears after every check is not
    /// replaced either.
    #[test]
    fn b05_t09_a_new_file_is_only_ever_created() {
        let dir = TempDir::new("write-new");
        let target = dir.path().join("p.sonarithm");
        assert_eq!(write_new_atomically(&target, b"mine"), Ok(()));
        assert_eq!(std::fs::read(&target).ok(), Some(b"mine".to_vec()));
        assert_eq!(
            write_new_atomically(&target, b"other"),
            Err(WriteNew::Exists)
        );
        assert_eq!(std::fs::read(&target).ok(), Some(b"mine".to_vec()));
        assert!(!temp_path(&target).exists(), "no temporary file is left");
        let nowhere = dir.path().join("missing").join("p.sonarithm");
        assert!(matches!(
            write_new_atomically(&nowhere, b"mine"),
            Err(WriteNew::Failed(_))
        ));
    }

    #[test]
    fn unknown_fields_are_refused() {
        let text = r#"{"settingsVersion":1,"audio":{"device":null,"bufferFrames":null,"volumeDb":0.0},
            "theme":"dark","verbosity":"terse","modalities":{"sonification":true,"speech":true,"braille":true,"visual":true},
            "keymap":{},"consent":{"updateCheck":null},"telemetry":true}"#;
        assert!(serde_json::from_str::<Settings>(text).is_err());
    }

    #[test]
    fn od_05_speech_settings_without_the_announcer_route_read_live_regions() {
        // A file written before B03-T04 has no `announcer`.
        let text = r#"{"route":"screenReader","duckInsteadOfPause":false,"rateWpm":180.0}"#;
        let speech: SpeechSettings = serde_json::from_str(text).unwrap_or_default();
        assert_eq!(speech.announcer, AnnouncerRoute::LiveRegion);
        let native = r#"{"route":"screenReader","duckInsteadOfPause":false,"rateWpm":180.0,
            "announcer":"native"}"#;
        let speech: SpeechSettings = serde_json::from_str(native).unwrap_or_default();
        assert_eq!(speech.announcer, AnnouncerRoute::Native);
    }

    #[test]
    fn hs_03_the_first_start_is_quiet_and_stores_its_level_once() {
        let dir = TempDir::new("settings-missing");
        let loaded = SettingsStore::new(dir.path()).load();
        let mut first = Settings::default();
        first.audio.volume_db = FIRST_VOLUME_DB;
        first.audio.first_level = true;
        assert_eq!(loaded.settings, first);
        assert_eq!(loaded.notices, Vec::new());
        assert_eq!(loaded.migrated_from, None);
        // The next start reads the same from the file.
        let next = SettingsStore::new(dir.path()).load();
        assert_eq!(next.settings, first);
        assert_eq!(next.migrated_from, Some(SETTINGS_VERSION));
    }

    #[test]
    fn hs_03_a_stored_level_never_changes() {
        // A file from before `firstLevel` and `tutorial`, at the loudest.
        let dir = TempDir::new("settings-level");
        let mut old = serde_json::to_value(Settings::default()).unwrap();
        old["audio"].as_object_mut().unwrap().remove("firstLevel");
        old.as_object_mut().unwrap().remove("tutorial");
        std::fs::write(dir.path().join(FILE), old.to_string()).unwrap();
        let loaded = SettingsStore::new(dir.path()).load();
        assert_eq!(loaded.settings, Settings::default());
        // Someone who saved a project and never changed a setting has no settings file.
        let dir = TempDir::new("settings-recent");
        std::fs::write(dir.path().join(RECENT_FILE), "[]").unwrap();
        let loaded = SettingsStore::new(dir.path()).load();
        assert_eq!(loaded.settings, Settings::default());
        assert!(!dir.path().join(FILE).exists());
    }

    /// F-374: lost settings must not end in the loudest sound.
    /// The settings of a start whose own are lost: the defaults, with a low volume (F-374).
    fn lost() -> Settings {
        let mut settings = Settings::default();
        settings.audio.volume_db = FIRST_VOLUME_DB;
        settings
    }

    #[test]
    fn f_374_lost_settings_start_quietly() {
        let newer = json!({ "settingsVersion": SETTINGS_VERSION + 1 }).to_string();
        for (name, text) in [("damaged", "{ broken"), ("newer", newer.as_str())] {
            let dir = TempDir::new(&format!("settings-lost-{name}"));
            std::fs::write(dir.path().join(FILE), text).unwrap();
            let loaded = SettingsStore::new(dir.path()).load();
            let audio = &loaded.settings.audio;
            assert_eq!(
                audio.volume_db.to_bits(),
                FIRST_VOLUME_DB.to_bits(),
                "{name}"
            );
            assert!(!audio.first_level, "{name}: its notice says it");
            assert_eq!(loaded.notices.len(), 1, "{name}");
        }
        // The last good copy has the person's own level.
        let dir = TempDir::new("settings-lost-restored");
        let mut own = Settings::default();
        own.audio.volume_db = -6.0;
        std::fs::write(dir.path().join(FILE), "{ broken").unwrap();
        std::fs::write(
            dir.path().join(BACKUP),
            serde_json::to_string(&own).unwrap(),
        )
        .unwrap();
        let loaded = SettingsStore::new(dir.path()).load();
        assert_eq!(loaded.settings, own);
    }

    #[test]
    fn b07_t01_an_unknown_tutorial_step_is_the_first_and_not_damage() {
        let dir = TempDir::new("settings-tutorial-step");
        let read = |step: &str| {
            let mut value = serde_json::to_value(Settings::default()).unwrap();
            value["tutorial"] = json!({ "state": "running", "step": step });
            std::fs::write(dir.path().join(FILE), value.to_string()).unwrap();
            let loaded = SettingsStore::new(dir.path()).load();
            assert_eq!(loaded.notices, Vec::new(), "{step}");
            loaded.settings.tutorial
        };
        let unknown = read("aStepOfLater");
        assert_eq!(unknown.state, TutorialState::Running);
        assert_eq!(unknown.step, None);
        assert_eq!(read("readValue").step, Some(TutorialStep::ReadValue));
    }

    #[test]
    fn a11y_15_volume_outside_range_is_refused() {
        let dir = TempDir::new("settings-volume");
        let store = SettingsStore::new(dir.path());
        let mut settings = Settings::default();
        settings.audio.volume_db = 6.0;
        let error = store.save(&settings).err();
        assert_eq!(error.map(|e| e.code), Some("SNR-APP-013".to_owned()));
        assert!(!store.path().exists());
    }

    #[test]
    fn b04_t04_a_latency_outside_range_is_refused_without_naming_the_device() {
        let mut settings = Settings::default();
        settings
            .audio
            .calibrated_latency_s
            .insert("Ada's AirPods".to_owned(), 0.142);
        assert!(settings.validate().is_ok());
        settings
            .audio
            .calibrated_latency_s
            .insert("Ada's AirPods".to_owned(), 2.5);
        let error = settings.validate().err();
        assert_eq!(error.as_ref().map(|e| e.code.as_str()), Some("SNR-APP-013"));
        assert!(error.is_some_and(|e| !e.message.contains("Ada")));
    }

    #[test]
    fn b04_t04_settings_without_latencies_still_load() {
        let mut value = serde_json::to_value(Settings::default()).unwrap();
        value["audio"]
            .as_object_mut()
            .unwrap()
            .remove("calibratedLatencyS");
        let settings: Settings = serde_json::from_value(value).unwrap();
        assert!(settings.audio.calibrated_latency_s.is_empty());
    }

    #[test]
    fn b05_t03_settings_without_the_editor_section_load_with_completion_on_request() {
        // A file written before B05-T03 has no `editor`.
        let mut value = serde_json::to_value(Settings::default()).unwrap();
        value.as_object_mut().unwrap().remove("editor");
        let settings: Settings = serde_json::from_value(value).unwrap();
        assert!(!settings.editor.auto_complete);
        assert_eq!(settings.settings_version, SETTINGS_VERSION);
        // And through the store, as a file on disk.
        let dir = TempDir::new("settings-no-editor");
        let mut value = serde_json::to_value(Settings::default()).unwrap();
        value.as_object_mut().unwrap().remove("editor");
        std::fs::write(dir.path().join(FILE), value.to_string()).unwrap();
        let loaded = SettingsStore::new(dir.path()).load();
        assert_eq!(loaded.settings.editor, EditorSettings::default());
        assert_eq!(loaded.notices, Vec::new());
    }

    #[test]
    fn b05_t03_the_editor_setting_round_trips() {
        let mut settings = Settings::default();
        settings.editor.auto_complete = true;
        let text = serde_json::to_string(&settings).unwrap();
        assert!(text.contains(r#""editor":{"autoComplete":true}"#));
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back, settings);
    }

    #[test]
    fn newer_file_is_never_overwritten() {
        let dir = TempDir::new("settings-newer");
        let path = dir.path().join(FILE);
        let newer = r#"{"settingsVersion": 99, "future": true}"#;
        std::fs::write(&path, newer).unwrap_or_default();
        let mut store = SettingsStore::new(dir.path());
        let loaded = store.load();
        assert_eq!(loaded.settings, lost());
        assert_eq!(loaded.notices[0].error.code, "SNR-APP-012");
        assert_eq!(loaded.notices[0].notice, SettingsNotice::Newer);
        assert!(store.save(&Settings::default()).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap_or_default(), newer);
    }

    /// Keyboard §13 rule 6 (B03-T09): saving a reserved chord is refused with
    /// `SNR-APP-091`, and nothing is written.
    #[test]
    fn keyboard_13_a_reserved_chord_is_refused_on_save() {
        let dir = TempDir::new("settings-reserved");
        let store = SettingsStore::new(dir.path());
        let mut settings = Settings::default();
        settings
            .keymap
            .insert("nav.next".to_owned(), "Shift+Tab".to_owned());
        let error = store.save(&settings).err();
        assert_eq!(error.map(|e| e.code), Some("SNR-APP-091".to_owned()));
        assert!(!store.path().exists());
    }

    /// B03-T09: keys and the group switch persist, and a hand-edited file with a reserved
    /// chord loses only that binding, with a notice, not every setting.
    #[test]
    fn keyboard_13_keys_persist_and_a_hand_edited_reserved_chord_is_left_out() {
        let dir = TempDir::new("settings-keys");
        let mut store = SettingsStore::new(dir.path());
        let mut settings = Settings::default();
        settings
            .keymap
            .insert("nav.next".to_owned(), "L".to_owned());
        settings.keyboard.single_key_commands = false;
        settings.verbosity = Verbosity::Verbose;
        assert!(store.save(&settings).is_ok());
        assert_eq!(store.load().settings, settings);

        let mut value = serde_json::to_value(&settings).unwrap();
        value["keymap"]["nav.previous"] = serde_json::json!("Tab");
        std::fs::write(store.path(), value.to_string()).unwrap();
        let loaded = store.load();
        assert_eq!(
            loaded.settings, settings,
            "only the reserved binding is gone"
        );
        assert_eq!(loaded.notices.len(), 1);
        assert_eq!(loaded.notices[0].error.code, "SNR-APP-091");
        assert_eq!(
            loaded.notices[0].notice,
            SettingsNotice::KeysRefused {
                source: KeySource::Settings,
                commands: vec!["nav.previous".to_owned()],
            }
        );
        assert_eq!(
            store.load().notices,
            Vec::new(),
            "written back, so said once"
        );
    }

    /// What the kept copies hold, by number, up to one more than there may be.
    fn copies(dir: &TempDir) -> Vec<Option<Vec<u8>>> {
        (1..=KEPT_COPIES + 1)
            .map(|n| std::fs::read(dir.path().join(copy_name(n))).ok())
            .collect()
    }

    /// Makes every attempt to write the first kept copy fail: a folder has its place.
    fn block_copies(dir: &TempDir) -> PathBuf {
        let blocker = temp_path(&dir.path().join(copy_name(1)));
        std::fs::create_dir(&blocker).unwrap();
        blocker
    }

    /// F-286: a damaged file is kept, byte for byte, before the last good copy replaces it.
    #[test]
    fn nfr_11_a_damaged_file_is_kept_before_it_is_replaced() {
        let dir = TempDir::new("settings-kept");
        let mut store = SettingsStore::new(dir.path());
        let good = Settings {
            theme: Theme::Light,
            ..Settings::default()
        };
        store.save(&good).unwrap();
        store.save(&Settings::default()).unwrap(); // the light one is now the backup
        let damaged = b"{ \"settingsVersion\": 1, \"aud";
        std::fs::write(store.path(), damaged).unwrap();

        let loaded = store.load();
        assert_eq!(loaded.settings, good);
        let notices: Vec<_> = loaded.notices.iter().map(|n| n.notice.clone()).collect();
        assert_eq!(
            notices,
            [SettingsNotice::Restored {
                kept: true,
                kept_as: Some("settings.damaged.json".to_owned()),
            }]
        );
        assert_eq!(loaded.notices[0].error.code, "SNR-APP-011");
        assert_eq!(copies(&dir)[0].as_deref(), Some(damaged.as_slice()));
        assert_eq!(copies(&dir)[1], None);
        // The file is repaired, so the notice comes once.
        let again = store.load();
        assert_eq!(again.settings, good);
        assert_eq!(again.notices, Vec::new());
    }

    /// F-286: a file with a field this version does not know lost every setting after two
    /// saves. It is not a good copy either, so it never replaces the last one.
    #[test]
    fn nfr_11_a_file_with_an_unknown_field_is_kept_and_reset() {
        let dir = TempDir::new("settings-unknown");
        let mut store = SettingsStore::new(dir.path());
        let mut value = serde_json::to_value(Settings::default()).unwrap();
        value["theme"] = serde_json::json!("dark");
        value["fromALaterBuild"] = serde_json::json!(true);
        let text = value.to_string();
        std::fs::write(store.path(), &text).unwrap();

        let loaded = store.load();
        assert_eq!(loaded.settings, lost());
        assert_eq!(loaded.notices.len(), 1);
        assert_eq!(
            loaded.notices[0].notice,
            SettingsNotice::Reset {
                kept: true,
                kept_as: Some("settings.damaged.json".to_owned()),
            }
        );
        for _ in 0..3 {
            store.save(&loaded.settings).unwrap();
        }
        assert_eq!(copies(&dir)[0].as_deref(), Some(text.as_bytes()));
        assert_eq!(copies(&dir)[1], None);
    }

    /// F-286: two things to say come as two notices, in order.
    #[test]
    fn nfr_11_a_damaged_file_and_a_refused_key_give_two_notices() {
        let dir = TempDir::new("settings-two");
        let mut store = SettingsStore::new(dir.path());
        let mut value = serde_json::to_value(Settings::default()).unwrap();
        value["keymap"] = serde_json::json!({ "nav.next": "Tab", "nav.previous": "F6" });
        std::fs::write(dir.path().join(BACKUP), value.to_string()).unwrap();
        std::fs::write(store.path(), b"\0\0\0\0").unwrap();

        let loaded = store.load();
        let notices: Vec<_> = loaded.notices.into_iter().map(|n| n.notice).collect();
        assert_eq!(
            notices,
            [
                SettingsNotice::Restored {
                    kept: true,
                    kept_as: Some("settings.damaged.json".to_owned()),
                },
                SettingsNotice::KeysRefused {
                    source: KeySource::Settings,
                    commands: vec!["nav.next".to_owned(), "nav.previous".to_owned()],
                },
            ]
        );
        assert_eq!(store.load().notices, Vec::new());
    }

    /// F-286: the same bytes are kept once, five copies are kept, and a sixth replaces the
    /// last of them: the first survives and nothing is blocked.
    #[test]
    fn nfr_11_a_sixth_copy_replaces_the_last_and_the_first_survives() {
        let dir = TempDir::new("settings-six");
        let mut store = SettingsStore::new(dir.path());
        let mut damage = |text: &str| {
            std::fs::write(store.path(), text).unwrap();
            store.load().notices.remove(0).notice
        };
        let kept = |name: &str| SettingsNotice::Reset {
            kept: true,
            kept_as: Some(name.to_owned()),
        };
        assert_eq!(damage("broken 1"), kept("settings.damaged.json"));
        // Every load repaired the file, so from here on the last good copy comes back.
        let kept = |name: &str| SettingsNotice::Restored {
            kept: true,
            kept_as: Some(name.to_owned()),
        };
        // `load` wrote the defaults over nothing usable, so make a backup of them.
        SettingsStore::new(dir.path())
            .save(&Settings::default())
            .unwrap();
        for n in 2..=5 {
            assert_eq!(
                damage(&format!("broken {n}")),
                kept(&format!("settings.damaged-{n}.json"))
            );
        }
        assert_eq!(damage("broken 3"), kept("settings.damaged-3.json"), "once");
        assert_eq!(damage("broken 6"), kept("settings.damaged-5.json"));
        let texts: Vec<Option<String>> = copies(&dir)
            .into_iter()
            .map(|copy| copy.map(|bytes| String::from_utf8(bytes).unwrap()))
            .collect();
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(
            texts,
            [
                some("broken 1"),
                some("broken 2"),
                some("broken 3"),
                some("broken 4"),
                some("broken 6"),
                None,
            ]
        );
    }

    /// F-286: without a copy nothing replaces the file, at the start or in a later save.
    #[test]
    fn nfr_11_a_damaged_file_that_cannot_be_copied_is_not_replaced() {
        let dir = TempDir::new("settings-not-kept");
        let mut store = SettingsStore::new(dir.path());
        std::fs::write(store.path(), "broken").unwrap();
        let blocker = block_copies(&dir);

        let loaded = store.load();
        assert_eq!(loaded.settings, lost());
        assert_eq!(loaded.notices.len(), 1);
        assert_eq!(
            loaded.notices[0].notice,
            SettingsNotice::Reset {
                kept: false,
                kept_as: None,
            }
        );
        let error = store.save(&Settings::default()).unwrap_err();
        assert_eq!(error.code, "SNR-APP-010");
        assert_eq!(std::fs::read(store.path()).unwrap(), b"broken");
        // Once the copy can be made, the next save makes it and writes.
        std::fs::remove_dir(blocker).unwrap();
        store.save(&Settings::default()).unwrap();
        assert_eq!(copies(&dir)[0].as_deref(), Some(b"broken".as_slice()));
        assert_eq!(store.load().notices, Vec::new());
    }

    /// F-286: a file that cannot be read is not damaged. Nothing is copied, replaced or
    /// reset, also when it can be read again later. A folder in the file's place cannot be
    /// read on any system.
    #[test]
    fn nfr_11_a_file_that_cannot_be_read_is_left_alone() {
        let dir = TempDir::new("settings-unreadable");
        let mut store = SettingsStore::new(dir.path());
        std::fs::create_dir(store.path()).unwrap();
        let loaded = store.load();
        assert_eq!(loaded.settings, lost());
        assert_eq!(loaded.notices.len(), 1);
        assert_eq!(loaded.notices[0].notice, SettingsNotice::Unreadable);
        assert!(copies(&dir).iter().all(Option::is_none));

        // The file is back, with the user's own settings: this session still leaves it.
        std::fs::remove_dir(store.path()).unwrap();
        let own = Settings {
            theme: Theme::Dark,
            ..Settings::default()
        };
        let text = serde_json::to_string(&own).unwrap();
        std::fs::write(store.path(), &text).unwrap();
        let error = store.save(&Settings::default()).unwrap_err();
        assert_eq!(error.code, "SNR-APP-010");
        assert_eq!(std::fs::read_to_string(store.path()).unwrap(), text);
        assert_eq!(store.load().settings, own);
    }

    /// F-286: a file that another program holds only for a moment is read after all.
    #[cfg(windows)]
    #[test]
    fn nfr_11_a_file_locked_for_a_moment_is_read() {
        use std::os::windows::fs::OpenOptionsExt as _;

        let dir = TempDir::new("settings-locked");
        let mut store = SettingsStore::new(dir.path());
        let own = Settings {
            theme: Theme::Dark,
            ..Settings::default()
        };
        store.save(&own).unwrap();
        // Shared with nobody, as an exclusive lock is.
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(store.path())
            .unwrap();
        assert!(std::fs::read(store.path()).is_err(), "it is locked");
        let holder = std::thread::spawn(move || {
            std::thread::sleep(READ_PAUSE * 2);
            drop(lock);
        });
        let loaded = store.load();
        holder.join().unwrap();
        assert_eq!(loaded.settings, own);
        assert_eq!(loaded.notices, Vec::new());
    }

    /// F-286: a version number too large for this program is a newer one, and a newer file
    /// that appears during the session is not overwritten either.
    #[test]
    fn nfr_11_a_newer_file_is_never_written_to() {
        let dir = TempDir::new("settings-much-newer");
        let mut store = SettingsStore::new(dir.path());
        assert_eq!(store.load().notices, Vec::new());
        let newer = r#"{"settingsVersion": 5000000000, "theme": "dark"}"#;
        std::fs::write(store.path(), newer).unwrap();
        let error = store.save(&Settings::default()).unwrap_err();
        assert_eq!(error.code, "SNR-APP-012");
        let loaded = store.load();
        assert_eq!(loaded.notices.len(), 1);
        assert_eq!(loaded.notices[0].notice, SettingsNotice::Newer);
        assert_eq!(std::fs::read_to_string(store.path()).unwrap(), newer);
        assert!(copies(&dir).iter().all(Option::is_none));
    }

    #[test]
    fn b03_t09_settings_without_the_keyboard_section_still_load() {
        let mut value = serde_json::to_value(Settings::default()).unwrap();
        value.as_object_mut().unwrap().remove("keyboard");
        let settings: Settings = serde_json::from_value(value).unwrap();
        assert!(settings.keyboard.single_key_commands);
    }
}
