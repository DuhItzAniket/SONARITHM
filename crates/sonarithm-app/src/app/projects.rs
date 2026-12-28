// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The project commands of the app core (RFC-0002 §8–§9; B05-T04): the session as a
//! `.sonarithm` bundle, the recent list, autosave and crash recovery.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sonarithm_data::bundle::SourceKind;
use sonarithm_data::{BundleId, DataBundle, Format, SourceDescriptor};

use super::{App, Open, OutputData, Stored, file_name, summarize};
use crate::codes;
use crate::history::History;
use crate::ipc::{
    AutosaveInfo, DiagnosticInfo, Event, IpcError, ProjectDatasetInfo, ProjectSummary,
    RecentProject, Reply, SettingsNotice, SettingsNoticeInfo,
};
use crate::project::{self, EXTENSION, Project, ProjectDataset};
use crate::settings::RECENT_FILE;
use crate::transport::Place;

/// The name of a project that has none yet.
pub(super) const UNTITLED: &str = "Untitled";

/// The name a project takes from its file.
fn stem(path: &Path) -> Option<String> {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
}

/// The most projects the recent list keeps.
const RECENT_KEPT: usize = 10;

/// The project the session belongs to.
#[derive(Debug, Default)]
pub(super) struct ProjectState {
    /// The canonical project file, once saved or opened.
    pub(super) path: Option<PathBuf>,
    pub(super) name: String,
    pub(super) unsaved: bool,
    /// How many changes the session has made, to tell whether anything happened between
    /// two commands.
    pub(super) changes: u64,
    /// The spec the session edits.
    pub(super) active_spec: String,
    /// The other specs, kept as they were.
    pub(super) other_specs: Vec<(String, String)>,
    /// Linked datasets that are unavailable: kept, never embedded.
    pub(super) unavailable: Vec<ProjectDataset>,
    pub(super) reserved: BTreeMap<String, Vec<u8>>,
    /// Warnings from the last open.
    pub(super) warnings: Vec<IpcError>,
    /// Whether a save embeds data that is new to the project; `None` until the user has
    /// chosen (RFC-0002 §15).
    pub(super) embeds: Option<bool>,
    /// The session is the tutorial's project as it was opened, not the user's work
    /// (ADR-0017 "The tutorial").
    pub(super) tutorial: bool,
}

impl ProjectState {
    pub(super) fn new() -> Self {
        Self {
            name: UNTITLED.to_owned(),
            active_spec: "main".to_owned(),
            ..Self::default()
        }
    }
}

pub(super) fn warning_info(error: &IpcError) -> DiagnosticInfo {
    DiagnosticInfo {
        severity: "warning".to_owned(),
        code: error.code.clone(),
        rules: Vec::new(),
        message: error.message.clone(),
        pointer: error.pointer.clone(),
    }
}

/// Checks a project file the user chose to open: a regular `.sonarithm` file.
fn project_file(path: &Path) -> Result<PathBuf, IpcError> {
    let name = file_name(path);
    let refuse = |why: &str| IpcError::new(&codes::FILE_REFUSED, format!("`{name}` {why}"));
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if extension.as_deref() != Some(EXTENSION) {
        return Err(refuse("is not a SONARITHM project (.sonarithm)."));
    }
    let canonical = std::fs::canonicalize(path)
        .map_err(|_| refuse("cannot be opened: it does not exist or cannot be read."))?;
    if !std::fs::metadata(&canonical).is_ok_and(|m| m.is_file()) {
        return Err(refuse("is not a regular file."));
    }
    Ok(canonical)
}

/// Checks a target the user chose to save to: absolute, `.sonarithm`, in a folder that
/// exists; returns it with a canonical folder.
fn project_target(text: &str) -> Result<PathBuf, IpcError> {
    let path = PathBuf::from(text);
    let refuse = |why: &str| IpcError::new(&codes::FILE_REFUSED, why.to_owned());
    if !path.is_absolute() {
        return Err(refuse(
            "The project path must be a full path chosen in the save dialog.",
        ));
    }
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if extension.as_deref() != Some(EXTENSION) {
        return Err(refuse("A project file must end in .sonarithm."));
    }
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(refuse("The project path has no file name."));
    };
    let folder = std::fs::canonicalize(folder)
        .ok()
        .filter(|f| f.is_dir())
        .ok_or_else(|| refuse("The project folder does not exist."))?;
    let target = folder.join(name);
    if target.exists() && !target.is_file() {
        return Err(refuse(
            "The project target exists and is not a file; choose another name.",
        ));
    }
    Ok(target)
}

