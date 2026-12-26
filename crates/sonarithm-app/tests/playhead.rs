// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `playhead_map` (B04-T04, ADR-0017 §6): which x value of a plot plays at which Score time.
//! Rows are placed by rank, so the map is not a straight line; without a true answer it is
//! empty, never a guess.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "integration tests; x values are the data's exact values"
)]

use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use sonarithm_app::ipc::IpcError;
use sonarithm_app::ipc::binary::{Values, View, ViewKind};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, NullSink};

/// Four rows, far apart in the middle.
const UNEVEN: &str = "day,temp\n0,8.5\n1,9.25\n10,7.0\n11,10.5\n";

struct Harness {
    app: App,
    dir: TempDir,
}

impl Harness {
    /// A session with `csv` open as `d1`.
    fn new(label: &str, csv: &str) -> Self {
        let dir = TempDir::new(label);
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let app = App::new(config, Arc::new(NullSink)).unwrap();
        let mut h = Self { app, dir };
        assert_eq!(h.open("one.csv", csv), "d1");
        h
    }

    fn open(&mut self, name: &str, csv: &str) -> String {
        let path = self.dir.path().join(name);
        std::fs::write(&path, csv).unwrap();
        let reply = self.ok(&json!({ "command": "dataset_open", "args": { "path": path } }));
        reply["id"].as_str().unwrap().to_owned()
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.app
            .dispatch_json(&request.to_string())
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    /// Compiles one track per field of `d1` over `day`, at `pace` (the default for null).
    fn compile(&mut self, fields: &[&str], pace: &Value) {
        let mut time = json!({ "field": "day" });
        if !pace.is_null() {
            time["pace"] = pace.clone();
        }
        let tracks: Vec<Value> = fields
            .iter()
            .map(|f| json!({ "id": f, "mark": "tone", "channels": { "pitch": { "field": f } } }))
            .collect();
        let spec = json!({
            "specVersion": "0.1",
            "data": { "source": { "kind": "dataset", "id": "d1" } },
            "substrate": { "time": time },
            "tracks": tracks
        });
        self.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
        let report = self.ok(&json!({ "command": "compile" }));
        assert_eq!(report["ok"], true, "{report}");
    }

    fn bytes(&mut self, args: &Value) -> Result<Vec<u8>, IpcError> {
        let request = json!({ "command": "playhead_map", "args": args });
        self.app
            .dispatch_binary(serde_json::from_value(request).unwrap())
    }

    /// The map's `(t, x)` rows.
    fn map(&mut self, args: &Value) -> Vec<(f64, f64)> {
        let view = View::decode(&self.bytes(args).unwrap()).unwrap();
        assert_eq!(view.kind, ViewKind::PlayheadMap);
        let names: Vec<&str> = view.columns.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["t", "x"], "also without rows");
        let column = |index: usize| match &view.columns[index].values {
            Values::F64(values) => values.clone(),
            other => panic!("{other:?}"),
        };
        column(0).into_iter().zip(column(1)).collect()
    }
}

fn args(dataset: &str) -> Value {
    json!({ "dataset": dataset, "x": "day", "y": "temp", "range": null, "pxWidth": 800 })
}

/// `args` with one of them replaced.
fn with(key: &str, value: Value) -> Value {
    let mut changed = args("d1");
    changed[key] = value;
    changed
}

fn assert_map(found: &[(f64, f64)], expected: &[(f64, f64)]) {
    assert_eq!(found.len(), expected.len(), "{found:?}");
    for ((t, x), (at, value)) in found.iter().zip(expected) {
        assert!((t - at).abs() < 1e-9 && x == value, "{found:?}");
    }
}

