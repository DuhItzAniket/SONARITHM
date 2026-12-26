// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Chart import in the desktop app (C01-T13; ADR-0017 "Opening files"): opening a chart
//! file replies with the extraction summary and the spec that plays it through its
//! chart-type template, reading the dataset by its ID and never by a path (rule 9). The UI
//! applies that spec with `spec_set`; compiled, it gives the explorer its tree.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonarithm_app::ipc::{Event, IpcError};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

struct Harness {
    app: App,
    sink: Arc<CollectingSink>,
    dir: TempDir,
}

impl Harness {
    fn new(label: &str) -> Self {
        let dir = TempDir::new(label);
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let sink = Arc::new(CollectingSink::new());
        let app = App::new(config, sink.clone()).unwrap();
        Self { app, sink, dir }
    }

    /// What the app core has said, once the transport thread has said `count` things.
    fn said(&self, count: usize) -> Vec<String> {
        let start = Instant::now();
        loop {
            let said: Vec<String> = self
                .sink
                .events()
                .into_iter()
                .filter_map(|event| match event {
                    Event::Announcement(info) => Some(info.speech),
                    _ => None,
                })
                .collect();
            if said.len() >= count || start.elapsed() > Duration::from_secs(5) {
                return said;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    /// Opens the corpus Vega-Lite line chart (north, south, east; Jan…Dec).
    fn open_chart(&mut self) -> Value {
        let corpus = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../engines/sonarithm-plotsona/tests/corpus/chartjson/vl-line.json");
        let chart = self.dir.path().join("rain.json");
        std::fs::copy(corpus, &chart).unwrap();
        self.ok(&json!({ "command": "dataset_open", "args": { "path": chart } }))
    }
}

/// Whether `text` holds an absolute path: a drive letter (`C:\` or `C:/`), a UNC or root
/// path inside a string, or the test's own folder.
fn has_absolute_path(text: &str, dir: &Path) -> bool {
    let drive = text
        .as_bytes()
        .windows(3)
        .any(|w| w[0].is_ascii_alphabetic() && w[1] == b':' && (w[2] == b'\\' || w[2] == b'/'));
    drive
        || text.contains("\"/")
        || text.contains("\"\\\\")
        || text.contains(&*dir.to_string_lossy())
}

/// F-254: a file whose numbers could be read two ways says so when it opens, with the
/// column and what to do, because the app has no setting for it. Other data says nothing.
#[test]
fn f_254_a_file_with_unsettled_numbers_says_what_to_do() {
    let mut h = Harness::new("unsettled-numbers");
    let plain = h.dir.path().join("plain.csv");
    std::fs::write(&plain, "t;temp\n1;1234\n2;950\n").unwrap();
    h.ok(&json!({ "command": "dataset_open", "args": { "path": plain } }));
    let file = h.dir.path().join("log.csv");
    std::fs::write(&file, "t;temp;flow\n1;1,234;5,125\n2;950;6\n").unwrap();
    let opened = h.ok(&json!({ "command": "dataset_open", "args": { "path": file } }));
    assert_eq!(opened["fields"][1]["dataType"], "Utf8", "{opened}");
    assert_eq!(
        h.said(1),
        [
            "In log.csv, numbers in temp and one more column such as 1,234 could mean 1234 or 1.234, so SONARITHM keeps them as text. To hear them, write them in the file as 1234 or 1.234, then open the file again."
        ]
    );
}

/// The reply that opens a chart carries the summary (`SNR-ENG-385`) and the template spec,
/// whose source is the dataset by its ID, with no path in it at all (rule 9).
#[test]
fn c01_t13_a_chart_opens_with_its_summary_and_a_template_spec_without_paths() {
    let mut h = Harness::new("chart-import");
    let opened = h.open_chart();
    assert_eq!(opened["reply"], "dataset", "{opened}");
    assert!(
        opened["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "SNR-ENG-385"),
        "{opened}"
    );
    let text = opened["chartSpec"].as_str().unwrap();
    let spec: Value = serde_json::from_str(text).unwrap();
    assert_eq!(
        spec["data"]["source"],
        json!({ "kind": "dataset", "id": "d1" })
    );
    assert!(!has_absolute_path(text, h.dir.path()), "{text}");
    // The session's own summary keeps no template: the list carries none.
    let list = h.ok(&json!({ "command": "dataset_list" }));
    assert_eq!(list["datasets"][0]["chartSpec"], Value::Null, "{list}");
}

/// Applied with `spec_set` and compiled, the template gives the explorer its tree.
#[test]
fn c01_t13_the_template_compiles_and_the_explorer_has_a_tree() {
    let mut h = Harness::new("chart-import-explorer");
    let opened = h.open_chart();
    let text = opened["chartSpec"].as_str().unwrap().to_owned();
    h.ok(&json!({ "command": "spec_set", "args": { "text": text } }));
    let report = h.ok(&json!({ "command": "compile" }));
    assert_eq!(report["ok"], true, "{report}");
    // Without a tree this is `SNR-APP-090`; with one, the explorer says where it is.
    let here = h.ok(&json!({ "command": "nav_where" }));
    assert_eq!(here["reply"], "announce", "{here}");
}

/// The summary is said by the app core, so it is kept in the announcement history (A11Y-24):
/// once, with the words of the reply's `SNR-ENG-385`.
#[test]
fn c01_t13_the_extraction_summary_is_said_once_and_kept_in_the_history() {
    let mut h = Harness::new("chart-import-said");
    let opened = h.open_chart();
    let summary = opened["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "SNR-ENG-385")
        .unwrap()["message"]
        .as_str()
        .unwrap()
        .to_owned();
    let said = h.said(1);
    assert_eq!(said, vec![summary]);
}

/// A data file has no template, and opening it says nothing.
#[test]
fn c01_t13_a_data_file_has_no_chart_spec() {
    let mut h = Harness::new("chart-import-data");
    let csv = h.dir.path().join("temps.csv");
    std::fs::write(&csv, "day,temp\n1,10\n2,12\n").unwrap();
    let opened = h.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
    assert_eq!(opened["chartSpec"], Value::Null, "{opened}");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(h.said(0), Vec::<String>::new());
}

#[test]
fn c01_t13_the_path_check_finds_drive_letters_and_roots() {
    let dir = Path::new("nowhere");
    assert!(has_absolute_path("\"C:\\data\\rain.json\"", dir));
    assert!(has_absolute_path("\"d:/rain.json\"", dir));
    assert!(has_absolute_path("\"/home/rain.json\"", dir));
    assert!(!has_absolute_path(
        "{ \"id\": \"d1\", \"time\": \"12:30\" }",
        dir
    ));
}