/// The choice a project just opened shows (RFC-0002 §15): embed when all its data is
/// embedded, link when all of it is linked, none when it has no data or both kinds.
fn choice_of(datasets: &[ProjectDataset]) -> Option<bool> {
    let mut linked = datasets
        .iter()
        .filter(|dataset| dataset.function.is_none() && dataset.kept.is_none())
        .map(|dataset| dataset.linked);
    let first = linked.next()?;
    linked.all(|other| other == first).then_some(!first)
}

/// IDs with a number from here on are not counted by [`next_number`]: no session opens so
/// many datasets, so a crafted project cannot use up the table IDs, which are 32 bits.
const NUMBERS: u64 = 1 << 31;

/// The number of the next dataset of a project just opened: above the `numbers` its
/// datasets have, and above every ID `d<n>` in `ids`, so that a new dataset never takes the
/// ID of another (F-302). A closed dataset leaves a gap in the IDs, so counting is not enough.
fn next_number(numbers: &[u64], ids: &[String]) -> u64 {
    let named = ids
        .iter()
        .filter_map(|id| id.strip_prefix('d')?.parse::<u64>().ok())
        .filter(|number| *number < NUMBERS);
    numbers
        .iter()
        .copied()
        .chain(named)
        .max()
        .map_or(1, |number| number + 1)
}

/// The dataset a spec reads, when its source is one.
fn dataset_read(spec: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Spec {
        data: Data,
    }
    #[derive(serde::Deserialize)]
    struct Data {
        source: Source,
    }
    #[derive(serde::Deserialize)]
    struct Source {
        kind: String,
        id: Option<String>,
    }
    let source = serde_json::from_str::<Spec>(spec).ok()?.data.source;
    source.id.filter(|_| source.kind == "dataset")
}

/// Every dataset ID in `project`: of its datasets, unavailable and unknown ones included;
/// those its specs read, which may be closed, so that another file never plays in their
/// place; and those with corrections.
fn known_ids(project: &Project) -> Vec<String> {
    let datasets = project.datasets.iter().map(|dataset| dataset.id.clone());
    let read = project
        .specs
        .iter()
        .filter_map(|(_, text)| dataset_read(text));
    let corrected = project
        .reserved
        .keys()
        .filter_map(|path| super::corrections::dataset_of(path).map(str::to_owned));
    datasets.chain(read).chain(corrected).collect()
}

/// How a choice stores `open`: data that came from no file cannot be linked.
fn chosen(open: &Open, embed: bool) -> Stored {
    if embed || open.origin.is_none() {
        Stored::Embedded
    } else {
        Stored::Linked
    }
}

impl App {
    /// How the next save stores `open`; `None` when the user has not chosen. A function is
    /// saved as its definition, so there is nothing to choose.
    fn storage(&self, open: &Open) -> Option<Stored> {
        if open.function.is_some() {
            return Some(Stored::Embedded);
        }
        open.stored
            .or_else(|| self.project.embeds.map(|embed| chosen(open, embed)))
    }

    /// Whether a save would have to decide for the user how data is stored.
    fn needs_data_choice(&self) -> bool {
        self.datasets
            .values()
            .any(|open| self.storage(open).is_none())
    }

    /// Whether replacing or closing the project now loses something the user made: not files
    /// that were only opened (ADR-0017 "Project state, saving and closing").
    pub(super) fn unsaved_work(&self) -> bool {
        self.project.unsaved
            && (self.project.path.is_some()
                || self.spec.is_some()
                || !self.project.other_specs.is_empty()
                || self
                    .project
                    .reserved
                    .contains_key(super::profiles::PROJECT_MEMBER)
                || self.datasets.values().any(|open| {
                    open.function.is_some()
                        || open
                            .chart
                            .as_ref()
                            .is_some_and(super::corrections::ChartState::has_content)
                }))
    }