/// The reason for the command: with uneven x values the line is not where a share of the
/// duration would put it.
#[test]
fn b04_t04_rows_play_by_rank_whatever_lies_between_their_x_values() {
    let mut h = Harness::new("playhead-pace", UNEVEN);
    assert_eq!(h.map(&args("d1")), [], "nothing is compiled yet");
    // The default pace, 3 points per second (SDR-19).
    h.compile(&["temp"], &Value::Null);
    let third = 1.0 / 3.0;
    assert_map(
        &h.map(&args("d1")),
        &[(0.0, 0.0), (third, 1.0), (2.0 * third, 10.0), (1.0, 11.0)],
    );
    // A total duration spaces them evenly too.
    h.compile(&["temp"], &json!({ "duration": { "s": 8 } }));
    assert_map(
        &h.map(&args("d1")),
        &[(0.0, 0.0), (2.0, 1.0), (4.0, 10.0), (6.0, 11.0)],
    );
    // Seconds per unit is the pace that follows x.
    h.compile(&["temp"], &json!({ "secondsPerUnit": 0.5 }));
    assert_map(
        &h.map(&args("d1")),
        &[(0.0, 0.0), (0.5, 1.0), (5.0, 10.0), (5.5, 11.0)],
    );
}

#[test]
fn b04_t04_a_row_without_a_time_is_not_on_the_path() {
    let mut h = Harness::new("playhead-gap", "day,temp\n1,8.5\n,9.25\n3,7.0\n");
    h.compile(&["temp"], &Value::Null);
    assert_map(&h.map(&args("d1")), &[(0.0, 1.0), (1.0 / 3.0, 3.0)]);
}

/// The map is Score time: the UI's clock already runs at the speed.
#[test]
fn b04_t04_the_playback_speed_does_not_move_the_line() {
    let mut h = Harness::new("playhead-speed", UNEVEN);
    h.compile(&["temp"], &Value::Null);
    let before = h.bytes(&args("d1")).unwrap();
    h.ok(&json!({ "command": "transport_set_speed", "args": { "speed": 2.0 } }));
    assert_eq!(h.bytes(&args("d1")).unwrap(), before);
}

#[test]
fn b04_t04_a_dataset_the_score_does_not_play_has_no_playhead() {
    let mut h = Harness::new("playhead-other", UNEVEN);
    assert_eq!(h.open("two.csv", UNEVEN), "d2");
    h.compile(&["temp"], &Value::Null);
    assert_eq!(h.map(&args("d1")).len(), 4);
    assert_eq!(h.map(&args("d2")), []);
    // Closed after the compile: the Score still plays, and there is nothing to draw it on.
    h.ok(&json!({ "command": "dataset_close", "args": { "id": "d1" } }));
    assert_eq!(h.bytes(&args("d1")).unwrap_err().code, "SNR-APP-002");
    assert_eq!(h.map(&args("d2")), []);
    // The same file again is another dataset, which nothing has compiled.
    let again = h.open("one.csv", UNEVEN);
    assert_ne!(again, "d1");
    assert_eq!(h.map(&args(&again)), []);
}

#[test]
fn b04_t04_a_live_stream_has_no_playhead_until_the_next_compile() {
    let mut h = Harness::new("playhead-live", UNEVEN);
    h.compile(&["temp"], &Value::Null);
    assert_eq!(h.map(&args("d1")).len(), 4);
    let file = h.dir.path().join("live.ndjson");
    std::fs::write(&file, "{\"t\":0,\"v\":1}\n{\"t\":1,\"v\":2}\n").unwrap();
    listen(&mut h, &file);
    assert_eq!(
        h.map(&args("d1")),
        [],
        "the stream is heard, not the dataset"
    );
    // Stopping leaves the stream's last window loaded, which is not the compiled Score.
    h.ok(&json!({ "command": "live_stop" }));
    assert_eq!(h.map(&args("d1")), []);
    h.compile(&["temp"], &Value::Null);
    assert_eq!(h.map(&args("d1")).len(), 4);
}

/// Follows `file` and plays it live.
fn listen(h: &mut Harness, file: &Path) {
    let offer = h.ok(&json!({ "command": "stream_offer",
        "args": { "transport": "tail", "path": file } }));
    h.ok(&json!({ "command": "stream_connect", "args": { "token": offer["token"] } }));
    let spec = json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "stream", "transport": "tail", "path": file } },
        "substrate": { "time": { "field": "t", "pace": { "secondsPerUnit": 1 } } },
        "tracks": [{ "id": "v", "mark": "tone", "channels": { "pitch": { "field": "v" } } }]
    });
    h.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
    h.ok(&json!({ "command": "live_start", "args": { "stream": "s1" } }));
}

