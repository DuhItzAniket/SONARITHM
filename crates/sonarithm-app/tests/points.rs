// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The correction view's points through the IPC protocol (C02-T11; ADR-0017 "Chart points
//! and edits"): pages of a chart's points with their stable IDs, rows and provenance; a raster
//! chart's image and pixel positions; edits written as RFC-0005 edits through the one write
//! path, undoable, exported and imported back to the same points.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use sonarithm_app::ipc::IpcError;
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

struct Harness {
    app: App,
    dir: TempDir,
}

impl Harness {
    fn new(label: &str) -> Self {
        let dir = TempDir::new(label);
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let app = App::new(config, Arc::new(CollectingSink::new())).unwrap();
        Self { app, dir }
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    /// Opens the corpus Vega-Lite line chart (north, south, east; Jan…Dec) as `d1`.
    fn open_vector(&mut self) {
        let corpus = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../engines/sonarithm-plotsona/tests/corpus/chartjson/vl-line.json");
        let chart = self.dir.path().join("rain.json");
        std::fs::copy(corpus, &chart).unwrap();
        let opened = self.ok(&json!({ "command": "dataset_open", "args": { "path": chart } }));
        assert_eq!(opened["id"], "d1", "{opened}");
    }

    /// Opens the DS-007 raster line chart through its hand calibration as `d1`.
    fn open_raster(&mut self) {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let image = self.dir.path().join("rain.png");
        std::fs::copy(
            manifest.join("../engines/sonarithm-plotsona/tests/corpus/raster/d3-line@1x.png"),
            &image,
        )
        .unwrap();
        let text = std::fs::read_to_string(
            manifest.join("tests/fixtures/raster/d3-line@1x.calibration.json"),
        )
        .unwrap();
        let spec: Value = serde_json::from_str(&text).unwrap();
        let calibration = json!({ "x": spec["axes"]["x"], "y": spec["axes"]["y"] });
        let id =
            self.ok(&json!({ "command": "chart_raster_open", "args": { "path": image } }))["id"]
                .clone();
        let applied = self.ok(&json!({ "command": "chart_calibration_apply", "args": {
            "id": id, "calibration": calibration } }));
        assert_eq!(applied["id"], "d1", "{applied}");
    }

    fn page(&mut self, offset: u32, limit: u32) -> Value {
        self.ok(&json!({ "command": "chart_points", "args": {
            "dataset": "d1", "offset": offset, "limit": limit } }))
    }

    fn all_points(&mut self) -> Vec<Value> {
        let first = self.page(0, 2_000);
        first["points"].as_array().unwrap().clone()
    }

    /// The value point `id` has now, as the view shows it.
    fn y_of(&mut self, id: &str) -> Value {
        self.all_points()
            .into_iter()
            .find(|p| p["id"] == id)
            .map_or(Value::Null, |p| p["y"].clone())
    }

    /// Edits as the view does: with the value it shows.
    fn point_edit(&mut self, mut edit: Value) -> Result<Value, IpcError> {
        if let Some(point) = edit.get("point").and_then(Value::as_str).map(str::to_owned) {
            edit["was"] = self.y_of(&point);
        }
        self.send(
            &json!({ "command": "chart_point_edit", "args": { "dataset": "d1", "edit": edit } }),
        )
    }
}

/// Pages hold the points in table order with their stable IDs, rows, provenance and
/// confidence; the total says how many there are, and a page never exceeds the cap.
#[test]
fn c02_t11_points_come_in_pages_with_their_ids_rows_and_provenance() {
    let mut h = Harness::new("points-pages");
    h.open_vector();
    let first = h.page(0, 5);
    assert_eq!(first["reply"], "chart_points");
    let total = first["total"].as_u64().unwrap();
    assert_eq!(total, 36, "three series of twelve months");
    let points = first["points"].as_array().unwrap();
    assert_eq!(points.len(), 5);
    assert_eq!(points[0]["id"], "north#0");
    assert_eq!(points[0]["row"], 0);
    assert_eq!(points[0]["x"], "Jan");
    assert_eq!(points[0]["provenance"], "exact");
    assert!(
        points.iter().all(|p| p.get("confidence").is_some()),
        "always sent"
    );
    // A vector chart has no image and no pixel positions.
    assert_eq!(first["image"], Value::Null);
    assert_eq!(points[0]["at"], Value::Null);
    assert_eq!(first["editable"], true);
    let later = h.page(34, 10);
    assert_eq!(later["offset"], 34);
    assert_eq!(later["points"].as_array().unwrap().len(), 2);
    assert_eq!(later["points"][0]["row"], 34);
    let capped = h.page(0, 1_000_000);
    assert_eq!(capped["points"].as_array().unwrap().len(), 36);
}

/// A raster chart sends its image with the first page only, and every point's pixel on it
/// through the calibration; its estimates carry their confidence, and the series' lowest
/// stretch is marked as announcements name it.
#[test]
fn c02_t11_a_raster_chart_sends_its_image_once_and_every_points_pixel() {
    let mut h = Harness::new("points-raster");
    h.open_raster();
    let first = h.page(0, 10);
    let image = &first["image"];
    assert!(
        image["image"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,"),
        "{image}"
    );
    assert!(image["widthPx"].as_u64().unwrap() > 0);
    let point = &first["points"][0];
    assert_eq!(point["provenance"], "cv_estimate");
    assert!(point["confidence"].is_number(), "{point}");
    let at = point["at"].as_array().unwrap();
    assert!(at[0].as_f64().unwrap() >= 0.0 && at[1].as_f64().unwrap() >= 0.0);
    assert_eq!(h.page(10, 10)["image"], Value::Null, "the first page only");
    assert!(
        h.all_points().iter().all(|p| p["lowest"].is_boolean()),
        "every point says whether it is in the stretch"
    );
}

/// An edit is written as an RFC-0005 edit, its guard and history from the point's current
/// value, and applied through `corrections_apply`: the point is user-edited, the change is
/// undoable, and an unknown point is refused with `SNR-APP-097`.
#[test]
fn c02_t11_an_edit_goes_through_the_one_write_path() {
    let mut h = Harness::new("points-edit");
    h.open_vector();
    let moved = h
        .point_edit(json!({ "op": "move", "point": "north#0", "y": 99.5 }))
        .unwrap();
    assert_eq!(moved["reply"], "corrections");
    assert_eq!(moved["notApplied"], json!([]), "{moved}");
    let file: Value = serde_json::from_str(moved["text"].as_str().unwrap()).unwrap();
    let edit = &file["edits"][0];
    assert_eq!(edit["op"], "move");
    assert_eq!(edit["id"], "e1");
    assert_eq!(edit["series"], "north");
    assert_eq!(edit["point"], 0);
    assert_eq!(edit["before"]["class"], "exact");
    assert!(edit["was"]["y"].is_number(), "{edit}");
    let after = h.all_points();
    let north0 = after.iter().find(|p| p["id"] == "north#0").unwrap();
    assert_eq!(north0["y"], 99.5);
    assert_eq!(north0["provenance"], "user_edited");
    assert_eq!(north0["confidence"], Value::Null);
    // Added and deleted points keep every other point's ID.
    h.point_edit(json!({ "op": "add", "series": "south", "x": "Dec", "y": 1.0 }))
        .unwrap();
    h.point_edit(json!({ "op": "delete", "point": "south#0" }))
        .unwrap();
    let ids: Vec<String> = h
        .all_points()
        .iter()
        .map(|p| p["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(ids.contains(&"+e2".to_owned()), "{ids:?}");
    assert!(!ids.contains(&"south#0".to_owned()));
    assert!(ids.contains(&"south#1".to_owned()));
    let undone = h.ok(&json!({ "command": "history_undo" }));
    assert_eq!(undone["corrections"]["edits"], 2, "{undone}");
    let err = h
        .point_edit(json!({ "op": "delete", "point": "north#99" }))
        .unwrap_err();
    assert_eq!(err.code, "SNR-APP-097", "{err}");
}

/// The #517 review of C02-T11, the scenario as found: add a point, undo, add again. The
/// second point gets a new ID (`+e2`, never the undone `+e1`), and a stale row still naming
/// `+e1` cannot delete it. A stale value is refused too (`SNR-APP-098`).
#[test]
fn c02_t11_an_undone_edit_id_is_never_reused_and_stale_rows_change_nothing() {
    let mut h = Harness::new("points-stale");
    h.open_vector();
    h.point_edit(json!({ "op": "add", "series": "south", "x": "Dec", "y": 1.0 }))
        .unwrap();
    assert_ne!(h.y_of("+e1"), Value::Null, "the first added point");
    h.ok(&json!({ "command": "history_undo" }));
    assert_eq!(h.y_of("+e1"), Value::Null, "undone");
    h.point_edit(json!({ "op": "add", "series": "south", "x": "Dec", "y": 2.0 }))
        .unwrap();
    assert_eq!(h.y_of("+e1"), Value::Null, "the undone ID is not reused");
    assert_eq!(h.y_of("+e2"), json!(2.0));
    // A view still showing `+e1` deletes nothing.
    let err = h
        .send(
            &json!({ "command": "chart_point_edit", "args": { "dataset": "d1",
            "edit": { "op": "delete", "point": "+e1", "was": 1.0 } } }),
        )
        .unwrap_err();
    assert_eq!(err.code, "SNR-APP-097", "{err}");
    assert_eq!(h.y_of("+e2"), json!(2.0), "the new point is untouched");
    // A view showing an old value changes nothing either.
    let stale = h.y_of("north#0");
    h.point_edit(json!({ "op": "move", "point": "north#0", "y": 7.0 }))
        .unwrap();
    let err = h
        .send(
            &json!({ "command": "chart_point_edit", "args": { "dataset": "d1",
            "edit": { "op": "delete", "point": "north#0", "was": stale } } }),
        )
        .unwrap_err();
    assert_eq!(err.code, "SNR-APP-098", "{err}");
    assert_eq!(h.y_of("north#0"), json!(7.0));
}

/// The round trip the coordinator asked for: edit, undo, redo, export, and import into a
/// fresh session gives the same points.
#[test]
fn c02_t11_edit_undo_export_import_gives_the_same_points() {
    let mut h = Harness::new("points-trip");
    h.open_vector();
    h.point_edit(json!({ "op": "move", "point": "east#3", "y": 12.25 }))
        .unwrap();
    h.point_edit(json!({ "op": "delete", "point": "north#5" }))
        .unwrap();
    h.ok(&json!({ "command": "history_undo" }));
    h.ok(&json!({ "command": "history_redo" }));
    let expected = h.all_points();
    let file = h.dir.path().join("corrections.json");
    h.ok(&json!({ "command": "corrections_export", "args": { "dataset": "d1", "path": file } }));
    let mut fresh = Harness::new("points-trip-fresh");
    fresh.open_vector();
    let copied = fresh.dir.path().join("corrections.json");
    std::fs::copy(&file, &copied).unwrap();
    fresh.ok(&json!({ "command": "corrections_import", "args": {
        "dataset": "d1", "path": copied, "confirm": true } }));
    assert_eq!(fresh.all_points(), expected);
}

/// The cross-lane review of C02-T11: an export never replaces a file unasked. With
/// `overwrite: false` an existing file is refused (`SNR-APP-023`, its name only) and left as
/// it was; with `overwrite: true`, or no flag (callers that asked already), it is replaced.
#[test]
fn c02_t11_a_corrections_export_never_replaces_a_file_unasked() {
    let mut h = Harness::new("points-export-overwrite");
    h.open_vector();
    let file = h.dir.path().join("corrections.json");
    std::fs::write(&file, "keep me").unwrap();
    let export = |overwrite: Option<bool>| {
        let mut args = json!({ "dataset": "d1", "path": file });
        if let Some(overwrite) = overwrite {
            args["overwrite"] = json!(overwrite);
        }
        json!({ "command": "corrections_export", "args": args })
    };
    let err = h.send(&export(Some(false))).unwrap_err();
    assert_eq!(err.code, "SNR-APP-023", "{err}");
    assert_eq!(err.message, "corrections.json already exists.");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "keep me");
    h.ok(&export(Some(true)));
    assert_ne!(std::fs::read_to_string(&file).unwrap(), "keep me");
    std::fs::write(&file, "keep me").unwrap();
    h.ok(&export(None));
    assert_ne!(
        std::fs::read_to_string(&file).unwrap(),
        "keep me",
        "the default replaces"
    );
    // A new file is written either way.
    let fresh = h.dir.path().join("fresh.json");
    h.ok(&json!({ "command": "corrections_export", "args": {
        "dataset": "d1", "path": fresh, "overwrite": false } }));
    assert!(fresh.exists());
}