    /// The session as a project, each dataset stored as `stored` says. Fingerprints are left
    /// empty, for [`project::fill_fingerprints`]: reading every value takes too long for a
    /// snapshot taken at each change. A function dataset is saved as its definition (format
    /// 1.1, RFC-0002 §12).
    fn snapshot(&self, stored: impl Fn(&Open) -> Stored) -> Result<Project, IpcError> {
        let text = self.spec.clone().ok_or_else(|| {
            IpcError::new(&codes::NO_SPEC, "The project has no spec to save yet.")
        })?;
        let mut specs = vec![(self.project.active_spec.clone(), text)];
        specs.extend(self.project.other_specs.iter().cloned());
        let mut datasets = Vec::new();
        for open in self.datasets.values() {
            let Some(table) = open.bundle.primary() else {
                continue;
            };
            // A function is saved as its definition (format 1.1, RFC-0002 §12).
            if let Some(function) = &open.function {
                datasets.push(ProjectDataset::function(
                    &open.summary.id,
                    &open.summary.name,
                    table.clone(),
                    String::new(),
                    function.clone(),
                ));
                continue;
            }
            datasets.push(ProjectDataset {
                id: open.summary.id.clone(),
                name: open.summary.name.clone(),
                rows: table.num_rows(),
                table: Some(table.clone()),
                origin: open.origin.clone(),
                linked: stored(open) == Stored::Linked,
                link: None,
                link_folder: None,
                fingerprint: String::new(),
                fingerprint_scheme: sonarithm_data::FINGERPRINT_SCHEME,
                file: open.file.clone(),
                function: None,
                kept: None,
            });
        }
        datasets.extend(self.project.unavailable.iter().cloned());
        datasets.sort_by(|a, b| a.id.cmp(&b.id));
        let mut project = Project::default();
        project.name.clone_from(&self.project.name);
        project.specs = specs;
        project.active_spec.clone_from(&self.project.active_spec);
        project.datasets = datasets;
        project.reserved.clone_from(&self.project.reserved);
        // Each chart's corrections (RFC-0005 §7), in the reserved annotations folder.
        self.corrections_into(&mut project.reserved);
        Ok(project)
    }

    /// Replaces the session with `opened`'s project, unsaved or saved at `path`.
    pub(super) fn load_project(
        &mut self,
        opened: project::Opened,
        path: Option<PathBuf>,
        numbers: &[u64],
    ) {
        // The user has answered for the session's own work by now, and a crash must not offer
        // the project that was replaced. An earlier session's work stays (RFC-0002 §15).
        self.autosaves.discard();
        // Other programs were to get the notes of the data that was open, not of this (C04-T09).
        self.output_offer = None;
        self.output_data = OutputData::Any;
        self.transport.outputs_end(true);
        // Live playback ends with the project it played; its worker holds the old data.
        self.live = None;
        self.live_heard = false;
        self.datasets.clear();
        // A row of the old data means nothing in the new (B04-T06).
        self.clear_cursor();
        self.tiles = sonarithm_data::TileCache::new(crate::views::TILE_CACHE);
        self.compiled = None;
        self.sounding = None;
        self.checks.compiled(None);
        self.instruments = crate::transport::Instruments::new();
        // Another project's instrument warnings are said even if they read the same.
        self.instrument_notice.clear();
        self.transport.load(
            None,
            Place::Start,
            Vec::new(),
            crate::transport::Instruments::new(),
        );
        self.history = History::default();
        let project = opened.project;
        self.next_dataset = next_number(numbers, &known_ids(&project));
        let mut state = super::projects::ProjectState::new();
        state.name = project.name;
        // An autosave embeds everything whatever the user wants, so it shows no choice.
        let saved = path.is_some();
        state.embeds = saved.then(|| choice_of(&project.datasets)).flatten();
        state.active_spec.clone_from(&project.active_spec);
        state.reserved = project.reserved;
        // A project's profile may carry keys; they are never applied (keyboard §13).
        let keys = state
            .reserved
            .get(super::profiles::PROJECT_MEMBER)
            .and_then(|bytes| crate::profile::parse(bytes).ok())
            .is_some_and(|(profile, _)| !profile.interaction.keymap.is_empty());
        if keys {
            self.notice(SettingsNoticeInfo {
                error: IpcError::new(
                    &codes::KEYMAP_FROM_PROJECT,
                    "This project's profile sets keys; they were not applied, because a project \
                     cannot change your keyboard. Set keys in Preferences › Keyboard.",
                ),
                notice: SettingsNotice::ProjectKeys,
            });
        }
        for (id, text) in project.specs {
            if id == state.active_spec {
                self.replace_spec(Some(text));
            } else {
                state.other_specs.push((id, text));
            }
        }
        for (dataset, number) in project.datasets.into_iter().zip(numbers) {
            let Some(table) = dataset.table.clone() else {
                state.unavailable.push(dataset);
                continue;
            };
            let source =
                SourceDescriptor::new(SourceKind::File(Format::Parquet), &dataset.name, "project");
            let bundle = DataBundle::single(BundleId(*number), source, table);
            // Corrections come back with their history, read-only until the chart is opened.
            let chart = super::corrections::from_member(&state.reserved, &dataset.id);
            let summary = summarize(
                &dataset.id,
                &dataset.name,
                &bundle,
                &sonarithm_core::Diagnostics::new(),
            );
            self.datasets.insert(
                *number,
                Open {
                    summary,
                    bundle,
                    origin: dataset.origin,
                    stored: saved.then_some(if dataset.linked {
                        Stored::Linked
                    } else {
                        Stored::Embedded
                    }),
                    chart,
                    function: dataset.function,
                    function_info: None,
                    file: dataset.file,
                },
            );
        }
        state.path = path;
        state.warnings = opened.warnings;
        // The project's profile (ADR-0020 §2): a broken one is reported and not used.
        if let Some(bytes) = state.reserved.get(super::profiles::PROJECT_MEMBER) {
            match crate::profile::parse(bytes) {
                Ok((_, warnings)) => state.warnings.extend(warnings),
                Err(err) => state.warnings.push(IpcError::new(
                    &codes::PROFILE_INVALID,
                    format!("The project's profile is not used: {}", err.message),
                )),
            }
        }
        self.project = state;
        // The project's profile speaks for the outputs too (ADR-0020 §3), from now on and not
        // only after the next change of a setting. A project cannot be refused for turning
        // them all off, so speech stays on and that is said.
        self.say_kept_speech();
        let _ = self.transport.configure(self.output_config());
    }

