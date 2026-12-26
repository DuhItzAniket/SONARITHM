// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The one cursor (B04-T06; A11Y-10, A11Y-11, ADR-0017 "Cursor"): every move goes out as a
//! `cursor` event; a move from the table is not spoken, a plot move is; the cursor follows
//! the data under it when a dataset closes, is replaced, corrected or undone.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonarithm_app::ipc::{CursorState, Event, IpcError};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

const CSV: &str = "day,temp\n1,8.5\n2,9.25\n3,7.0\n";

struct Harness {
    app: App,
    sink: CollectingSink,
    dir: TempDir,
}

impl Harness {
    fn new(label: &str) -> Self {
        let dir = TempDir::new(label);
        let sink = CollectingSink::new();
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let app = App::new(config, Arc::new(sink.clone())).unwrap();
        Self { app, sink, dir }
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    fn open_csv(&mut self) {
        let csv = self.dir.path().join("temps.csv");
        std::fs::write(&csv, CSV).unwrap();
        self.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
    }

    fn compile(&mut self) {
        let spec = json!({
            "specVersion": "0.1",
            "data": { "source": { "kind": "dataset", "id": "d1" } },
            "substrate": { "time": { "field": "day" } },
            "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }]
        })
        .to_string();
        self.ok(&json!({ "command": "spec_set", "args": { "text": spec } }));
        let report = self.ok(&json!({ "command": "compile" }));
        assert_eq!(report["ok"], true, "{report}");
    }

    fn set(&mut self, row: u64, origin: &str) -> Value {
        self.ok(&json!({ "command": "cursor_set", "args": { "dataset": "d1", "row": row, "origin": origin } }))
    }

    /// Opens the corpus Vega-Lite line chart (north, south, east; Jan…Dec) as `d1`.
    fn open_chart(&mut self) -> Value {
        let corpus = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../engines/sonarithm-plotsona/tests/corpus/chartjson/vl-line.json");
        let chart = self.dir.path().join("rain.json");
        std::fs::copy(corpus, &chart).unwrap();
        self.ok(&json!({ "command": "dataset_open", "args": { "path": chart } }))
    }

    /// The chart's points now, in table order.
    fn points(&mut self) -> Vec<Value> {
        let page = self.ok(&json!({ "command": "chart_points", "args": {
            "dataset": "d1", "offset": 0, "limit": 2_000 } }));
        page["points"].as_array().unwrap().clone()
    }

    fn ids(&mut self) -> Vec<String> {
        self.points()
            .iter()
            .map(|p| p["id"].as_str().unwrap().to_owned())
            .collect()
    }

    fn row_of(&mut self, id: &str) -> u64 {
        let at = self.ids().iter().position(|other| other == id);
        u64::try_from(at.unwrap_or_else(|| panic!("no point {id}"))).unwrap()
    }

    /// Puts the cursor on point `id` as the Points view does, and gives the reply.
    fn on_point(&mut self, id: &str) -> Value {
        let row = self.row_of(id);
        self.set(row, "table")
    }

    /// The ID of the point the cursor is on, by the row the app core reports.
    fn point(&mut self) -> Option<String> {
        let row = self.ok(&json!({ "command": "cursor_get" }))["row"].as_u64()?;
        self.ids().get(usize::try_from(row).unwrap()).cloned()
    }

    /// A correction as the Points view makes it, with the value it shows.
    fn correct(&mut self, mut edit: Value) {
        if let Some(id) = edit["point"].as_str().map(str::to_owned) {
            let row = usize::try_from(self.row_of(&id)).unwrap();
            edit["was"] = self.points()[row]["y"].clone();
        }
        let reply = self.ok(&json!({ "command": "chart_point_edit", "args": {
            "dataset": "d1", "edit": edit } }));
        assert_eq!(reply["notApplied"], json!([]), "{reply}");
    }

    fn undo(&mut self) {
        self.ok(&json!({ "command": "history_undo" }));
    }

    fn redo(&mut self) {
        self.ok(&json!({ "command": "history_redo" }));
    }

    /// The `cursor` events so far.
    fn cursors(&self) -> Vec<CursorState> {
        self.sink
            .events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Cursor(state) => Some(state),
                _ => None,
            })
            .collect()
    }

    fn last_cursor(&self) -> CursorState {
        self.cursors()
            .pop()
            .unwrap_or_else(|| panic!("no cursor event"))
    }

    fn announcements(&self) -> usize {
        self.sink
            .events()
            .iter()
            .filter(|event| matches!(event, Event::Announcement(_)))
            .count()
    }
}

