// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Values that are there are never called missing, and never met with silence (B04-T09,
//! F-330; A11Y-08, A11Y-10): dates beyond the calendar compile with the spoken legend, and
//! have a text in the explorer, in "where am I", on the braille line and in a description.
//! The data come from a Parquet file, whose columns have types that no text file has.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use arrow_array::{
    ArrayRef, BinaryArray, Date32Array, Decimal128Array, Float64Array, RecordBatch,
    TimestampMillisecondArray, UInt64Array,
};
use serde_json::{Value, json};
use sonarithm_app::ipc::binary::{Values, View};
use sonarithm_app::ipc::{Event, Request};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};
use sonarithm_core::TableId;
use sonarithm_data::Table;
use sonarithm_data::source::write_parquet;

/// 9999-12-31, the usual "no end", and the day after it.
const LAST: i32 = 2_932_896;

/// Four rows. `day` and `at` ascend and pass the end of the calendar; `level` has no value
/// in the second row, and `open` is infinite in the last.
fn file(dir: &Path) -> PathBuf {
    let columns: [(&str, ArrayRef); 7] = [
        (
            "day",
            Arc::new(Date32Array::from(vec![20_648, LAST, LAST + 1, i32::MAX])),
        ),
        (
            "at",
            Arc::new(TimestampMillisecondArray::from(vec![
                0,
                253_402_300_799_000,
                253_402_300_800_000,
                i64::MAX,
            ])),
        ),
        (
            "level",
            Arc::new(Float64Array::from(vec![
                Some(1.0),
                None,
                Some(5.0),
                Some(3.0),
            ])),
        ),
        (
            "open",
            Arc::new(Float64Array::from(vec![1.0, 2.0, 3.0, f64::INFINITY])),
        ),
        (
            "price",
            Arc::new(
                Decimal128Array::from(vec![Some(123_450), None, Some(-5), Some(700)])
                    .with_precision_and_scale(10, 2)
                    .unwrap(),
            ),
        ),
        (
            "id",
            Arc::new(UInt64Array::from(vec![
                Some(7),
                None,
                Some(u64::MAX),
                Some(8),
            ])),
        ),
        (
            "raw",
            Arc::new(BinaryArray::from_opt_vec(vec![
                Some(b"a"),
                None,
                Some(b"b"),
                Some(b"c"),
            ])),
        ),
    ];
    let batch = RecordBatch::try_from_iter_with_nullable(
        columns
            .into_iter()
            .map(|(name, column)| (name, column, true)),
    )
    .unwrap();
    let table = Table::from_batch(TableId(1), "typed", batch);
    let path = dir.join("typed.parquet");
    std::fs::write(&path, write_parquet(&table).unwrap()).unwrap();
    path
}

struct Harness {
    app: App,
    sink: CollectingSink,
    _dir: TempDir,
}