    /// Opens the project at `path` (canonical, checked).
    fn open_project_at(&mut self, path: &Path, keep_path: bool) -> Result<Reply, IpcError> {
        let mut numbers = Vec::new();
        let mut next = 1_u64;
        let opened = project::open(path, &mut || {
            numbers.push(next);
            let id = u32::try_from(next).unwrap_or(u32::MAX);
            next += 1;
            id
        })?;
        self.load_project(opened, keep_path.then(|| path.to_path_buf()), &numbers);
        if keep_path {
            self.remember(path);
        } else {
            self.project.unsaved = true;
        }
        Ok(self.project_summary())
    }

    pub(super) fn project_new(&mut self) -> Reply {
        let opened = project::Opened {
            project: Project {
                name: UNTITLED.to_owned(),
                active_spec: "main".to_owned(),
                ..Project::default()
            },
            warnings: Vec::new(),
        };
        self.load_project(opened, None, &[]);
        self.replace_spec(None);
        self.project_summary()
    }

    pub(super) fn project_open(&mut self, path: &Path) -> Result<Reply, IpcError> {
        let path = project_file(path)?;
        self.open_project_at(&path, true)
    }

    pub(super) fn project_open_recent(&mut self, index: u32) -> Result<Reply, IpcError> {
        let path = self.recent().get(index as usize).cloned().ok_or_else(|| {
            IpcError::new(
                &codes::FILE_REFUSED,
                format!("No recent project has the position {index}."),
            )
        })?;
        let path = project_file(&path)?;
        self.open_project_at(&path, true)
    }

    pub(super) fn project_save(&mut self) -> Result<Reply, IpcError> {
        let path = self.project.path.clone().ok_or_else(|| {
            IpcError::new(
                &codes::NO_PROJECT_PATH,
                "The project has not been saved to a file yet.",
            )
        })?;
        // Never copied into the file, or linked, without the user having been asked.
        if self.needs_data_choice() {
            return Err(IpcError::new(
                &codes::DATA_CHOICE,
                "The project has data that was never saved with it: choose whether to include \
                 the data or to link to the files.",
            ));
        }
        let stored = self
            .datasets
            .values()
            .filter_map(|open| Some((open.summary.id.clone(), self.storage(open)?)))
            .collect();
        self.save_to(&path, &stored, true)?;
        Ok(self.project_summary())
    }

