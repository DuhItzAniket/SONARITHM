// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The explorer's answers over data with dates (keyboard §6, §7): every question of the
//! query menu is answered at every level of the chart, and a date is a date wherever the
//! cursor's place is shown or said, never the number of days it is kept as.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonarithm_app::ipc::{AnnouncementClass, AnnouncementInfo, Event};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

/// 1 January 2026 is day 20454 since 1970.
const DATES: &str =
    "day,temp,rain\n2026-01-01,8.5,3\n2026-01-02,9.25,0\n2026-01-03,7,1.5\n2026-01-04,10.5,2\n";
/// The same days as instants, at noon.
const INSTANTS: &str = "at,temp,rain\n2026-01-01T12:00:00,8.5,3\n2026-01-02T12:00:00,9.25,0\n2026-01-03T12:00:00,7,1.5\n2026-01-04T12:00:00,10.5,2\n";

struct Harness {
    app: App,
    sink: CollectingSink,
    _dir: TempDir,
}

impl Harness {
    /// `csv` open, with `temp` and `rain` over its first column compiled.
    fn new(label: &str, csv: &str) -> Self {
        let dir = TempDir::new(label);
        let sink = CollectingSink::new();
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let app = App::new(config, Arc::new(sink.clone())).unwrap();
        let file = dir.path().join("days.csv");
        std::fs::write(&file, csv).unwrap();
        let mut h = Self {
            app,
            sink,
            _dir: dir,
        };
        h.ok(&json!({ "command": "dataset_open", "args": { "path": file } }));
        let x = csv.split(',').next().unwrap();
        let track = |field: &str| json!({ "id": field, "mark": "tone", "channels": { "pitch": { "field": field } } });
        let spec = json!({
            "specVersion": "0.1",
            "data": { "source": { "kind": "dataset", "id": "d1" } },
            "substrate": { "time": { "field": x } },
            "tracks": [track("temp"), track("rain")]
        });
        h.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
        let report = h.ok(&json!({ "command": "compile" }));
        assert_eq!(report["ok"], true, "{report}");
        h
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.app
            .dispatch_json(&request.to_string())
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    fn nav(&mut self, verb: &Value) -> Value {
        self.ok(&json!({ "command": "nav_move", "args": { "verb": verb } }))
    }

    /// Asks `query` and returns its answer, the next response said.
    fn ask(&mut self, query: &Value) -> AnnouncementInfo {
        let responses = |h: &Self| -> Vec<AnnouncementInfo> {
            h.sink
                .events()
                .into_iter()
                .filter_map(|event| match event {
                    Event::Announcement(info) if info.class == AnnouncementClass::Response => {
                        Some(info)
                    }
                    _ => None,
                })
                .collect()
        };
        let before = responses(self).len();
        let reply = self.ok(&json!({ "command": "nav_query", "args": { "query": query } }));
        assert_eq!(reply["queued"], true, "{query}");
        let start = Instant::now();
        loop {
            if let Some(answer) = responses(self).into_iter().nth(before) {
                return answer;
            }
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "{query} ended in silence"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Every question of the query menu.
fn questions() -> Vec<Value> {
    let mut all: Vec<Value> = [
        "summary",
        "minimum",
        "maximum",
        "range",
        "mean",
        "median",
        "mode",
        "standardDeviation",
        "sum",
        "count",
    ]
    .iter()
    .map(|query| json!({ "query": query }))
    .collect();
    all.push(json!({ "query": "valueAt", "x": { "number": 20455 } }));
    all
}

#[test]
fn keyboard_7_every_question_is_answered_at_every_level() {
    let mut h = Harness::new("answers-levels", DATES);
    let landmark = |name: &str| json!({ "verb": "landmark", "landmark": name });
    let step = |verb: &str| json!({ "verb": verb });
    // Down to a point, then each landmark, as D, X and F leave the series behind.
    for (place, verbs) in [
        ("the start", vec![]),
        ("a series", vec![step("into")]),
        ("a segment", vec![step("into")]),
        ("a point", vec![step("into")]),
        ("the dataset, from a point", vec![landmark("dataset")]),
        (
            "the x axis",
            vec![step("into"), step("into"), landmark("xAxis")],
        ),
        ("the y axis", vec![landmark("yAxis")]),
        ("the filters", vec![landmark("filters")]),
        ("a filter", vec![step("into")]),
    ] {
        for verb in &verbs {
            h.nav(verb);
        }
        for question in questions() {
            let answer = h.ask(&question);
            assert!(!answer.speech.is_empty(), "{question} on {place}");
            assert!(!answer.muted, "{question} on {place}");
            // Never the days since 1970, in speech or on the screen.
            for text in [&answer.speech, &answer.display] {
                assert!(
                    !text.contains("2045") && !text.contains("20,45"),
                    "{question} on {place}: {text}"
                );
            }
        }
    }
    let at = h.ask(&json!({ "query": "valueAt", "x": { "number": 20455 } }));
    assert!(at.speech.contains("January 2, 2026"), "{}", at.speech);
}

/// The path is what the breadcrumb and the explorer's surface show.
fn path(reply: &Value) -> Vec<(String, String)> {
    reply["cursor"]["path"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            let text = |key: &str| item[key].as_str().unwrap().to_owned();
            (text("level"), text("label"))
        })
        .collect()
}

#[test]
fn keyboard_6_the_cursors_place_shows_dates_as_dates() {
    let mut h = Harness::new("answers-dates", DATES);
    let mut settings = h.ok(&json!({ "command": "settings_get" }));
    settings.as_object_mut().unwrap().remove("reply");
    settings["modalities"]["braille"] = json!(true);
    h.ok(&json!({ "command": "settings_set", "args": { "settings": settings } }));
    h.nav(&json!({ "verb": "into" }));
    let segment = path(&h.nav(&json!({ "verb": "into" })));
    let (level, span) = segment.last().unwrap();
    assert_eq!(level, "segment");
    assert!(
        span.contains("January 1, 2026") && span.contains("January 4, 2026"),
        "{span}"
    );
    let reply = h.nav(&json!({ "verb": "into" }));
    assert_eq!(
        path(&reply).last().unwrap(),
        &("point".to_owned(), "January 1, 2026".to_owned())
    );
    // The number itself stays available to views that draw it.
    assert_eq!(reply["cursor"]["x"], 20454.0);
    let line = reply["cursor"]["braille"]["text"].as_str().unwrap();
    assert!(line.contains("Jan") && !line.contains("20454"), "{line}");
    assert!(!reply["cursor"]["path"].to_string().contains("20454"));
}

#[test]
fn keyboard_6_the_cursors_place_shows_instants_with_their_time() {
    let mut h = Harness::new("answers-instants", INSTANTS);
    for _ in 0..2 {
        h.nav(&json!({ "verb": "into" }));
    }
    let reply = h.nav(&json!({ "verb": "into" }));
    let place = path(&reply);
    let (level, label) = place.last().unwrap();
    assert_eq!(level, "point");
    assert!(
        label.contains("January 1, 2026") && label.contains("12:00"),
        "{label}"
    );
}