impl Harness {
    fn new(label: &str) -> Self {
        let dir = TempDir::new(label);
        let sink = CollectingSink::new();
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let app = App::new(config, Arc::new(sink.clone())).unwrap();
        let path = file(dir.path());
        let mut h = Self {
            app,
            sink,
            _dir: dir,
        };
        h.ok(&json!({ "command": "dataset_open", "args": { "path": path } }));
        h
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.app
            .dispatch_json(&request.to_string())
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    /// Compiles `level` over `time`, with the spoken legend, as by default.
    fn compile(&mut self, time: &str) {
        let spec = json!({
            "specVersion": "0.1",
            "data": { "source": { "kind": "dataset", "id": "d1" } },
            "substrate": { "time": { "field": time } },
            "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "level" } } }]
        });
        self.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
        let report = self.ok(&json!({ "command": "compile" }));
        assert_eq!(report["ok"], true, "{report}");
    }

    fn said(&self) -> Vec<String> {
        let events = self.sink.events().into_iter();
        events
            .filter_map(|event| match event {
                Event::Announcement(info) => Some(info.speech),
                _ => None,
            })
            .collect()
    }

    /// What `request` makes the app say. It must say something.
    fn hear(&mut self, request: &Value) -> (Value, String) {
        let before = self.said().len();
        let reply = self.ok(request);
        let start = Instant::now();
        loop {
            if let Some(text) = self.said().get(before) {
                return (reply, text.clone());
            }
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "silence after {request}: {reply}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A verb that moves to a point: what is said, the braille line and the point's name in
    /// the breadcrumb.
    fn step(&mut self, verb: &str) -> (String, String, String) {
        let (reply, said) =
            self.hear(&json!({ "command": "nav_move", "args": { "verb": { "verb": verb } } }));
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let path = reply["cursor"]["path"].as_array().unwrap();
        (
            said,
            text(&reply["cursor"]["braille"]["text"]),
            text(&path.last().unwrap()["label"]),
        )
    }

    /// Down to the first point.
    fn first_point(&mut self) -> (String, String, String) {
        self.step("into");
        self.step("into");
        self.step("into")
    }
}

#[test]
fn f_330_a_date_beyond_the_calendar_is_heard_and_said() {
    let mut h = Harness::new("far-dates");
    h.compile("day");
    // The first visit names the level, too.
    let (said, _, _) = h.first_point();
    assert!(said.ends_with("1. Jul 14"), "{said}");
    let (said, braille, name) = h.step("next");
    assert_eq!(said, "no value. Dec 31");
    assert_eq!(braille, "no value Dec 31 2 of 4");
    assert_eq!(name, "December 31, 9999");
    let (said, braille, name) = h.step("next");
    assert_eq!(said, "5. Jan 1, 10000");
    assert_eq!(braille, "5 Jan 1, 10000 3 of 4");
    assert_eq!(name, "January 1, 10000");
    let (_, place) = h.hear(&json!({ "command": "nav_where" }));
    assert!(place.contains("January 1, 10000"), "{place}");
    let (said, braille, name) = h.step("next");
    assert_eq!(said, "3. Jul 11, year 5,881,580");
    assert_eq!(braille, "3 Jul 11, year 5,881,580 4 of 4");
    assert_eq!(name, "July 11, year 5,881,580");
    let (_, summary) =
        h.hear(&json!({ "command": "nav_query", "args": { "query": { "query": "summary" } } }));
    assert_eq!(
        summary,
        "level. July 14, 2026 to July 11, year 5,881,580. 4 points. Range 1 to 5. Series 1 of 1"
    );
}

#[test]
fn f_330_an_instant_beyond_the_calendar_is_heard_and_said() {
    let mut h = Harness::new("far-instants");
    h.compile("at");
    h.first_point();
    let (_, _, name) = h.step("next");
    assert_eq!(name, "December 31, 9999, 23:59:59");
    let (said, _, name) = h.step("next");
    assert_eq!(said, "5. Jan 1, 10000, 00:00:00");
    assert_eq!(name, "January 1, 10000, 00:00:00");
    let (said, _, name) = h.step("next");
    // The largest value of a column of milliseconds.
    assert!(name.contains(", year 292,278,994, "), "{name}");
    assert!(said.contains(", year 292,278,994, "), "{said}");
}

/// Whatever has no text of its own is said to have none.
#[test]
fn a11y_10_a_point_without_a_text_is_never_met_with_silence() {
    let mut h = Harness::new("no-text");
    h.compile("open");
    h.first_point();
    let (said, braille, _) = h.step("last");
    let text = "This place cannot be put into words.";
    assert_eq!(said, text);
    assert_eq!(braille, text);
    let (reply, said) = h.hear(&json!({ "command": "nav_where" }));
    assert_eq!(reply["queued"], true);
    assert_eq!(said, text);
}

/// The table, its search and the plot have every value of such a file, and call only the row
/// without one missing.
#[test]
fn f_330_the_table_the_search_and_the_plot_have_every_value() {
    let mut h = Harness::new("typed-table");
    let mut view = |request: Value| {
        let request: Request = serde_json::from_value(request).unwrap();
        View::decode(&h.app.dispatch_binary(request).unwrap()).unwrap()
    };
    let page = view(json!({ "command": "table_page",
        "args": { "dataset": "d1", "offset": 0, "limit": 10, "sort": null } }));
    let column = |name: &str| page.columns.iter().find(|c| c.name == name).unwrap();
    let texts = |all: [&str; 4]| all.map(str::to_owned).to_vec();
    let one_missing = Some(vec![true, false, true, true]);
    let day = column("day");
    let days = ["2026-07-14", "9999-12-31", "10000-01-01", "5881580-07-11"];
    assert_eq!(day.values, Values::Utf8(texts(days)));
    assert_eq!(day.validity, None);
    let price = column("price");
    let prices = ["1234.50", "0", "-0.05", "7.00"];
    assert_eq!(price.values, Values::Number(texts(prices)));
    assert_eq!(price.validity, one_missing);
    let id = column("id");
    let ids = ["7", "0", "18446744073709551615", "8"];
    assert_eq!(id.values, Values::Number(texts(ids)));
    assert_eq!(id.validity, one_missing);
    let raw = column("raw");
    assert_eq!(raw.values, Values::NotShown(vec![2; 4]));
    assert_eq!(raw.validity, one_missing);
    let plot = view(json!({ "command": "view_get", "args": { "dataset": "d1",
        "x": "day", "y": "price", "range": null, "pxWidth": 400, "method": "m4" } }));
    assert_eq!(
        plot.columns.last().unwrap().values,
        Values::F64(vec![1234.5, -0.05, 7.0])
    );

    let mut find = |text: &str, number: Option<&str>, missing: bool| {
        let reply = h.ok(&json!({ "command": "table_find", "args": {
            "dataset": "d1", "field": null, "sort": null, "from": null, "backward": false,
            "query": { "text": text, "number": number, "truth": null, "missing": missing } } }));
        (reply["matches"].clone(), reply["found"]["field"].clone())
    };
    assert_eq!(
        find("1234.5", Some("1234.5"), false),
        (json!(1), json!("price"))
    );
    let most = "18446744073709551615";
    assert_eq!(find(most, Some(most), false), (json!(1), json!("id")));
    assert_eq!(find("10000-01", None, false), (json!(2), json!("day")));
    // One in each of the four columns that have a row without a value.
    assert_eq!(find("no value", None, true).0, json!(4));
}