    /// Records the user's choice for data that is new to the project (RFC-0002 §15).
    pub(super) fn project_data_choice(&mut self, embed: bool) -> Reply {
        self.project.embeds = Some(embed);
        self.project_summary()
    }

    pub(super) fn project_save_as(
        &mut self,
        path: &str,
        embed: bool,
        overwrite: bool,
    ) -> Result<Reply, IpcError> {
        let path = project_target(path)?;
        let stored = self
            .datasets
            .values()
            .map(|open| (open.summary.id.clone(), chosen(open, embed)))
            .collect();
        self.save_to(&path, &stored, overwrite)?;
        // With no data there was nothing to choose: data opened later is asked about.
        let has_data = self.datasets.values().any(|open| open.function.is_none())
            || !self.project.unavailable.is_empty();
        if has_data {
            self.project.embeds = Some(embed);
        }
        Ok(self.project_summary())
    }

    /// Saves at `path` with each dataset stored as `stored` says, and only then takes over
    /// the file, its name and the storage: a save that fails changes nothing.
    fn save_to(
        &mut self,
        path: &Path,
        stored: &BTreeMap<String, Stored>,
        overwrite: bool,
    ) -> Result<(), IpcError> {
        let mut project = self.snapshot(|open| {
            stored
                .get(&open.summary.id)
                .copied()
                .unwrap_or(Stored::Embedded)
        })?;
        // A name taken from a file follows the file: the first one names an untitled project,
        // and a copy saved elsewhere does not carry the old file's name. Any other name, as
        // from another program, is the project's own.
        let old = self.project.path.as_deref().and_then(stem);
        if (project.name == UNTITLED || Some(&project.name) == old.as_ref())
            && let Some(new) = stem(path)
        {
            project.name = new;
        }
        project::fill_fingerprints(&mut project)?;
        if overwrite {
            project::save(&project, path, false)?;
        } else {
            project::save_new(&project, path, false)?;
        }
        let lost: Vec<IpcError> = project::lost_links(&project, path)
            .into_iter()
            .map(|name| {
                IpcError::new(
                    &codes::LINKED_DATA,
                    format!(
                        "The project's folder cannot link to `{name}`, which may be on another \
                         drive, so the saved project has no link to it and it stays unavailable."
                    ),
                )
            })
            .collect();
        for open in self.datasets.values_mut() {
            open.stored = stored.get(&open.summary.id).copied();
        }
        self.project.name = project.name;
        self.project.path = Some(path.to_path_buf());
        self.project.unsaved = false;
        self.project.tutorial = false;
        self.project.warnings = lost;
        self.autosaves.discard();
        self.remember(path);
        Ok(())
    }

    pub(super) fn project_recent(&self) -> Reply {
        let projects = self
            .recent()
            .iter()
            .enumerate()
            .map(|(i, path)| RecentProject {
                index: u32::try_from(i).unwrap_or(u32::MAX),
                name: file_name(path),
            })
            .collect();
        Reply::Recent { projects }
    }

    pub(super) fn project_recovery(&self) -> Reply {
        Reply::Recovery {
            autosaves: self
                .autosaves
                .earlier()
                .into_iter()
                .map(|a| AutosaveInfo {
                    id: a.id,
                    modified_s: a.modified_s,
                })
                .collect(),
        }
    }

    pub(super) fn project_recover(&mut self, id: u64) -> Result<Reply, IpcError> {
        // Held until the end, so another copy of the app cannot delete it meanwhile.
        let earlier = self.autosaves.open_earlier(id).ok_or_else(|| {
            IpcError::new(
                &codes::FILE_REFUSED,
                format!("No autosave has the ID {id}."),
            )
        })?;
        let reply = self.open_project_at(&earlier.path, false)?;
        // Its file goes only once this session has a copy of its own.
        if self.autosave_now() {
            earlier.discard();
        }
        Ok(reply)
    }

    pub(super) fn project_discard_recovery(&self) -> Reply {
        self.autosaves.discard_earlier();
        self.project_recovery()
    }