#[test]
fn b04_t06_a_table_move_sends_the_cursor_and_is_not_spoken() {
    let mut h = Harness::new("cursor-table");
    h.open_csv();
    let reply = h.set(1, "table");
    assert_eq!(reply["reply"], "cursor");
    assert_eq!(reply["dataset"], "d1");
    assert_eq!(reply["row"], 1);
    assert_eq!(reply["origin"], "table");
    // No Score yet: the path is the dataset alone, and there is no point node.
    assert_eq!(
        reply["path"],
        json!([{ "level": "dataset", "label": "temps.csv" }])
    );
    assert_eq!(reply["node"], Value::Null);
    let event = h.last_cursor();
    assert_eq!(serde_json::to_value(&event).unwrap()["seq"], reply["seq"]);
    assert_eq!(event.row, Some(1));
    let got = h.ok(&json!({ "command": "cursor_get" }));
    assert_eq!(got["row"], 1);
    assert_eq!(got["seq"], reply["seq"]);
    // The screen reader reads the focused row; SONARITHM says nothing more (OD-30). Any
    // speech would come within the cue hold; wait past it (#528).
    std::thread::sleep(sonarithm_app::testing::cue_hold() + Duration::from_millis(200));
    assert_eq!(h.announcements(), 0);
}

#[test]
fn b04_t06_a_plot_move_on_a_point_has_its_path_and_is_announced() {
    let mut h = Harness::new("cursor-plot");
    h.open_csv();
    h.set(2, "table");
    // A compile makes the row a point: the cursor event follows, with no origin.
    h.compile();
    let after_compile = h.last_cursor();
    assert!(after_compile.node.is_some(), "{after_compile:?}");
    assert_eq!(after_compile.origin, None);
    assert_eq!(after_compile.x, Some(3.0));
    let path = serde_json::to_value(&after_compile.path).unwrap();
    let levels: Vec<&str> = path
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["level"].as_str().unwrap())
        .collect();
    assert_eq!(levels.first(), Some(&"dataset"));
    assert_eq!(levels.last(), Some(&"point"));
    assert!(levels.contains(&"series"), "{levels:?}");
    assert_eq!(path.as_array().unwrap().last().unwrap()["label"], "3");

    let before = h.announcements();
    let reply = h.set(0, "plot");
    assert_eq!(reply["x"], 1.0);
    let start = Instant::now();
    while h.announcements() == before {
        assert!(start.elapsed() < Duration::from_secs(5), "no announcement");
        std::thread::sleep(Duration::from_millis(10));
    }
    // A table move on a point stays silent.
    let spoken = h.announcements();
    h.set(1, "table");
    std::thread::sleep(sonarithm_app::testing::cue_hold() + Duration::from_millis(200));
    assert_eq!(h.announcements(), spoken);
}

#[test]
fn b04_t06_a_row_outside_the_dataset_is_refused() {
    let mut h = Harness::new("cursor-range");
    h.open_csv();
    let err = h
        .send(&json!({ "command": "cursor_set", "args": { "dataset": "d1", "row": 3, "origin": "table" } }))
        .unwrap_err();
    assert_eq!(err.code, "SNR-APP-087");
    let err = h
        .send(&json!({ "command": "cursor_set", "args": { "dataset": "d9", "row": 0, "origin": "plot" } }))
        .unwrap_err();
    assert_eq!(err.code, "SNR-APP-002");
    assert_eq!(h.cursors(), Vec::new());
}

