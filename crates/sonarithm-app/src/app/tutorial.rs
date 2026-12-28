// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The tutorial's project (B07-T01; ADR-0017 "The tutorial"): data and a spec that are built
//! into the app, opened as a project is. It is not the person's work: while
//! [`ProjectState::tutorial`](super::projects::ProjectState) is set it is never autosaved,
//! offered after a crash or asked about.

use sonarithm_audaxis::announce::Announcement;
use sonarithm_core::TableId;
use sonarithm_data::{BundleId, Format, ReadOptions, read_bytes};
use sonarithm_i18n::Args;

use super::App;
use crate::codes;
use crate::ipc::{IpcError, Reply, TutorialData};
use crate::project::{Opened, Project, ProjectDataset};

/// The ID the built-in specs read their dataset by.
const DATASET: &str = "d1";

/// The built-in table of `data`, as JSON, and its spec.
fn files(data: TutorialData) -> (&'static [u8], &'static str) {
    match data {
        TutorialData::Year => (
            include_bytes!("../../tutorial/year.json"),
            include_str!("../../tutorial/year.spec.json"),
        ),
    }
}

impl App {
    /// `tutorial_open`: replaces the session with the tutorial's project. Everything that can
    /// fail comes first, so a failure leaves the session and its autosaves as they were.
    pub(super) fn tutorial_open(&mut self, data: TutorialData) -> Result<Reply, IpcError> {
        let (table, spec) = files(data);
        let options = ReadOptions::new().with_ids(BundleId(1), TableId(1));
        let loaded = read_bytes(table, Format::Json, "tutorial.json", &options)
            .map_err(|err| IpcError::from_diagnostic(&err.to_diagnostic()))?;
        let table = loaded.bundle.primary().cloned().ok_or_else(|| {
            IpcError::new(&codes::BAD_REQUEST, "The tutorial's data has no table.")
        })?;
        let name = self
            .localizer
            .as_ref()
            .and_then(|l| l.format("tutorial-data-year", &Args::new()).ok())
            .unwrap_or_else(|| "Made-up temperatures".to_owned());
        let project = Project {
            name: super::projects::UNTITLED.to_owned(),
            specs: vec![("main".to_owned(), spec.to_owned())],
            active_spec: "main".to_owned(),
            datasets: vec![ProjectDataset::embedded(
                DATASET,
                &name,
                table,
                String::new(),
            )],
            ..Project::default()
        };
        let opened = Opened {
            project,
            warnings: Vec::new(),
        };
        self.load_project(opened, None, &[1]);
        self.project.tutorial = true;
        Ok(self.project_summary())
    }

    /// Says that an edit has made the tutorial's project the person's work: from now on it is
    /// asked about when it is replaced or the window closes.
    pub(super) fn announce_own_tutorial(&self) {
        if let Some(text) = self
            .localizer
            .as_ref()
            .and_then(|l| l.format("tutorial-own", &Args::new()).ok())
        {
            self.transport
                .announce(Announcement::status(text.clone(), text));
        }
    }

    /// Closes the tutorial's project before the person's own data comes in, so that none of
    /// it gets into their project. Nothing happens when the session is not the tutorial's.
    /// Call it once nothing can fail any more. A dataset number taken before it stays free.
    pub(super) fn leave_tutorial(&mut self) {
        if !self.project.tutorial {
            return;
        }
        let next = self.next_dataset;
        self.project_new();
        self.next_dataset = next;
    }
}