    pub(super) fn project_summary(&self) -> Reply {
        Reply::Project(self.project_info())
    }

    /// The project as the `project` reply gives it.
    pub(super) fn project_info(&self) -> ProjectSummary {
        let mut specs = vec![self.project.active_spec.clone()];
        specs.extend(self.project.other_specs.iter().map(|(id, _)| id.clone()));
        let mut datasets: Vec<ProjectDatasetInfo> = self
            .datasets
            .values()
            .map(|open| ProjectDatasetInfo {
                id: open.summary.id.clone(),
                name: open.summary.name.clone(),
                linked: self.storage(open) == Some(Stored::Linked),
                can_link: open.origin.is_some(),
                available: true,
            })
            .collect();
        datasets.extend(self.project.unavailable.iter().map(|d| ProjectDatasetInfo {
            id: d.id.clone(),
            name: d.name.clone(),
            linked: true,
            can_link: true,
            available: false,
        }));
        ProjectSummary {
            name: self.project.name.clone(),
            file_name: self.project.path.as_deref().map(file_name),
            unsaved: self.project.unsaved,
            unsaved_work: self.unsaved_work(),
            embeds_data: self.project.embeds,
            needs_data_choice: self.needs_data_choice(),
            tutorial: self.project.tutorial,
            active_spec: self
                .spec
                .is_some()
                .then(|| self.project.active_spec.clone()),
            specs,
            datasets,
            diagnostics: self.project.warnings.iter().map(warning_info).collect(),
        }
    }

    /// Tells the UI when the project differs from what it was last told (ADR-0017).
    pub(super) fn sync_project(&mut self) {
        let project = self.project_info();
        if project != self.project_sent {
            self.project_sent = project.clone();
            self.sink.emit(Event::ProjectChanged { project });
        }
    }

    /// Marks the session changed and hands it to the autosave thread, which writes it when
    /// due (RFC-0002 §15). A session without a spec has no autosave.
    pub(super) fn changed(&mut self) {
        if std::mem::take(&mut self.project.tutorial) {
            self.announce_own_tutorial();
        }
        self.project.unsaved = true;
        self.project.changes += 1;
        if let Ok(project) = self.snapshot(|_| Stored::Embedded) {
            self.autosaves.record(project);
        }
    }

    /// After a dataset was closed: autosaves the session without it at once, and then deletes
    /// the session's older autosaves, which hold it, so that a crash does not bring back a
    /// file the user closed on purpose (RFC-0002 §15). A session with nothing unsaved, or
    /// without a spec, has no autosave.
    pub(super) fn autosave_without_closed(&self) {
        match self.snapshot(|_| Stored::Embedded) {
            Ok(project) if self.project.unsaved => self.autosaves.replace(project),
            _ => self.autosaves.discard(),
        }
    }

    /// Writes an autosave now, with every dataset embedded and function datasets as their
    /// definitions, and waits for it. `false` when it could not: earlier autosaves stay.
    pub fn autosave_now(&mut self) -> bool {
        let Ok(project) = self.snapshot(|_| Stored::Embedded) else {
            return false;
        };
        self.autosaves.record(project);
        self.autosaves.flush()
    }