#[test]
fn b04_t06_closing_or_replacing_the_dataset_clears_the_cursor() {
    let mut h = Harness::new("cursor-clear");
    h.open_csv();
    h.set(2, "table");
    h.ok(&json!({ "command": "dataset_close", "args": { "id": "d1" } }));
    let cleared = h.last_cursor();
    assert_eq!((cleared.dataset, cleared.row), (None, None));
    assert_eq!(cleared.origin, None);

    // A new project replaces every dataset, even one with the same ID.
    h.open_csv();
    let opened = h.ok(&json!({ "command": "dataset_list" }));
    let id = opened["datasets"][0]["id"].as_str().unwrap().to_owned();
    h.ok(
        &json!({ "command": "cursor_set", "args": { "dataset": id, "row": 1, "origin": "table" } }),
    );
    h.ok(&json!({ "command": "project_new" }));
    let cleared = h.last_cursor();
    assert_eq!((cleared.dataset, cleared.row), (None, None));
}

#[test]
fn b04_t06_corrections_and_undo_clamp_the_cursor() {
    let mut h = Harness::new("cursor-clamp");
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../engines/sonarithm-plotsona/tests/corpus/chartjson/vl-line.json");
    let chart = h.dir.path().join("rain.json");
    std::fs::copy(corpus, &chart).unwrap();
    h.ok(&json!({ "command": "dataset_open", "args": { "path": chart } }));
    let apply = |h: &mut Harness, edit: Value| {
        h.ok(&json!({ "command": "corrections_apply", "args": {
            "dataset": "d1", "label": "Correct", "patch": [{ "op": "add", "path": "/edits/-", "value": edit }]
        }}))
    };
    let rows = h.ok(&json!({ "command": "corrections_get", "args": { "dataset": "d1" } }))["summary"]["rows"]
        .as_u64()
        .unwrap();

    // Corrected: a deleted point leaves one row fewer, so the cursor on the last row clamps.
    h.set(rows - 1, "table");
    apply(
        &mut h,
        json!({ "op": "delete", "id": "e1", "series": "south", "point": 1,
                "was": { "x": "Feb" }, "before": { "class": "exact" } }),
    );
    let clamped = h.last_cursor();
    assert_eq!(clamped.row, Some(rows - 2), "{clamped:?}");
    assert_eq!(clamped.origin, None);

    // Undone: an added point is taken away again, so the cursor on it clamps too.
    apply(
        &mut h,
        json!({ "op": "add", "id": "e2", "series": "east", "to": { "x": "Jan", "y": 50.0 } }),
    );
    h.set(rows - 1, "table");
    h.ok(&json!({ "command": "history_undo" }));
    let clamped = h.last_cursor();
    assert_eq!(clamped.row, Some(rows - 2), "{clamped:?}");
}

