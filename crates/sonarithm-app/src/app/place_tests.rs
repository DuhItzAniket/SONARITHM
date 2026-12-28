// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Where a new sound starts (F-327): the sound of other data at its beginning, and an edit on
//! the same data where the listener was. What the engine has played decides, not what the
//! transport says. The output is the silent device.

#![allow(
    clippy::panic,
    reason = "tests; clippy treats their helpers as non-test code"
)]

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonarithm_core::score::TrackRole;

use crate::testing::TempDir;
use crate::transport::Heard;
use crate::{App, AppConfig, AudioOutput, CollectingSink};

/// How long a test waits for a sound of two seconds. Only the silent device's clock counts,
/// which runs slower than real time on a busy machine.
const LIMIT: Duration = Duration::from_secs(60);

/// Where the listener has paused in the first sound, in seconds.
const PLACE: f64 = 1.0;

struct Player {
    app: App,
    dir: TempDir,
}

impl Player {
    fn new(label: &str) -> Self {
        let dir = TempDir::new(label);
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let app = App::new(config, Arc::new(CollectingSink::new())).unwrap();
        Self { app, dir }
    }

    /// An app with the sound of a first file, paused at [`PLACE`], with a loop and a speed.
    fn paused(label: &str) -> Self {
        let mut player = Self::new(label);
        assert_eq!(player.open("first.csv"), "d1");
        player.sound(&notes("d1", "temp"));
        player.ok(&json!({ "command": "transport_set_speed", "args": { "speed": 2.0 } }));
        player.ok(&json!({ "command": "transport_set_loop",
            "args": { "range": { "startS": 0.5, "endS": 1.5 } } }));
        player.seek(PLACE);
        player
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.app
            .dispatch_json(&request.to_string())
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    /// Opens a file of ten days with two columns of measured values; its dataset's ID.
    fn open(&mut self, name: &str) -> String {
        let mut csv = String::from("day,temp,rain\n");
        for day in 1..=10 {
            writeln!(csv, "{day},{}.5,{}.25", day % 4, day % 3).unwrap();
        }
        let path = self.dir.path().join(name);
        std::fs::write(&path, csv).unwrap();
        let opened = self.ok(&json!({ "command": "dataset_open", "args": { "path": path } }));
        opened["id"].as_str().unwrap().to_owned()
    }

    fn compile(&mut self) {
        let report = self.ok(&json!({ "command": "compile" }));
        assert_eq!(report["ok"], true, "{report}");
    }

    fn sound(&mut self, spec: &Value) {
        self.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
        self.compile();
    }

    fn seek(&mut self, seconds: f64) {
        let state =
            self.ok(&json!({ "command": "transport_seek", "args": { "seconds": seconds } }));
        assert_eq!(state["positionS"], seconds, "{state}");
        assert_eq!(state["status"], "paused", "{state}");
    }

    fn state(&mut self) -> Value {
        self.ok(&json!({ "command": "transport_state" }))
    }

    /// When the loaded Score's data sounds, in seconds.
    fn starts(&self) -> Vec<f64> {
        let score = self.app.transport.loaded().unwrap();
        let data = score.tracks.iter().filter(|t| t.role == TrackRole::Data);
        data.flat_map(|track| track.events.iter().map(|event| event.start().0))
            .collect()
    }

    /// Plays until the sound ends; when the data started that the engine played.
    fn play(&mut self) -> Vec<f64> {
        self.ok(&json!({ "command": "transport_set_loop", "args": { "range": null } }));
        let before = self.app.transport.heard().len();
        self.ok(&json!({ "command": "transport_play" }));
        let from = Instant::now();
        while self.state()["status"] == "playing" {
            assert!(from.elapsed() < LIMIT, "it does not end: {}", self.state());
            std::thread::sleep(Duration::from_millis(20));
        }
        let heard: Vec<Heard> = self.app.transport.heard();
        heard[before..].iter().map(|heard| heard.at).collect()
    }

    /// The sound that is loaded is of other data: it stands at its beginning, and Play leaves
    /// nothing out.
    #[track_caller]
    fn starts_at_the_beginning(&mut self) {
        let state = self.state();
        assert_eq!(state["loaded"], true, "{state}");
        let all = self.starts();
        assert!(all.len() > 1 && all[0] < PLACE, "{all:?}");
        assert_eq!(self.play(), all, "Play leaves nothing out");
        assert_eq!(state["positionS"], 0.0, "{state}");
        assert_eq!(state["status"], "stopped", "{state}");
        // A loop belongs to the sound it was set in; the speed is the listener's.
        assert_eq!(state["loopRange"], Value::Null, "{state}");
    }
}

/// Ten notes of `field`, five a second: two seconds.
fn notes(dataset: &str, field: &str) -> Value {
    json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "dataset", "id": dataset } },
        "substrate": { "time": { "field": "day", "pace": { "pointsPerSecond": 5 } } },
        "tracks": [
            { "id": "notes", "mark": "tone", "channels": { "pitch": { "field": field } } }
        ]
    })
}

