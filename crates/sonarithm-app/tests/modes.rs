// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The mode switch (B05-T06; SDR-36, A11Y-08; ADR-0017 "Mode changes"): the mode is a spec
//! field, so a change is an undoable spec edit; every edit that changes it is announced and
//! logged, and the compiled Score records it. Headless, on the silent null device.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonarithm_app::ipc::{AnnouncementInfo, Event, IpcError};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

const CSV: &str = "day,temp\n1,8.5\n2,9.25\n3,7.0\n4,10.5\n";

struct Harness {
    app: App,
    sink: CollectingSink,
    dir: TempDir,
}

impl Harness {
    fn new(label: &str) -> Self {
        let dir = TempDir::new(label);
        let sink = CollectingSink::new();
        let app = App::new(
            AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null()),
            Arc::new(sink.clone()),
        )
        .unwrap();
        Self { app, sink, dir }
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    /// An open dataset and a spec without a mode (analysis by default).
    fn open(&mut self) {
        let csv = self.dir.path().join("temps.csv");
        std::fs::write(&csv, CSV).unwrap();
        let spec = json!({
            "specVersion": "0.1",
            "data": { "source": { "kind": "dataset", "id": "d1" } },
            "substrate": { "time": { "field": "day" } },
            "tracks": [{ "id": "temp", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }]
        })
        .to_string();
        self.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
        self.ok(&json!({ "command": "spec_set", "args": { "text": spec } }));
    }

    fn set_mode(&mut self, mode: &str) -> Value {
        self.ok(&json!({ "command": "spec_apply", "args": {
            "patch": [{ "op": "add", "path": "/mode", "value": mode }],
            "label": "Set mode" } }))
    }