/// F-246: the cursor stays on its point, by the point's ID, through every kind of correction,
/// whatever row the point is on afterwards, and one event with no origin says the new row.
#[test]
fn f246_the_cursor_stays_on_its_point_through_every_correction() {
    let mut h = Harness::new("cursor-follows-point");
    h.open_chart();
    let before = h.row_of("south#3");
    h.on_point("south#3");
    let stays = |h: &mut Harness, what: &str| {
        assert_eq!(h.point().as_deref(), Some("south#3"), "{what}");
    };

    // An edit of the point itself, and of another.
    h.correct(json!({ "op": "move", "point": "south#3", "y": 50.0 }));
    stays(&mut h, "its own value changed");
    h.correct(json!({ "op": "move", "point": "north#2", "y": 51.0 }));
    stays(&mut h, "another value changed");

    // A delete above it: one row less, one event.
    let events = h.cursors().len();
    h.correct(json!({ "op": "delete", "point": "north#0" }));
    stays(&mut h, "a point above it deleted");
    assert_eq!(h.row_of("south#3"), before - 1);
    assert_eq!(h.cursors().len(), events + 1);
    let moved = h.last_cursor();
    assert_eq!(moved.row, Some(before - 1), "{moved:?}");
    assert_eq!(moved.origin, None, "the app core moved it, nobody else");

    h.undo();
    stays(&mut h, "the delete undone");
    assert_eq!(h.last_cursor().row, Some(before));
    h.redo();
    stays(&mut h, "the delete redone");
    assert_eq!(h.last_cursor().row, Some(before - 1));

    // A point added above it (north is the first series), undone and redone.
    h.correct(json!({ "op": "add", "series": "north", "x": "Dec", "y": 1.0 }));
    stays(&mut h, "a point added above it");
    assert_eq!(h.row_of("south#3"), before);
    h.undo();
    stays(&mut h, "the add undone");
    h.redo();
    stays(&mut h, "the add redone");
}

/// F-246: an import keeps the cursor on its point too, and so does its undo; a preview moves
/// nothing.
#[test]
fn f246_an_import_keeps_the_cursor_on_its_point() {
    let mut other = Harness::new("cursor-import-from");
    other.open_chart();
    other.correct(json!({ "op": "delete", "point": "north#0" }));
    other.correct(json!({ "op": "delete", "point": "north#1" }));
    let file = other.dir.path().join("corrections.json");
    other
        .ok(&json!({ "command": "corrections_export", "args": { "dataset": "d1", "path": file } }));

    let mut h = Harness::new("cursor-import");
    h.open_chart();
    let copied = h.dir.path().join("corrections.json");
    std::fs::copy(&file, &copied).unwrap();
    let before = h.row_of("south#3");
    h.on_point("south#3");
    let import = |confirm: bool| {
        json!({ "command": "corrections_import", "args": {
            "dataset": "d1", "path": copied, "confirm": confirm } })
    };
    let events = h.cursors().len();
    h.ok(&import(false));
    assert_eq!(h.cursors().len(), events, "a preview changes nothing");
    h.ok(&import(true));
    assert_eq!(h.point().as_deref(), Some("south#3"));
    assert_eq!(h.last_cursor().row, Some(before - 2));
    h.undo();
    assert_eq!(h.point().as_deref(), Some("south#3"));
    assert_eq!(h.last_cursor().row, Some(before));
}

/// F-246: a point that is gone gives way to the next one in the table, which now has its row
/// number, so the event must come although the row is the same; to the previous one when it
/// was the last. Undoing the delete does not take the cursor back.
#[test]
fn f246_the_neighbour_takes_the_cursor_of_a_point_that_is_gone() {
    let mut h = Harness::new("cursor-neighbour");
    h.open_chart();
    let row = h.row_of("south#3");
    h.on_point("south#3");
    let events = h.cursors().len();
    h.correct(json!({ "op": "delete", "point": "south#3" }));
    assert_eq!(h.point().as_deref(), Some("south#4"));
    assert_eq!(
        h.cursors().len(),
        events + 1,
        "told, on the same row number"
    );
    let moved = h.last_cursor();
    assert_eq!((moved.row, moved.origin), (Some(row), None), "{moved:?}");
    h.undo();
    assert_eq!(h.point().as_deref(), Some("south#4"));
    assert_eq!(h.last_cursor().row, Some(row + 1));

    // The table's last point: the one before it.
    let ids = h.ids();
    let (last, before) = (ids[ids.len() - 1].clone(), ids[ids.len() - 2].clone());
    h.on_point(&last);
    h.correct(json!({ "op": "delete", "point": last }));
    assert_eq!(h.point(), Some(before));

    // An added point taken away by an undo: its neighbour, as after a delete.
    h.correct(json!({ "op": "add", "series": "north", "x": "Dec", "y": 1.0 }));
    let ids = h.ids();
    let at = ids.iter().position(|id| id.starts_with("+e")).unwrap();
    let (added, next) = (ids[at].clone(), ids[at + 1].clone());
    h.on_point(&added);
    h.undo();
    assert_eq!(h.point(), Some(next));
}