/// The path is drawn on a plot whose x values come from `view_get`, so both use one scale:
/// dates and times too.
#[test]
fn b04_t04_dates_are_the_plots_own_x_values() {
    let mut h = Harness::new(
        "playhead-dates",
        "day,temp\n2026-01-01,8.5\n2026-01-02,9.25\n2026-03-01,7.0\n",
    );
    h.compile(&["temp"], &Value::Null);
    let tile = json!({ "command": "view_get", "args": { "dataset": "d1", "x": "day", "y": "temp",
        "range": null, "pxWidth": 800, "method": "m4" } });
    let tile = h
        .app
        .dispatch_binary(serde_json::from_value(tile).unwrap())
        .unwrap();
    let tile = View::decode(&tile).unwrap();
    let Values::F64(drawn) = &tile.columns.iter().find(|c| c.name == "x").unwrap().values else {
        panic!("x is a number");
    };
    let path: Vec<f64> = h.map(&args("d1")).into_iter().map(|(_, x)| x).collect();
    assert_eq!(&path, drawn);
}

#[test]
fn b04_t04_without_a_place_on_the_axis_there_is_no_playhead() {
    let mut h = Harness::new("playhead-axis", "day,temp,city\n1,8.5,Oslo\n2,9.25,Rome\n");
    h.compile(&["temp"], &Value::Null);
    assert_eq!(h.map(&with("x", json!("city"))), [], "categories");
    let code = |h: &mut Harness, args: &Value| h.bytes(args).unwrap_err().code;
    assert_eq!(code(&mut h, &with("x", json!("nope"))), "SNR-DATA-050");
    assert_eq!(code(&mut h, &with("pxWidth", json!(0))), "SNR-DATA-060");
    let reversed = with("range", json!({ "start": 2.0, "end": 1.0 }));
    assert_eq!(code(&mut h, &reversed), "SNR-DATA-060");
}

/// The shown y field's series, else the first one heard; a filtered-out series is not heard.
#[test]
fn b04_t04_the_path_is_of_a_series_that_is_heard() {
    let mut h = Harness::new("playhead-series", "day,temp,rain\n1,8.5,2\n2,9.25,4\n");
    h.compile(&["temp"], &Value::Null);
    assert_eq!(h.map(&with("y", json!("rain"))).len(), 2, "the one heard");
    for verb in [
        json!({ "verb": "landmark", "landmark": "filters" }),
        json!({ "verb": "into" }),
        json!({ "verb": "activate" }),
    ] {
        h.ok(&json!({ "command": "nav_move", "args": { "verb": verb } }));
    }
    assert_eq!(h.map(&args("d1")), [], "its only series is filtered out");
}

/// A long series is thinned to the pixels, and the line between the kept points stays
/// within a pixel of every point left out, zoomed in too.
#[test]
fn b04_t04_a_long_path_is_thinned_to_the_pixels() {
    let mut csv = String::from("day,temp\n");
    let day = |i: u32| f64::from(i).powf(1.5);
    for i in 0..3_000 {
        let _ = writeln!(csv, "{:?},{}", day(i), i % 7);
    }
    let mut h = Harness::new("playhead-long", &csv);
    h.compile(&["temp"], &json!({ "duration": { "s": 60 } }));
    let last = day(2_999);
    for (start, end) in [(0.0, last), (day(1_000), day(1_100))] {
        let width = 50_u32;
        let mut request = with("range", json!({ "start": start, "end": end }));
        request["pxWidth"] = json!(width);
        let path = h.map(&request);
        assert!(path.len() <= 2 * (width as usize + 2), "{}", path.len());
        assert_eq!(path.first().unwrap().1, 0.0);
        assert_eq!(path.last().unwrap().1, last);
        let pixel = (end - start) / f64::from(width);
        for i in 0..3_000_u32 {
            let (t, x) = (f64::from(i) * 60.0 / 3_000.0, day(i));
            if !(start..=end).contains(&x) {
                continue;
            }
            let after = path.partition_point(|&(at, _)| at < t).min(path.len() - 1);
            let (t1, x1) = path[after];
            let (t0, x0) = path[after.saturating_sub(1)];
            let line = if t1 > t0 {
                x0 + (x1 - x0) * ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)
            } else {
                x1
            };
            assert!((line - x).abs() <= pixel + 1e-6, "row {i}: {line} for {x}");
        }
    }
}
