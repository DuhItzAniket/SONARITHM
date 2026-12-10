// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The chart explorer's verbs on the one cursor (B03-T09; ADR-0017 "Navigation"; A11Y-07,
//! A11Y-08, A11Y-10): `nav_move` moves the cursor of `cursor_set` and its row, sends the
//! `cursor` event with origin `nav` and announces the outcome; `nav_where` announces
//! without moving; a filter takes its series out of playback and view, and the exclusion
//! survives a recompile and ends with the session's data.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonarithm_app::ipc::{CursorOrigin, CursorState, Event, IpcError};
use sonarithm_app::testing::{FileFeed, TempDir};
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

const CSV: &str = "day,temp,rain\n1,8.5,3\n2,9.25,0\n3,7.0,1.5\n";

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
        let mut h = Self { app, sink, dir };
        let csv = h.dir.path().join("weather.csv");
        std::fs::write(&csv, CSV).unwrap();
        h.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
        h
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    /// Compiles one track per field.
    fn compile(&mut self, fields: &[&str]) {
        let tracks: Vec<(&str, &str)> = fields.iter().map(|f| (*f, *f)).collect();
        self.compile_tracks(&tracks);
    }

    /// Compiles one track per `(id, field)`.
    fn compile_tracks(&mut self, tracks: &[(&str, &str)]) {
        let tracks: Vec<Value> = tracks
            .iter()
            .map(|(id, field)| json!({ "id": id, "mark": "tone", "channels": { "pitch": { "field": field } } }))
            .collect();
        let spec = json!({
            "specVersion": "0.1",
            "data": { "source": { "kind": "dataset", "id": "d1" } },
            "substrate": { "time": { "field": "day" } },
            "tracks": tracks
        })
        .to_string();
        self.ok(&json!({ "command": "spec_set", "args": { "text": spec } }));
        let report = self.ok(&json!({ "command": "compile" }));
        assert_eq!(report["ok"], true, "{report}");
    }

    fn nav(&mut self, verb: &Value) -> Value {
        self.ok(&json!({ "command": "nav_move", "args": { "verb": verb } }))
    }

    fn step(&mut self, verb: &str) -> Value {
        self.nav(&json!({ "verb": verb }))
    }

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

    fn announcements(&self) -> usize {
        self.sink
            .events()
            .iter()
            .filter(|event| matches!(event, Event::Announcement(_)))
            .count()
    }

    /// Waits for the transport thread to deliver `count` announcements.
    fn wait_for_announcements(&self, count: usize) {
        let start = Instant::now();
        while self.announcements() < count {
            assert!(start.elapsed() < Duration::from_secs(5), "no announcement");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn levels(state: &Value) -> Vec<String> {
    state["path"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["level"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn b03_t09_a_verb_without_a_compiled_score_is_snr_app_090() {
    let mut h = Harness::new("nav-none");
    let err = h
        .send(&json!({ "command": "nav_move", "args": { "verb": { "verb": "next" } } }))
        .unwrap_err();
    assert_eq!(err.code, "SNR-APP-090");
    let err = h.send(&json!({ "command": "nav_where" })).unwrap_err();
    assert_eq!(err.code, "SNR-APP-090");
    assert_eq!(h.cursors(), Vec::new());
}

/// A11Y-10: the explorer moves the one cursor; the row follows the node, every move is a
/// `cursor` event with origin `nav`, and the move is announced.
#[test]
fn a11y_10_explorer_verbs_move_the_one_cursor_and_its_row() {
    let mut h = Harness::new("nav-move");
    h.compile(&["temp"]);
    // From the root, Down goes into the series, then its segment, then a point.
    let series = h.step("into");
    assert_eq!(series["reply"], "nav");
    assert_eq!(series["outcome"], "moved");
    assert_eq!(levels(&series["cursor"]), ["dataset", "series"]);
    assert_eq!(
        series["cursor"]["row"], 0,
        "a series stands for its point nearest x"
    );
    h.step("into");
    let point = h.step("into");
    assert_eq!(levels(&point["cursor"]).last().unwrap(), "point");
    let next = h.step("next");
    assert_eq!(next["cursor"]["row"], 1);
    assert_eq!(next["cursor"]["x"], 2.0);
    assert!(next["highlight"].is_object(), "{next}");
    assert_eq!(next["announced"], true);
    let event = h.cursors().pop().unwrap();
    assert_eq!(event.origin, Some(CursorOrigin::Nav));
    assert_eq!(event.row, Some(1));
    assert_eq!(
        serde_json::to_value(&event).unwrap()["seq"],
        next["cursor"]["seq"]
    );
    assert_eq!(
        h.ok(&json!({ "command": "cursor_get" }))["node"],
        next["cursor"]["node"]
    );
    // Speech waits for each point cue, and only the newest navigation announcement
    // survives the wait (A11Y-17, A11Y-20): four quick moves are heard as fewer.
    h.wait_for_announcements(1);
}

/// A11Y-10: a table move puts the explorer on that row's point, so the next verb starts
/// there; an explorer move moves the table's row (both read the one cursor).
#[test]
fn a11y_10_the_explorer_starts_from_the_table_row() {
    let mut h = Harness::new("nav-from-table");
    h.compile(&["temp"]);
    h.ok(&json!({ "command": "cursor_set", "args": { "dataset": "d1", "row": 2, "origin": "table" } }));
    let previous = h.step("previous");
    assert_eq!(previous["outcome"], "moved");
    assert_eq!(previous["cursor"]["row"], 1);
    let first = h.step("first");
    assert_eq!(first["cursor"]["row"], 0);
}

/// A11Y-08: a move past the edge stays put, names the edge and plays `E-BOUNDARY`; a verb
/// with no meaning plays `E-INVALID`.
#[test]
fn a11y_08_boundaries_and_invalid_verbs_keep_the_cursor() {
    let mut h = Harness::new("nav-edges");
    h.compile(&["temp"]);
    h.ok(&json!({ "command": "cursor_set", "args": { "dataset": "d1", "row": 2, "origin": "table" } }));
    let edge = h.step("next");
    assert_eq!(edge["outcome"], "boundary");
    assert_eq!(edge["edge"], "last");
    assert_eq!(edge["earcon"], "E-BOUNDARY");
    assert_eq!(edge["cursor"]["row"], 2);
    let lateral = h.step("nextSeries");
    assert_eq!(lateral["outcome"], "invalid");
    assert_eq!(lateral["reason"], "oneSeries");
    assert_eq!(lateral["earcon"], "E-INVALID");
    let go = h.nav(&json!({ "verb": "goTo", "x": { "number": 2.2 } }));
    assert_eq!(go["cursor"]["row"], 1);
    let landmark = h.nav(&json!({ "verb": "landmark", "landmark": "xAxis" }));
    assert_eq!(levels(&landmark["cursor"]).last().unwrap(), "axis");
    assert_eq!(
        landmark["cursor"]["row"], 1,
        "an axis leaves the row where it was"
    );
}

/// A11Y-07: "where am I" is announced and moves nothing.
#[test]
fn a11y_07_where_am_i_announces_without_moving() {
    let mut h = Harness::new("nav-where");
    h.compile(&["temp"]);
    h.ok(&json!({ "command": "cursor_set", "args": { "dataset": "d1", "row": 1, "origin": "table" } }));
    let events = h.cursors().len();
    let spoken = h.announcements();
    let reply = h.ok(&json!({ "command": "nav_where" }));
    assert_eq!(reply, json!({ "reply": "announce", "queued": true }));
    h.wait_for_announcements(spoken + 1);
    assert_eq!(h.cursors().len(), events);
}

/// Keyboard §3 (Filters): Enter on a filter takes its series out of playback and view.
/// The exclusion is on the cursor, survives a recompile by the series' name, and ends when
/// a new project replaces the data.
#[test]
fn b03_t09_a_filter_excludes_its_series_until_the_data_is_replaced() {
    let mut h = Harness::new("nav-filter");
    h.compile(&["temp", "rain"]);
    h.nav(&json!({ "verb": "landmark", "landmark": "filters" }));
    h.step("into");
    let toggled = h.step("activate");
    assert_eq!(toggled["outcome"], "toggled");
    assert_eq!(toggled["included"], false);
    let excluded = toggled["cursor"]["excluded"].as_array().unwrap().clone();
    assert_eq!(excluded.len(), 1, "{toggled}");
    assert_eq!(levels(&toggled["cursor"]).last().unwrap(), "filter");

    // A recompile renumbers the nodes; the same series stays out.
    h.compile(&["temp", "rain"]);
    let after = h.ok(&json!({ "command": "cursor_get" }));
    let labels = |list: &Value| -> Vec<String> {
        list.as_array()
            .unwrap()
            .iter()
            .map(|s| s["label"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(labels(&after["excluded"]), labels(&Value::Array(excluded)));

    // Enter again puts it back.
    h.nav(&json!({ "verb": "landmark", "landmark": "filters" }));
    h.step("into");
    assert_eq!(h.step("activate")["included"], true);
    h.step("activate");
    h.ok(&json!({ "command": "project_new" }));
    assert_eq!(
        h.ok(&json!({ "command": "cursor_get" }))["excluded"],
        json!([])
    );
}

/// Keyboard §7 (B03-T09): a query answers about the cursor's series as an announcement,
/// and neither moves the cursor nor sends a `cursor` event.
#[test]
fn keyboard_7_a_query_is_announced_and_moves_nothing() {
    let mut h = Harness::new("nav-query");
    h.compile(&["temp"]);
    h.ok(&json!({ "command": "cursor_set", "args": { "dataset": "d1", "row": 1, "origin": "table" } }));
    let events = h.cursors().len();
    let before = h.ok(&json!({ "command": "cursor_get" }));
    let answers = |h: &Harness| -> Vec<String> {
        h.sink
            .events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Announcement(info) => Some(info.speech),
                _ => None,
            })
            .collect()
    };
    // An answer is a response, superseded by the next command while it waits behind the
    // point cue (keyboard §9.1), so each question waits for its own answer.
    for (query, starts) in [
        (json!({ "query": "summary" }), ""),
        (json!({ "query": "minimum" }), "Minimum of "),
        (json!({ "query": "maximum" }), "Maximum of "),
        (json!({ "query": "range" }), "Range of "),
        (
            json!({ "query": "valueAt", "x": { "number": 3.0 } }),
            "At 3",
        ),
        // ECHOMETRIC's statistics (C05-T06): computed over the series, worded by AUDAXIS.
        (json!({ "query": "mean" }), "Mean of "),
        (json!({ "query": "median" }), "Median of "),
        // `temp` is quantitative, so its mode is not meaningful (keyboard §7).
        (json!({ "query": "mode" }), "Mode of "),
        (
            json!({ "query": "standardDeviation" }),
            "Standard deviation of ",
        ),
        (json!({ "query": "sum" }), "Sum of "),
        (json!({ "query": "count" }), "Count of "),
    ] {
        let said = answers(&h).len();
        let reply = h.ok(&json!({ "command": "nav_query", "args": { "query": query } }));
        assert_eq!(
            reply,
            json!({ "reply": "announce", "queued": true }),
            "{query}"
        );
        let start = Instant::now();
        let answer = loop {
            if let Some(answer) = answers(&h).get(said).cloned() {
                break answer;
            }
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "no answer to {query}"
            );
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(answer.starts_with(starts), "{query}: {answer}");
    }
    assert_eq!(h.cursors().len(), events);
    assert_eq!(h.ok(&json!({ "command": "cursor_get" })), before);
}

/// C05-T06 review: with no series of its own, a statistic answers about the first series
/// the filters keep, never one they took out.
#[test]
fn keyboard_7_a_statistic_skips_an_excluded_series() {
    let mut h = Harness::new("nav-query-excluded");
    h.compile(&["temp", "rain"]);
    h.nav(&json!({ "verb": "landmark", "landmark": "filters" }));
    h.step("into");
    let toggled = h.step("activate");
    let taken_out = toggled["cursor"]["excluded"][0]["label"]
        .as_str()
        .unwrap()
        .to_owned();
    let said = h
        .sink
        .events()
        .iter()
        .filter(|event| matches!(event, Event::Announcement(_)))
        .count();
    h.ok(&json!({ "command": "nav_query", "args": { "query": { "query": "count" } } }));
    let start = Instant::now();
    let answer = loop {
        let answers: Vec<String> = h
            .sink
            .events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Announcement(info) => Some(info.speech),
                _ => None,
            })
            .collect();
        if let Some(answer) = answers.get(said).cloned() {
            break answer;
        }
        assert!(start.elapsed() < Duration::from_secs(5), "no answer");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(answer.starts_with("Count of "), "{answer}");
    assert!(
        !answer.contains(&taken_out),
        "{taken_out} was taken out: {answer}"
    );
}

/// ADR-0017 "Navigation": an export renders every series, so while a filter excludes one,
/// starting an export says so; with nothing excluded it says nothing about it.
#[test]
fn b03_t09_an_export_while_a_series_is_excluded_says_it_includes_all_series() {
    let mut h = Harness::new("nav-export");
    h.compile(&["temp", "rain"]);
    let note = "Export includes all series";
    let spoken = |h: &Harness| -> Vec<String> {
        h.sink
            .events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Announcement(info) => Some(info.speech),
                _ => None,
            })
            .collect()
    };
    let wav = h.dir.path().join("all.wav");
    h.ok(&json!({ "command": "export_render", "args": { "options": { "path": wav } } }));
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !spoken(&h).iter().any(|s| s.contains(note)),
        "{:?}",
        spoken(&h)
    );

    h.nav(&json!({ "verb": "landmark", "landmark": "filters" }));
    h.step("into");
    assert_eq!(h.step("activate")["included"], false);
    let wav = h.dir.path().join("filtered.wav");
    h.ok(&json!({ "command": "export_render", "args": { "options": { "path": wav } } }));
    let start = Instant::now();
    while !spoken(&h).iter().any(|s| s.contains(note)) {
        assert!(start.elapsed() < Duration::from_secs(5), "{:?}", spoken(&h));
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn excluded_tracks(h: &mut Harness) -> Value {
    h.ok(&json!({ "command": "transport_state" }))["excludedTracks"].clone()
}

/// The path's series label, from the cursor state.
fn series_label(state: &Value) -> Value {
    state["path"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["level"] == "series")
        .map_or(Value::Null, |item| item["label"].clone())
}

/// #447 review (1): live monitoring is never dropped by a filter. Enter on a filter while
/// a live stream is monitored is refused and says why; the exclusions made before
/// monitoring started stay out of every live window.
#[test]
fn b03_t09_filters_do_not_end_live_monitoring() {
    let mut h = Harness::new("nav-live");
    h.compile_tracks(&[("v", "temp"), ("w", "rain")]);
    h.nav(&json!({ "verb": "landmark", "landmark": "filters" }));
    h.step("into");
    h.step("next");
    assert_eq!(
        h.step("activate")["included"],
        false,
        "w is out before going live"
    );
    let file = h.dir.path().join("live.ndjson");
    std::fs::write(&file, "").unwrap();
    let offer =
        h.ok(&json!({ "command": "stream_offer", "args": { "transport": "tail", "path": file } }));
    h.ok(&json!({ "command": "stream_connect", "args": { "token": offer["token"] } }));
    let spec = json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "stream", "transport": "tail", "path": file, "window": { "s": 5 } } },
        "substrate": { "time": { "field": "t", "pace": { "secondsPerUnit": 1 } } },
        "tracks": [
            { "id": "v", "mark": "glide", "channels": { "pitch": { "field": "v" } } },
            { "id": "w", "mark": "glide", "channels": { "pitch": { "field": "v" } } }
        ]
    });
    h.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
    let _feed = FileFeed::start(&file, 200.0);
    assert_eq!(
        h.ok(&json!({ "command": "live_start", "args": { "stream": "s1" } }))["live"],
        true
    );
    // A live window arrives and keeps the exclusion.
    let start = Instant::now();
    loop {
        let state = h.ok(&json!({ "command": "transport_state" }));
        if state["loaded"] == true && state["durationS"].as_f64().unwrap_or(0.0) > 0.5 {
            assert_eq!(state["excludedTracks"], json!(["w"]), "{state}");
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "no live window: {state}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    // Enter on the filter now is refused, and monitoring goes on.
    let refused = h.step("activate");
    assert_eq!(refused["outcome"], "invalid", "{refused}");
    assert_eq!(refused["reason"], "liveMonitoring");
    assert_eq!(refused["earcon"], "E-INVALID");
    let state = h.ok(&json!({ "command": "transport_state" }));
    assert_eq!(state["live"], true, "{state}");
    assert_eq!(state["excludedTracks"], json!(["w"]));
    let said = |h: &Harness| {
        h.sink.events().into_iter().any(|event| match event {
            Event::Announcement(info) => info.speech.starts_with("Filters cannot change"),
            _ => false,
        })
    };
    let start = Instant::now();
    while !said(&h) {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "no refusal announced"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// #447 review (2): a table or plot move keeps the explorer's series (keyboard §4.2: the
/// series changes only with a lateral move), and never lands on a series a filter took out.
#[test]
fn a11y_10_a_table_move_keeps_the_explorers_series() {
    let mut h = Harness::new("nav-series");
    h.compile(&["temp", "rain"]);
    h.step("into");
    h.step("into");
    h.step("into");
    let on_rain = h.step("nextSeries");
    let rain = series_label(&on_rain["cursor"]);
    assert_ne!(rain, Value::Null, "{on_rain}");
    let moved = h.ok(&json!({ "command": "cursor_set", "args": { "dataset": "d1", "row": 2, "origin": "table" } }));
    assert_eq!(series_label(&moved), rain, "{moved}");
    assert_eq!(moved["row"], 2);

    // A series the filters took out is skipped when the explorer has no series of its own.
    let mut h = Harness::new("nav-series-excluded");
    h.compile(&["temp", "rain"]);
    h.nav(&json!({ "verb": "landmark", "landmark": "filters" }));
    h.step("into");
    let toggled = h.step("activate");
    let temp = toggled["cursor"]["excluded"][0]["label"].clone();
    let moved = h.ok(&json!({ "command": "cursor_set", "args": { "dataset": "d1", "row": 1, "origin": "table" } }));
    assert_ne!(series_label(&moved), temp, "{moved}");
    assert_ne!(series_label(&moved), Value::Null, "{moved}");
}

/// #447 review (3): exclusions survive a recompile by track, not by label. Two tracks can
/// read one field and share its label; only the one taken out stays out.
#[test]
fn b03_t09_exclusions_follow_the_track_across_a_recompile() {
    let mut h = Harness::new("nav-same-field");
    h.compile_tracks(&[("a", "temp"), ("b", "temp")]);
    h.nav(&json!({ "verb": "landmark", "landmark": "filters" }));
    h.step("into");
    h.step("next");
    assert_eq!(h.step("activate")["included"], false);
    assert_eq!(excluded_tracks(&mut h), json!(["b"]));
    h.compile_tracks(&[("a", "temp"), ("b", "temp")]);
    assert_eq!(excluded_tracks(&mut h), json!(["b"]), "only b, not both");
    let state = h.ok(&json!({ "command": "cursor_get" }));
    assert_eq!(
        state["excluded"].as_array().map(Vec::len),
        Some(1),
        "{state}"
    );
}

/// #447 review (4): the clock anchor a filter toggle sends already carries the new
/// `excludedTracks`, so the UI never sees the old exclusions with the new Score.
#[test]
fn b03_t09_the_toggles_clock_anchor_carries_the_exclusions() {
    let mut h = Harness::new("nav-clock");
    h.compile(&["temp", "rain"]);
    let clocks = |h: &Harness| -> Vec<Vec<String>> {
        h.sink
            .events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Clock(anchor) => Some(anchor.transport.excluded_tracks),
                _ => None,
            })
            .collect()
    };
    // The compile hands the Score to the transport thread without waiting, and that load
    // sends its own anchor, with no exclusions. A request the transport answers comes after
    // it in the same queue, so once it returns, every earlier anchor is out.
    h.ok(&json!({ "command": "transport_state" }));
    let before = clocks(&h).len();
    h.nav(&json!({ "verb": "landmark", "landmark": "filters" }));
    h.step("into");
    assert_eq!(h.step("activate")["included"], false);
    let start = Instant::now();
    let first = loop {
        if let Some(first) = clocks(&h).get(before).cloned() {
            break first;
        }
        assert!(start.elapsed() < Duration::from_secs(5), "no clock anchor");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(first, ["temp"]);
}

fn device(h: &mut Harness) -> Value {
    h.ok(&json!({ "command": "transport_state" }))["device"].clone()
}

/// A11Y-10: the one cursor drives the cue from every origin, the table, the plot and the
/// explorer. The first cue opens the output, which the transport then reports as a device;
/// nothing else here opens it (B03-T09).
#[test]
fn a11y_10_every_cursor_origin_plays_the_point_cue() {
    for origin in ["table", "plot", "nav"] {
        let mut h = Harness::new(&format!("cue-{origin}"));
        h.compile(&["temp"]);
        assert_eq!(device(&mut h), Value::Null, "{origin}");
        if origin == "nav" {
            assert_eq!(h.step("into")["cue"], false, "a series is not a point");
            h.step("into");
            assert_eq!(h.step("into")["cue"], true);
        } else {
            h.ok(&json!({ "command": "cursor_set", "args": { "dataset": "d1", "row": 1, "origin": origin } }));
        }
        assert!(
            device(&mut h).is_string(),
            "{origin}: the cue opened the output"
        );
    }
}

/// Sound-design §3.2: the sonification toggle silences cues and playback together.
#[test]
fn sonification_off_plays_no_point_cue() {
    let mut h = Harness::new("cue-off");
    let mut settings = h.ok(&json!({ "command": "settings_get" }));
    let settings = settings.as_object_mut().unwrap();
    settings.remove("reply");
    settings.get_mut("modalities").unwrap()["sonification"] = json!(false);
    h.ok(&json!({ "command": "settings_set", "args": { "settings": settings } }));
    h.compile(&["temp"]);
    h.ok(&json!({ "command": "cursor_set", "args": { "dataset": "d1", "row": 1, "origin": "table" } }));
    assert_eq!(h.step("next")["cue"], false);
    assert_eq!(device(&mut h), Value::Null);
}

/// ADR-0017 "Cursor": closing the dataset clears the row, and the explorer leaves its node.
#[test]
fn b03_t09_closing_the_dataset_clears_the_explorer_node() {
    let mut h = Harness::new("nav-close");
    h.compile(&["temp"]);
    h.ok(&json!({ "command": "cursor_set", "args": { "dataset": "d1", "row": 1, "origin": "table" } }));
    h.step("next");
    h.ok(&json!({ "command": "dataset_close", "args": { "id": "d1" } }));
    let cleared = h.cursors().pop().unwrap();
    assert_eq!(
        (cleared.dataset, cleared.row, cleared.node),
        (None, None, None)
    );
}

/// A11Y-20, keyboard §9.2 item 1 (#513 review): speech waits for the cue as it is heard,
/// one output latency after it is sent, plus the cue's own length. The null device stands
/// in for a slow one through a calibrated latency of 0.4 s (ADR-0016); by ear on HW-01 is
/// TODO(verify).
#[test]
fn a11y_20_speech_waits_for_the_cue_through_the_output_latency() {
    let mut h = Harness::new("cue-latency");
    let mut settings = h.ok(&json!({ "command": "settings_get" }));
    let settings = settings.as_object_mut().unwrap();
    settings.remove("reply");
    settings.get_mut("audio").unwrap()["calibratedLatencyS"] = json!({ "null": 0.4 });
    h.ok(&json!({ "command": "settings_set", "args": { "settings": settings } }));
    h.compile(&["temp"]);
    let announcements = |h: &Harness| {
        h.sink
            .events()
            .into_iter()
            .filter(|event| matches!(event, Event::Announcement(_)))
            .count()
    };
    h.step("into");
    h.step("into");
    // Let the earlier announcements out, so the next one is the point's.
    std::thread::sleep(Duration::from_millis(800));
    let before = announcements(&h);
    let start = Instant::now();
    assert_eq!(
        h.step("into")["cue"],
        true,
        "a move onto a point plays its cue"
    );
    while announcements(&h) == before {
        assert!(start.elapsed() < Duration::from_secs(5), "no announcement");
        std::thread::sleep(Duration::from_millis(5));
    }
    // 0.4 s of latency and the 0.12 s cue, less a little for timer resolution.
    assert!(
        start.elapsed() >= Duration::from_millis(500),
        "spoke after {:?}",
        start.elapsed()
    );
}

/// Keyboard §9.2 item 3 (#513 review): during playback the transport drops the cue, and
/// `NavResult.cue` says so.
#[test]
fn b03_t09_cue_is_false_when_playback_drops_it() {
    let mut h = Harness::new("cue-playing");
    h.compile(&["temp"]);
    h.step("into");
    h.step("into");
    h.ok(&json!({ "command": "transport_set_loop", "args": { "range": { "startS": 0.0, "endS": 0.5 } } }));
    h.ok(&json!({ "command": "transport_play" }));
    assert_eq!(h.step("next")["cue"], false);
}

/// #513 review: on a device with no calibrated latency, the backend's report is not
/// trusted below the measured floor (F-031, F-033; INFER). The null device reports one
/// buffer, about 5 ms, yet speech still waits at least 123 ms plus the 120 ms cue.
#[test]
fn a11y_20_an_uncalibrated_device_holds_speech_for_the_measured_floor() {
    let mut h = Harness::new("cue-floor");
    h.compile(&["temp"]);
    let announcements = |h: &Harness| {
        h.sink
            .events()
            .into_iter()
            .filter(|event| matches!(event, Event::Announcement(_)))
            .count()
    };
    h.step("into");
    h.step("into");
    std::thread::sleep(Duration::from_millis(800));
    let before = announcements(&h);
    let start = Instant::now();
    assert_eq!(h.step("into")["cue"], true);
    while announcements(&h) == before {
        assert!(start.elapsed() < Duration::from_secs(5), "no announcement");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        start.elapsed() >= Duration::from_millis(230),
        "spoke after {:?}",
        start.elapsed()
    );
}