/// F-246: a correction does not compile, so the explorer still walks the Score of the old
/// rows. The node, its path and its cue are the point's all the same, and the row an explorer
/// move reports is the point's row now. A point deleted since has no row, and one added since
/// has no node, never a neighbour's.
#[test]
fn f246_the_explorer_and_the_rows_name_one_point_before_the_next_compile() {
    let mut h = Harness::new("cursor-scored-rows");
    let opened = h.open_chart();
    h.ok(&json!({ "command": "spec_set", "args": { "text": opened["chartSpec"] } }));
    let report = h.ok(&json!({ "command": "compile" }));
    assert_eq!(report["ok"], true, "{report}");
    let fourth = h.on_point("south#4");
    let third = h.on_point("south#3");
    assert!(third["node"].is_u64() && fourth["node"].is_u64(), "{third}");
    assert_ne!(third["node"], fourth["node"]);

    h.correct(json!({ "op": "delete", "point": "north#0" }));
    let after = h.ok(&json!({ "command": "cursor_get" }));
    assert_eq!(after["node"], third["node"], "{after}");
    assert_eq!(after["path"], third["path"], "{after}");
    // A row chosen now is looked up as the point it is, not as the row number it has.
    let chosen = h.on_point("south#4");
    assert_eq!(chosen["node"], fourth["node"], "{chosen}");
    assert_eq!(chosen["path"], fourth["path"], "{chosen}");
    // And the explorer's own move reports the row the point is on now.
    h.on_point("south#3");
    let next = json!({ "command": "nav_move", "args": { "verb": { "verb": "next" } } });
    let moved = h.ok(&next);
    assert_eq!(moved["cursor"]["node"], fourth["node"], "{moved}");
    assert_eq!(moved["cursor"]["row"], h.row_of("south#4"), "{moved}");

    // Deleted since the compile: the Score still has the point, the table does not.
    h.on_point("south#3");
    h.correct(json!({ "op": "delete", "point": "south#4" }));
    let moved = h.ok(&next);
    assert_eq!(moved["cursor"]["node"], fourth["node"], "{moved}");
    assert_eq!(moved["cursor"]["row"], Value::Null, "{moved}");

    // Added since the compile: in the table, not yet in the Score; a compile places it.
    h.correct(json!({ "op": "add", "series": "south", "x": "Dec", "y": 1.0 }));
    let added = h.ids().into_iter().find(|id| id.starts_with("+e")).unwrap();
    let chosen = h.on_point(&added);
    assert_eq!(chosen["node"], Value::Null, "{chosen}");
    h.ok(&json!({ "command": "compile" }));
    assert_eq!(h.point(), Some(added));
    assert!(h.last_cursor().node.is_some());
}

/// F-246: the view that made the correction says it; the cursor following says nothing more.
#[test]
fn f246_the_cursor_following_a_correction_is_not_spoken() {
    let mut h = Harness::new("cursor-follows-quietly");
    h.open_chart();
    // The extraction summary is said once at the open (C01-T13).
    let start = Instant::now();
    while h.announcements() < 1 {
        assert!(start.elapsed() < Duration::from_secs(5), "no summary");
        std::thread::sleep(Duration::from_millis(10));
    }
    h.on_point("south#3");
    h.correct(json!({ "op": "delete", "point": "south#3" }));
    h.undo();
    std::thread::sleep(sonarithm_app::testing::cue_hold() + Duration::from_millis(200));
    assert_eq!(h.announcements(), 1);
}