    /// The recent list, most recent first.
    fn recent(&self) -> Vec<PathBuf> {
        std::fs::read(self.config_dir.join(RECENT_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Vec<String>>(&bytes).ok())
            .unwrap_or_default()
            .into_iter()
            .map(PathBuf::from)
            .collect()
    }

    /// Puts `path` first in the recent list (best effort).
    fn remember(&self, path: &Path) {
        let mut list = self.recent();
        list.retain(|p| p != path);
        list.insert(0, path.to_path_buf());
        list.truncate(RECENT_KEPT);
        let text: Vec<String> = list
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        if let Ok(bytes) = serde_json::to_vec_pretty(&text) {
            let _ = std::fs::create_dir_all(&self.config_dir);
            let _ =
                crate::settings::write_atomically(&self.config_dir.join(RECENT_FILE), &bytes, None);
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "clippy treats the test's helpers as non-test code"
)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::testing::TempDir;
    use crate::{AppConfig, AudioOutput, NullSink};

    #[test]
    fn f_302_the_next_number_is_above_every_id_the_project_knows() {
        let next = |numbers: &[u64], ids: &[&str]| {
            let ids: Vec<String> = ids.iter().map(|id| (*id).to_owned()).collect();
            next_number(numbers, &ids)
        };
        assert_eq!(next(&[], &[]), 1);
        assert_eq!(next(&[1, 2], &["d1", "d2"]), 3);
        // d1 was closed, so the one dataset left has the number 1 and the ID d2.
        assert_eq!(next(&[1], &["d2"]), 3);
        // IDs that another program wrote, and numbers no session reaches.
        assert_eq!(next(&[1, 2], &["rain", "d", "d1x", "D9"]), 3);
        assert_eq!(next(&[1], &["d4294967295", "d18446744073709551615"]), 2);
        assert_eq!(next(&[1], &["d99999999999999999999999"]), 2);
    }

    #[test]
    fn f_302_a_projects_ids_are_those_of_its_data_its_specs_and_its_corrections() {
        let project = Project {
            specs: vec![
                (
                    "main".to_owned(),
                    json!({ "specVersion": "0.4",
                        "data": { "source": { "kind": "dataset", "id": "d4" } } })
                    .to_string(),
                ),
                (
                    "other".to_owned(),
                    json!({ "data": { "source": { "kind": "file", "path": "a.csv" } } })
                        .to_string(),
                ),
                ("broken".to_owned(), "{".to_owned()),
            ],
            reserved: BTreeMap::from([
                ("annotations/corrections-d7.json".to_owned(), Vec::new()),
                ("annotations/notes.json".to_owned(), Vec::new()),
            ]),
            ..Project::default()
        };
        assert_eq!(known_ids(&project), ["d4", "d7"]);
    }

    fn playing_live(app: &mut App, file: &Path) {
        let mut send = |request: serde_json::Value| app.dispatch_json(&request.to_string());
        let offer = send(json!({ "command": "stream_offer",
            "args": { "transport": "tail", "path": file } }))
        .unwrap();
        let streams = send(json!({ "command": "stream_connect",
            "args": { "token": offer["token"] } }))
        .unwrap();
        let spec = json!({
            "specVersion": "0.1",
            "data": { "source": { "kind": "stream", "transport": "tail", "path": file } },
            "substrate": { "time": { "field": "t", "pace": { "secondsPerUnit": 1 } } },
            "tracks": [{ "id": "v", "mark": "tone", "channels": { "pitch": { "field": "v" } } }]
        });
        send(json!({ "command": "spec_set", "args": { "text": spec.to_string() } })).unwrap();
        let id = streams["streams"].as_array().unwrap().last().unwrap()["id"].clone();
        send(json!({ "command": "live_start", "args": { "stream": id } })).unwrap();
        assert!(app.live.is_some());
    }

    /// The worker of a replaced project would go on compiling its data, and the explorer
    /// would refuse filters as if a stream were playing.
    #[test]
    fn b05_t09_new_open_and_recover_stop_live_playback() {
        let dir = TempDir::new("project-live");
        let stream = dir.path().join("live.ndjson");
        std::fs::write(&stream, "{\"t\":0,\"v\":1}\n{\"t\":1,\"v\":2}\n").unwrap();
        let start = || {
            let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
            App::new(config, Arc::new(NullSink)).unwrap()
        };
        let spec = json!({
            "specVersion": "0.1",
            "data": { "source": { "kind": "inline", "values": [{ "v": 1 }] } },
            "tracks": [{ "id": "v", "mark": "tone", "channels": { "pitch": { "field": "v" } } }]
        })
        .to_string();
        let file = dir.path().join("p.sonarithm");
        let mut crashed = start();
        for request in [
            json!({ "command": "spec_set", "args": { "text": spec } }),
            json!({ "command": "project_save_as", "args": { "path": file, "embedData": true } }),
        ] {
            crashed.dispatch_json(&request.to_string()).unwrap();
        }
        assert!(crashed.autosave_now());
        drop(crashed);

        let mut app = start();
        for replace in [
            json!({ "command": "project_new" }),
            json!({ "command": "project_open", "args": { "path": file } }),
            json!({ "command": "project_recover", "args": { "id": 1 } }),
        ] {
            playing_live(&mut app, &stream);
            app.dispatch_json(&replace.to_string()).unwrap();
            assert!(app.live.is_none(), "{replace}");
        }
    }
}