    /// The announcements so far, waiting up to 5 s for at least `count`.
    fn announcements(&self, count: usize) -> Vec<AnnouncementInfo> {
        let start = Instant::now();
        loop {
            let all: Vec<AnnouncementInfo> = self
                .sink
                .events()
                .into_iter()
                .filter_map(|event| match event {
                    Event::Announcement(info) => Some(info),
                    _ => None,
                })
                .collect();
            if all.len() >= count {
                return all;
            }
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "{count} announcements: {all:?}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn spec_mode(&mut self) -> Value {
        let text = self.ok(&json!({ "command": "spec_get" }))["text"]
            .as_str()
            .unwrap()
            .to_owned();
        serde_json::from_str::<Value>(&text).unwrap()["mode"].clone()
    }
}

#[test]
fn sdr_36_the_mode_round_trips_through_the_spec_and_each_change_is_announced() {
    let mut h = Harness::new("mode-round-trip");
    h.open();
    // Setting the first spec says nothing about its mode.
    std::thread::sleep(Duration::from_millis(100));
    let before = h.announcements(0).len();

    h.set_mode("presentation");
    let said = h.announcements(before + 1)[before].clone();
    assert_eq!(said.speech, "Presentation mode.");
    // The log keeps the full text; without music.quantize it claims no quantization.
    assert_eq!(
        said.display,
        "Presentation mode. Musical settings may change how values sound."
    );
    assert!(!said.assertive);
    assert_eq!(h.spec_mode(), "presentation");
    // The compiled Score records it.
    let report = h.ok(&json!({ "command": "compile" }));
    assert_eq!(report["score"]["mode"], "presentation", "{report}");

    // Undo is the same kind of edit: the old mode is said again.
    let undone = h.ok(&json!({ "command": "history_undo" }));
    assert_eq!(undone["label"], "Set mode");
    let said = h.announcements(before + 2)[before + 1].clone();
    assert_eq!(said.speech, "Analysis mode.");
    assert_eq!(h.spec_mode(), Value::Null);
    h.ok(&json!({ "command": "history_redo" }));
    assert_eq!(
        h.announcements(before + 3)[before + 2].speech,
        "Presentation mode."
    );

    // An edit that leaves the mode alone says nothing.
    h.ok(&json!({ "command": "spec_apply", "args": {
        "patch": [{ "op": "add", "path": "/name", "value": "Temperatures" }],
        "label": null } }));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(h.announcements(0).len(), before + 3);

    // So does a whole new text with another mode, as the spec editor applies it.
    let mut text: Value = serde_json::from_str(
        h.ok(&json!({ "command": "spec_get" }))["text"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    text["mode"] = json!("monitoring");
    h.ok(&json!({ "command": "spec_set", "args": { "text": text.to_string() } }));
    assert_eq!(
        h.announcements(before + 4)[before + 3].speech,
        "Monitoring mode."
    );
}

#[test]
fn sdr_36_presentation_claims_quantized_pitch_only_when_the_spec_asks_for_it() {
    let mut h = Harness::new("mode-quantize");
    h.open();
    std::thread::sleep(Duration::from_millis(100));
    let before = h.announcements(0).len();
    h.ok(&json!({ "command": "modality_toggle", "args": { "modality": "verbosity" } }));
    let before = h.announcements(before + 1).len();
    h.ok(&json!({ "command": "spec_apply", "args": {
        "patch": [
            { "op": "add", "path": "/music", "value": { "quantize": { "scale": "C major pentatonic" } } },
            { "op": "add", "path": "/mode", "value": "presentation" }
        ],
        "label": "Set mode" } }));
    let said = h.announcements(before + 1)[before].clone();
    assert_eq!(
        said.speech,
        "Presentation mode. Pitch is quantized to a scale; values are approximate."
    );
}

/// F-341: `music` is refused outside Presentation (SDR-10), so an edit that changes the mode
/// alone leaves a spec that does not compile. The desktop's edit takes `music` away too, and
/// one Undo brings both back.
#[test]
fn sdr_10_leaving_presentation_takes_the_music_away_in_the_same_edit() {
    let mut h = Harness::new("mode-music");
    h.open();
    h.ok(&json!({ "command": "spec_apply", "args": {
        "patch": [
            { "op": "add", "path": "/music", "value": { "quantize": { "scale": "C major pentatonic" } } },
            { "op": "add", "path": "/mode", "value": "presentation" }
        ],
        "label": "Set mode" } }));
    assert_eq!(h.ok(&json!({ "command": "compile" }))["ok"], true);
    let with_scale = h.ok(&json!({ "command": "spec_get" }))["text"].clone();

    h.set_mode("analysis");
    let refused = h.ok(&json!({ "command": "compile" }));
    assert_eq!(refused["ok"], false);
    let codes: Vec<&Value> = refused["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| &d["code"])
        .collect();
    assert!(codes.contains(&&json!("SNR-SPEC-040")), "{codes:?}");
    h.ok(&json!({ "command": "history_undo" }));

    for first in [
        json!({ "op": "add", "path": "/mode", "value": "analysis" }),
        json!({ "op": "remove", "path": "/mode" }),
    ] {
        h.ok(&json!({ "command": "spec_apply", "args": {
            "patch": [first, { "op": "remove", "path": "/music" }],
            "label": "Set mode" } }));
        assert_eq!(h.ok(&json!({ "command": "compile" }))["ok"], true);
        h.ok(&json!({ "command": "history_undo" }));
        let text = h.ok(&json!({ "command": "spec_get" }))["text"].clone();
        assert_eq!(text, with_scale);
        assert_eq!(h.ok(&json!({ "command": "compile" }))["ok"], true);
    }
}

/// `spec_quick` writes an analysis spec, so replacing a presentation one changes the mode:
/// it is said, as for any other edit, and Undo says the old one again.
#[test]
fn sdr_36_a_quick_spec_says_the_mode_it_changes() {
    let mut h = Harness::new("mode-quick-spec");
    h.open();
    let quick = json!({ "command": "spec_quick",
        "args": { "dataset": "d1", "x": "day", "y": "temp" } });
    std::thread::sleep(Duration::from_millis(100));
    let before = h.announcements(0).len();
    // From analysis to analysis there is nothing to say.
    h.ok(&quick);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(h.announcements(0).len(), before);

    h.set_mode("presentation");
    assert_eq!(
        h.announcements(before + 1)[before].speech,
        "Presentation mode."
    );
    h.ok(&quick);
    assert_eq!(
        h.announcements(before + 2)[before + 1].speech,
        "Analysis mode."
    );
    assert_eq!(h.spec_mode(), Value::Null);
    h.ok(&json!({ "command": "history_undo" }));
    assert_eq!(
        h.announcements(before + 3)[before + 2].speech,
        "Presentation mode."
    );
}