#[test]
fn f_327_the_sound_of_another_file_is_heard_from_its_first_row() {
    let mut player = Player::paused("place-file");
    let second = player.open("second.csv");
    // An open file is not a sound yet: the first one still stands where it was.
    assert_eq!(player.state()["positionS"], PLACE);
    player.sound(&notes(&second, "temp"));
    assert_eq!(player.state()["speed"], 2.0, "the speed is the listener's");
    player.starts_at_the_beginning();
}

#[test]
fn f_327_another_files_sound_does_not_start_by_itself() {
    let mut player = Player::paused("place-playing");
    let second = player.open("second.csv");
    player.ok(&json!({ "command": "transport_play" }));
    player.sound(&notes(&second, "temp"));
    player.starts_at_the_beginning();
}

#[test]
fn f_327_the_first_sound_that_the_app_writes_starts_at_the_beginning() {
    // "Make the sound" writes the spec itself (`spec_quick`).
    let mut player = Player::paused("place-quick");
    let second = player.open("second.csv");
    player.ok(&json!({ "command": "spec_quick",
        "args": { "dataset": second, "x": "day", "y": "rain" } }));
    player.compile();
    player.starts_at_the_beginning();
}

#[test]
fn f_327_a_function_starts_at_the_beginning() {
    let mut player = Player::paused("place-function");
    let opened = player.ok(&json!({ "command": "function_open",
        "args": { "expr": "x^2", "domain": [1.0, 10.0], "samples": 10 } }));
    let id = opened["dataset"]["id"].as_str().unwrap().to_owned();
    let mut spec = notes(&id, "y");
    spec["substrate"]["time"]["field"] = json!("x");
    player.sound(&spec);
    player.starts_at_the_beginning();
}

#[test]
fn f_327_undo_back_to_the_first_file_starts_at_the_beginning() {
    let mut player = Player::paused("place-undo");
    let second = player.open("second.csv");
    player.sound(&notes(&second, "temp"));
    player.seek(PLACE);
    player.ok(&json!({ "command": "history_undo" }));
    player.compile();
    player.starts_at_the_beginning();
}

#[test]
fn f_327_a_project_that_is_opened_starts_at_the_beginning() {
    // Its dataset may well have the ID that the last project's had.
    let mut player = Player::paused("place-project");
    let path = player.dir.path().join("saved.sonarithm");
    player
        .ok(&json!({ "command": "project_save_as", "args": { "path": path, "embedData": true } }));
    player.seek(PLACE);
    player.ok(&json!({ "command": "project_open", "args": { "path": path } }));
    player.compile();
    player.starts_at_the_beginning();
}

#[test]
fn f_327_an_edit_on_the_same_data_keeps_the_place_and_the_loop() {
    let mut player = Player::paused("place-edit");
    let loop_range = player.state()["loopRange"].clone();
    assert_ne!(loop_range, Value::Null);
    // Another field of the same file, and another pitch range: one listens, changes something
    // and goes on listening.
    let mut spec = notes("d1", "rain");
    for _ in 0..2 {
        player.sound(&spec);
        let state = player.state();
        assert_eq!(state["positionS"], PLACE, "{state}");
        assert_eq!(state["status"], "paused", "{state}");
        assert_eq!(state["loopRange"], loop_range, "{state}");
        spec["tracks"][0]["channels"]["pitch"]["range"] = json!({ "hz": [400.0, 1400.0] });
    }
    let rest: Vec<f64> = player
        .starts()
        .into_iter()
        .filter(|&at| at >= PLACE)
        .collect();
    assert_eq!(player.play(), rest, "Play goes on from there");
}

#[test]
fn f_327_a_loop_over_the_whole_sound_goes_on_covering_it_and_a_part_keeps_its_seconds() {
    let mut player = Player::paused("place-loop");
    let part = player.state()["loopRange"].clone();
    let mut spec = notes("d1", "temp");
    let pace = |spec: &mut Value, rows: f64| {
        spec["substrate"]["time"]["pace"]["pointsPerSecond"] = json!(rows);
    };
    pace(&mut spec, 2.5);
    player.sound(&spec);
    let state = player.state();
    assert_eq!(state["loopRange"], part, "{state}");

    let whole = |state: &Value| json!({ "startS": 0.0, "endS": state["durationS"] });
    let range = whole(&state);
    player.ok(&json!({ "command": "transport_set_loop", "args": { "range": range } }));
    // Longer, then shorter than it was.
    let mut lasted = state["durationS"].as_f64().unwrap();
    for (rows, longer) in [(1.0, true), (5.0, false)] {
        pace(&mut spec, rows);
        player.sound(&spec);
        let state = player.state();
        let lasts = state["durationS"].as_f64().unwrap();
        assert_eq!(lasts > lasted, longer, "{state}");
        assert_eq!(state["loopRange"], whole(&state), "{state}");
        lasted = lasts;
    }
}

#[test]
fn f_328_a_series_that_was_taken_out_is_heard_again_in_another_files_sound() {
    let mut player = Player::new("place-filter");
    player.open("first.csv");
    let two = |dataset: &str| {
        let mut spec = notes(dataset, "temp");
        let mut rain = spec["tracks"][0].clone();
        rain["id"] = json!("rain");
        rain["channels"]["pitch"]["field"] = json!("rain");
        spec["tracks"].as_array_mut().unwrap().push(rain);
        spec
    };
    player.sound(&two("d1"));
    for verb in [
        json!({ "verb": "landmark", "landmark": "filters" }),
        json!({ "verb": "into" }),
        json!({ "verb": "activate" }),
    ] {
        player.ok(&json!({ "command": "nav_move", "args": { "verb": verb } }));
    }
    assert_eq!(player.state()["excludedTracks"], json!(["notes"]));
    // An edit on the same data leaves it out still.
    let mut edited = two("d1");
    edited["substrate"]["time"]["pace"]["pointsPerSecond"] = json!(4);
    player.sound(&edited);
    assert_eq!(player.state()["excludedTracks"], json!(["notes"]));

    // Another file has a track of the same name: it was never taken out.
    let second = player.open("second.csv");
    player.sound(&two(&second));
    assert_eq!(player.state()["excludedTracks"], json!([]));
    let score = player.app.transport.loaded().unwrap();
    assert!(
        score
            .tracks
            .iter()
            .any(|track| track.id.as_str() == "notes")
    );
    // Nor does it come back out with the first file.
    player.sound(&two("d1"));
    assert_eq!(player.state()["excludedTracks"], json!([]));
}

#[test]
fn f_327_a_compile_that_fails_leaves_the_sound_and_its_place() {
    let mut player = Player::paused("place-failed");
    let second = player.open("second.csv");
    let bad = notes(&second, "no such field").to_string();
    player.ok(&json!({ "command": "spec_set", "args": { "text": bad } }));
    let report = player.ok(&json!({ "command": "compile" }));
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(player.state()["positionS"], PLACE);
    // The sound that is loaded is still the first file's, so going on with it keeps the place.
    player.sound(&notes("d1", "rain"));
    assert_eq!(player.state()["positionS"], PLACE);
}

#[test]
fn f_327_the_source_says_which_data_it_is_and_not_the_rest_of_the_spec() {
    let same = |before: Value, now: Value| {
        let [before, now] = [before, now].map(|source| serde_json::from_value(source).unwrap());
        super::same_data(&before, &now)
    };
    let dataset = |id| json!({ "kind": "dataset", "id": id });
    assert!(same(dataset("d1"), dataset("d1")));
    assert!(!same(dataset("d1"), dataset("d2")));

    let file = |path, sheet| json!({ "kind": "file", "path": path, "sheet": sheet });
    let read = json!({ "kind": "file", "path": "a.xlsx", "sheet": "one", "format": "xlsx" });
    assert!(same(file("a.xlsx", "one"), read));
    assert!(!same(file("a.xlsx", "one"), file("a.xlsx", "two")));
    assert!(!same(file("a.xlsx", "one"), file("b.xlsx", "one")));

    let function = |expr, to, samples| json!({ "kind": "function", "expr": expr, "domain": [0.0, to], "samples": samples });
    assert!(same(function("x", 1.0, 10), function("x", 1.0, 99)));
    assert!(!same(function("x", 1.0, 10), function("x^2", 1.0, 10)));
    assert!(!same(function("x", 1.0, 10), function("x", 2.0, 10)));

    let chart = |path, extractor| json!({ "kind": "chart", "path": path, "extractor": extractor });
    assert!(same(chart("a.svg", "auto"), chart("a.svg", "svg")));
    assert!(!same(chart("a.svg", "auto"), chart("b.svg", "auto")));

    let inline = |y| json!({ "kind": "inline", "values": [{ "x": 1, "y": y }] });
    assert!(same(inline(1), inline(1)));
    assert!(!same(inline(1), inline(2)));
    assert!(!same(inline(1), dataset("d1")));
}
