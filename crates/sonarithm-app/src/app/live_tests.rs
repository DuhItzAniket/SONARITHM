// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Listening to a live stream ("Listen live"; ADR-0017): one test for each finding of the
//! design's §3 and of its two reviews. The number in a name is the finding's; `x` marks one
//! found while the nine were checked. The stream follows a local file, so nothing touches
//! the network, and the output is the silent device.

#![allow(
    clippy::panic,
    reason = "tests; clippy treats their helpers as non-test code"
)]

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonarithm_core::score::TrackRole;
use sonarithm_core::{Score, ScoreEvent};

use crate::ipc::{Event, IpcError};
use crate::testing::TempDir;
use crate::transport::Heard;
use crate::{App, AppConfig, AudioOutput, CollectingSink};

/// How long a test waits for something that comes within a second or two.
const LIMIT: Duration = Duration::from_secs(12);

/// How long a test waits until the last row has been played. Only the silent device's clock
/// counts, which runs slower than real time on a busy machine.
const HEARD_LIMIT: Duration = Duration::from_secs(90);

struct Live {
    app: App,
    sink: CollectingSink,
    dir: TempDir,
    file: PathBuf,
}

impl Live {
    /// An app that follows an empty file as stream `s1`.
    fn new(label: &str) -> Self {
        Self::with_audio(label, AudioOutput::null())
    }

    fn with_audio(label: &str, audio: AudioOutput) -> Self {
        let dir = TempDir::new(label);
        let sink = CollectingSink::new();
        let config = AppConfig::new(dir.path().join("config")).with_audio(audio);
        let app = App::new(config, Arc::new(sink.clone())).unwrap();
        let file = dir.path().join("live.ndjson");
        std::fs::write(&file, "").unwrap();
        let mut live = Self {
            app,
            sink,
            dir,
            file,
        };
        let offer = live.ok(&json!({ "command": "stream_offer",
            "args": { "transport": "tail", "path": live.file } }));
        live.ok(&json!({ "command": "stream_connect", "args": { "token": offer["token"] } }));
        // A followed file is read from its end, so rows count once it is open.
        live.wait("the stream does not connect", |live| {
            let list = live.command("stream_list");
            (list["streams"][0]["connection"] == "connected").then_some(())
        });
        live
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    fn command(&mut self, command: &str) -> Value {
        self.ok(&json!({ "command": command }))
    }

    /// Opens a CSV of `day` and `temp`, a level of 5, and compiles a spec that plays it.
    fn open_and_compile_a_file(&mut self) {
        let csv = self.dir.path().join("old.csv");
        std::fs::write(&csv, "day,temp\n0,5\n1,5\n2,5\n3,5\n4,5\n5,5\n").unwrap();
        self.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
        self.spec(
            &json!({ "kind": "dataset", "id": "d1" }),
            &json!({}),
            "temp",
        );
        assert_eq!(self.command("compile")["ok"], true);
        assert_eq!(self.state()["loaded"], true);
    }

    /// Sets a spec that plays `field` of `source`, with `time` as its time section.
    fn spec(&mut self, source: &Value, time: &Value, field: &str) {
        let spec = json!({
            "specVersion": "0.1",
            "data": { "source": source },
            "substrate": { "time": time },
            "tracks": [{ "id": field, "mark": "tone", "channels": { "pitch": { "field": field } } }]
        });
        self.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
    }

    /// Sets a spec that plays `temp` of the stream, 20 rows a second.
    fn stream_spec(&mut self) {
        let source = json!({ "kind": "stream", "transport": "tail", "path": "live.ndjson" });
        self.spec(
            &source,
            &json!({ "pace": { "pointsPerSecond": 20 } }),
            "temp",
        );
    }

    fn start(&mut self, play: bool) -> Value {
        self.ok(&json!({ "command": "live_start", "args": { "stream": "s1", "play": play } }))
    }

    /// Adds rows `from..to` of `{ day, temp }`.
    fn rows(&self, from: u32, to: u32, temp: impl Fn(u32) -> f64) {
        let mut out = std::fs::OpenOptions::new()
            .append(true)
            .open(&self.file)
            .unwrap();
        let text: Vec<String> = (from..to)
            .map(|day| format!("{}\n", json!({ "day": day, "temp": temp(day) })))
            .collect();
        out.write_all(text.concat().as_bytes()).unwrap();
    }

    fn state(&mut self) -> Value {
        self.command("transport_state")
    }

    fn loaded(&self) -> Option<Arc<Score>> {
        self.app.transport.loaded()
    }

    /// Waits until the engine has played what `done` looks for, however slow the machine is.
    fn wait_heard(&mut self, done: impl Fn(&[Heard]) -> bool) -> Vec<Heard> {
        let start = Instant::now();
        loop {
            let heard = self.app.transport.heard();
            if done(&heard) {
                return heard;
            }
            assert!(
                start.elapsed() < HEARD_LIMIT,
                "not all was played in {HEARD_LIMIT:?}: {heard:?}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Waits until `done`, and fails after [`LIMIT`] saying `what` did not happen.
    fn wait<T>(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> Option<T>) -> T {
        let start = Instant::now();
        loop {
            if let Some(found) = done(self) {
                return found;
            }
            assert!(
                start.elapsed() < LIMIT,
                "{what}: {}, said {:?}",
                self.state(),
                self.said()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Waits for a window with a note of the stream.
    fn window(&mut self) -> Arc<Score> {
        self.wait("no live window", |live| {
            live.loaded().filter(|score| !notes(score).is_empty())
        })
    }

    /// What was announced: the text, and whether it was spoken.
    fn said(&self) -> Vec<(String, bool)> {
        self.sink
            .events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Announcement(info) => Some((info.speech, !info.muted)),
                _ => None,
            })
            .collect()
    }
}

/// Each note's row and pitch.
fn notes(score: &Score) -> Vec<(u64, f64)> {
    score
        .tracks
        .iter()
        .flat_map(|track| &track.events)
        .filter_map(|event| match event {
            ScoreEvent::Note(note) => Some((note.src?.row, note.pitch.0)),
            _ => None,
        })
        .collect()
}

/// Finding 1: starting to listen unloads the old Score, so Play before the first row waits
/// and plays nothing of it.
#[test]
fn listen_live_1_nothing_of_the_old_score_sounds() {
    let mut live = Live::new("live-1");
    live.open_and_compile_a_file();
    live.stream_spec();
    let state = live.start(false);
    assert_eq!(
        (&state["live"], &state["liveStream"], &state["loaded"]),
        (&json!(true), &json!("s1"), &json!(false)),
        "{state}"
    );
    assert!(live.loaded().is_none(), "the old Score is unloaded");
    let state = live.command("transport_play");
    assert_eq!(
        (&state["status"], &state["liveWaiting"]),
        (&json!("playing"), &json!(true)),
        "{state}"
    );
    live.rows(0, 60, f64::from);
    live.window();
    live.wait("it does not play", |live| {
        let state = live.state();
        (state["status"] == "playing" && state["liveWaiting"] == false).then_some(())
    });
}

/// Finding 1 and B05's review, A11Y-15: `play` starts the sound with the first window. Pause,
/// Stop and Stop all audio cancel it while it waits, so nothing sounds later by itself.
#[test]
fn listen_live_1_a_start_that_waits_can_be_cancelled() {
    for cancel in ["transport_pause", "transport_stop", "stop_all"] {
        let mut live = Live::new(&format!("live-1-{cancel}"));
        live.stream_spec();
        let state = live.start(true);
        assert_eq!(
            (&state["status"], &state["liveWaiting"]),
            (&json!("playing"), &json!(true)),
            "{state}"
        );
        live.command(cancel);
        live.rows(0, 60, f64::from);
        std::thread::sleep(Duration::from_millis(1_800));
        let state = live.state();
        assert_ne!(state["status"], "playing", "{cancel}: {state}");
        assert_eq!(state["liveWaiting"], false, "{cancel}: {state}");
    }
}

/// Finding 2: with the spec the setup writes, a value keeps its pitch from one window to the
/// next, although the window's own values change.
#[test]
fn listen_live_2_a_value_keeps_its_pitch_across_windows() {
    let mut live = Live::new("live-2");
    live.ok(
        &json!({ "command": "spec_live", "args": { "stream": "s1", "sound":
        { "y": "temp", "time": null, "domain": [0, 100], "events": false } } }),
    );
    live.start(false);
    // Row 0 has the value 50 among values near it; later rows are far away.
    live.rows(0, 5, |day| 50.0 + f64::from(day));
    let first = notes(&live.window())[0].1;
    live.rows(5, 10, |day| if day == 9 { 50.0 } else { 95.0 });
    let later = live.wait("no second window", |live| {
        let score = live.loaded()?;
        let notes = notes(&score);
        notes.iter().find(|(row, _)| *row == 9).copied()
    });
    assert!((first - later.1).abs() < 1e-6, "{first} then {}", later.1);
}

/// Found while checking finding 2: a field's name can hold what a track ID cannot, such as a
/// space or a unit in brackets. The setup's spec is valid all the same.
#[test]
fn listen_live_x_any_field_name_can_be_heard() {
    for (index, field) in ["Temp (°C)", "co2 ppm", "2nd", "温度", "echometric.insights"]
        .into_iter()
        .enumerate()
    {
        let mut live = Live::new(&format!("live-name-{index}"));
        let mut out = std::fs::OpenOptions::new()
            .append(true)
            .open(&live.file)
            .unwrap();
        for value in 0..40 {
            writeln!(out, "{}", json!({ field: value })).unwrap();
        }
        live.ok(
            &json!({ "command": "spec_live", "args": { "stream": "s1", "sound":
            { "y": field, "time": null, "domain": [0, 100], "events": false } } }),
        );
        live.start(false);
        live.window();
    }
}

/// Finding 3: without a time field the spec's window counts rows at the spec's pace, so a
/// window compiles a bounded number of them.
#[test]
fn listen_live_3_a_window_without_a_time_field_is_bounded() {
    let mut live = Live::new("live-3");
    let source = json!({ "kind": "stream", "transport": "tail", "path": "live.ndjson",
        "window": { "s": 5 } });
    live.spec(
        &source,
        &json!({ "pace": { "pointsPerSecond": 20 } }),
        "temp",
    );
    live.start(false);
    live.rows(0, 2_000, |day| f64::from(day % 7));
    let score = live.window();
    assert_eq!(notes(&score).len(), 100, "5 s at 20 rows a second");
}

/// Finding 4: without a time field the setup's pace is the rate at which rows come, so
/// playback neither runs dry nor falls behind; with one, a second is a second.
#[test]
fn listen_live_4_the_pace_follows_the_data() {
    let mut live = Live::new("live-4");
    let begin = Instant::now();
    let mut sent = 0;
    let sound = live.wait("no sound is suggested", |live| {
        // 40 rows a second.
        let due = u32::try_from(begin.elapsed().as_millis() / 25).unwrap();
        live.rows(sent, due, |day| f64::from(day % 7));
        sent = due;
        let info = live.ok(&json!({ "command": "stream_fields", "args": { "id": "s1" } }));
        (!info["suggested"].is_null()).then(|| info["suggested"].clone())
    });
    let mut pace = |time: Value| -> Value {
        let mut sound = sound.clone();
        sound["y"] = json!("temp");
        sound["time"] = time;
        live.ok(&json!({ "command": "spec_live", "args": { "stream": "s1", "sound": sound } }));
        let spec = live.command("spec_get");
        let text: Value = serde_json::from_str(spec["text"].as_str().unwrap()).unwrap();
        text["substrate"]["time"]["pace"].clone()
    };
    let rate = pace(Value::Null)["pointsPerSecond"].as_f64().unwrap();
    assert!((25.0..=55.0).contains(&rate), "{rate} for 40 rows a second");
    assert_eq!(pace(json!("day")), json!({ "secondsPerUnit": 1 }));
}

/// Finding 5: while listening, Pause says "Paused." and no value of other data.
#[test]
fn listen_live_5_pause_says_no_value_of_other_data() {
    let mut live = Live::new("live-5");
    live.open_and_compile_a_file();
    live.stream_spec();
    live.start(true);
    live.rows(0, 60, f64::from);
    live.window();
    live.command("transport_pause");
    let paused = live.wait("Pause says nothing", |live| {
        live.said()
            .into_iter()
            .map(|(text, _)| text)
            .find(|text| text.starts_with("Paused"))
    });
    assert_eq!(paused.trim_end_matches('.'), "Paused");
}

/// Findings 6 and 7: Stop, and `live_stop`, end listening and unload the last window. A
/// window that comes later changes nothing, and the connection stays open.
#[test]
fn listen_live_6_and_7_stop_ends_listening_and_unloads() {
    for stop in ["transport_stop", "live_stop"] {
        let mut live = Live::new(&format!("live-6-{stop}"));
        live.stream_spec();
        live.start(true);
        live.rows(0, 60, f64::from);
        live.window();
        live.command(stop);
        live.rows(60, 120, f64::from);
        std::thread::sleep(Duration::from_millis(1_500));
        let state = live.state();
        assert_eq!(
            (&state["live"], &state["loaded"], &state["status"]),
            (&json!(false), &json!(false), &json!("stopped")),
            "{stop}: {state}"
        );
        assert_eq!(state["positionS"], 0.0, "{stop}: {state}");
        let streams = live.command("stream_list");
        assert_eq!(streams["streams"][0]["connection"], "connected", "{stop}");
    }
}

/// Finding 8: a compile checks a stream spec against the rows received and does not end
/// listening; before any row has come it is fine and has no Score.
#[test]
fn listen_live_8_a_compile_checks_a_stream_spec() {
    let mut live = Live::new("live-8");
    live.stream_spec();
    let report = live.command("compile");
    assert_eq!(
        (&report["ok"], &report["score"]),
        (&json!(true), &json!(null))
    );
    live.start(false);
    live.rows(0, 60, f64::from);
    live.window();
    let report = live.command("compile");
    assert_eq!(report["ok"], true, "{report}");
    assert!(!report["score"].is_null(), "{report}");
    assert_eq!(live.state()["live"], true, "listening goes on");

    let source = json!({ "kind": "stream", "transport": "tail", "path": "live.ndjson" });
    live.spec(
        &source,
        &json!({ "pace": { "pointsPerSecond": 20 } }),
        "load",
    );
    let report = live.command("compile");
    assert_eq!(
        report["ok"], false,
        "the stream has no field load: {report}"
    );
    assert_eq!(live.state()["live"], true, "and what was heard goes on");
}

/// B05's and PLOTSONA's reviews: a compile of any other spec that fails while listening ends
/// live mode properly. Before, the worker was gone and the transport said it was live.
#[test]
fn listen_live_8_a_failed_compile_leaves_live_mode() {
    let mut live = Live::new("live-8-failed");
    live.open_and_compile_a_file();
    live.stream_spec();
    live.start(true);
    live.rows(0, 60, f64::from);
    live.window();
    live.spec(
        &json!({ "kind": "dataset", "id": "d1" }),
        &json!({}),
        "nothing",
    );
    assert_eq!(live.command("compile")["ok"], false);
    let state = live.state();
    assert_eq!(
        (&state["live"], &state["liveStream"], &state["loaded"]),
        (&json!(false), &json!(null), &json!(false)),
        "{state}"
    );
    live.wait("the end is not said", |live| {
        live.said()
            .iter()
            .any(|(text, spoken)| *spoken && text == "Stopped listening to live.ndjson.")
            .then_some(())
    });
}

/// The design's §6: another project ends listening, and says so.
#[test]
fn listen_live_a_new_project_ends_listening() {
    let mut live = Live::new("live-new-project");
    live.stream_spec();
    live.start(true);
    live.rows(0, 60, f64::from);
    live.window();
    live.command("project_new");
    let state = live.state();
    assert_eq!(
        (&state["live"], &state["loaded"], &state["liveWaiting"]),
        (&json!(false), &json!(false), &json!(false)),
        "{state}"
    );
    live.wait("the end is not said", |live| {
        live.said()
            .iter()
            .any(|(text, _)| text == "Stopped listening to live.ndjson.")
            .then_some(())
    });
    let streams = live.command("stream_list");
    assert_eq!(streams["streams"][0]["connection"], "connected");
}

/// Finding 9: a window that cannot be compiled is said, as an error, once.
#[test]
fn listen_live_9_a_window_that_fails_is_said_once() {
    let mut live = Live::new("live-9");
    let source = json!({ "kind": "stream", "transport": "tail", "path": "live.ndjson" });
    live.spec(
        &source,
        &json!({ "pace": { "pointsPerSecond": 20 } }),
        "load",
    );
    live.start(true);
    live.rows(0, 60, f64::from);
    let failures = |live: &Live| -> usize {
        live.said()
            .iter()
            .filter(|(text, spoken)| *spoken && text.starts_with("Live sound: "))
            .count()
    };
    live.wait("the failure is not said", |live| {
        (failures(live) > 0).then_some(())
    });
    live.rows(60, 120, f64::from);
    std::thread::sleep(Duration::from_millis(2_200));
    assert_eq!(failures(&live), 1, "{:?}", live.said());
}

/// A tenth: a time field that starts again from 0, as after a sensor restarts, must not
/// freeze the timeline. The rows after it get their own place, after the ones before.
#[test]
fn listen_live_x_a_time_that_starts_again_plays_on() {
    let mut live = Live::new("live-10");
    let source = json!({ "kind": "stream", "transport": "tail", "path": "live.ndjson",
        "window": { "s": 30 } });
    let time = json!({ "field": "day", "pace": { "secondsPerUnit": 0.1 } });
    live.spec(&source, &time, "temp");
    live.start(true);
    live.rows(100, 160, f64::from);
    live.window();
    let before = live.state()["durationS"].as_f64().unwrap();
    // The restarted sensor counts from 0. Its rows are the newest, so they are at the end of
    // the timeline; sorted by their times they would lie before the old ones, unheard until
    // the sensor's clock had caught up.
    live.rows(0, 30, f64::from);
    let (end, last) = live.wait("the new rows are not at the end", |live| {
        let score = live.loaded()?;
        let last = score
            .tracks
            .iter()
            .flat_map(|track| &track.events)
            .rev()
            .find_map(|event| match event {
                ScoreEvent::Note(note) => Some((note.t.0 + note.dur.0, note.pitch.0)),
                _ => None,
            })?;
        (score.header.duration.0 > before + 1.0).then_some((score.header.duration.0, last))
    });
    assert!((last.0 - end).abs() < 1e-6, "the last note ends the window");
    assert!(
        end < before + 4.0,
        "{end} s after {before} s: no gap for the lost clock"
    );
    // Until it has been heard, the last window from before is there too: the rows of 30 units
    // of time, from 129 to 159.
    let score = live.loaded().unwrap();
    assert_eq!(notes(&score).len(), 31 + 30);
}

/// PLOTSONA's review: a filter set on an earlier Score does not leave a stream's track of
/// the same name out.
#[test]
fn listen_live_an_old_filter_does_not_silence_a_stream() {
    let mut live = Live::new("live-filter");
    live.open_and_compile_a_file();
    for verb in [
        json!({ "verb": "landmark", "landmark": "filters" }),
        json!({ "verb": "into" }),
        json!({ "verb": "activate" }),
    ] {
        live.ok(&json!({ "command": "nav_move", "args": { "verb": verb } }));
    }
    assert_eq!(live.state()["excludedTracks"], json!(["temp"]));
    live.stream_spec();
    let state = live.start(true);
    assert_eq!(state["excludedTracks"], json!([]), "{state}");
    live.rows(0, 60, f64::from);
    live.window();
    // And the listener learns that the filter is off.
    live.wait("nothing says that the filter is off", |live| {
        live.said()
            .contains(&(
                "Listening live to live.ndjson, about 2 seconds behind. Filters are off."
                    .to_owned(),
                true,
            ))
            .then_some(())
    });
}

/// PLOTSONA's and B05's reviews: while listening, the old Score gives no tone, the explorer
/// does not read it, and it is not exported as if it were what is heard.
#[test]
fn listen_live_nothing_reads_the_old_score() {
    let mut live = Live::new("live-old-score");
    live.open_and_compile_a_file();
    live.stream_spec();
    live.start(false);
    let refused = |live: &mut Live, request: Value| -> String {
        let err = live.send(&request).unwrap_err();
        assert!(err.message.contains("live"), "a plain reason: {err}");
        err.code
    };
    for step in ["next", "activate"] {
        let moved =
            live.ok(&json!({ "command": "nav_move", "args": { "verb": { "verb": step } } }));
        assert_eq!(
            (&moved["outcome"], &moved["reason"], &moved["cue"]),
            (&json!("invalid"), &json!("liveMonitoring"), &json!(false)),
            "{moved}"
        );
    }
    live.command("nav_where");
    live.wait("the explorer does not say why", |live| {
        let said = live.said();
        (said
            .iter()
            .filter(|(text, _)| text.contains("while you listen live"))
            .count()
            == 3)
            .then_some(())
    });
    let to = live.dir.path().join("out.wav");
    let export = json!({ "command": "export_render", "args": { "options": { "path": to } } });
    refused(&mut live, export);
    assert!(!to.exists());
    // A move in the table is still a move; it only gives no tone.
    let moved = live.ok(&json!({ "command": "cursor_set",
        "args": { "dataset": "d1", "row": 2, "origin": "table" } }));
    assert_eq!(moved["row"], 2);
    // The first tone would open the output.
    assert_eq!(
        live.state()["device"],
        Value::Null,
        "no tone of the old Score"
    );
}

/// The design's §6: a live stream has one speed and no loop; asking for another is refused.
#[test]
fn listen_live_has_one_speed_and_no_loop() {
    let mut live = Live::new("live-speed");
    live.open_and_compile_a_file();
    live.ok(&json!({ "command": "transport_set_speed", "args": { "speed": 2.0 } }));
    live.stream_spec();
    let state = live.start(false);
    assert_eq!(state["speed"], 1.0, "{state}");
    for request in [
        json!({ "command": "transport_set_speed", "args": { "speed": 2.0 } }),
        json!({ "command": "transport_set_loop", "args": { "range": { "startS": 0.0, "endS": 1.0 } } }),
    ] {
        let err = live.send(&request).unwrap_err();
        assert!(err.message.contains("live"), "{err}");
    }
    assert_eq!(live.state()["speed"], 1.0);
}

/// The design's §6: stopping the stream that is heard ends listening.
#[test]
fn listen_live_stopping_the_stream_ends_listening() {
    let mut live = Live::new("live-stream-stop");
    live.stream_spec();
    live.start(true);
    live.rows(0, 60, f64::from);
    live.window();
    live.ok(&json!({ "command": "stream_stop", "args": { "id": "s1" } }));
    let state = live.state();
    assert_eq!(
        (&state["live"], &state["loaded"]),
        (&json!(false), &json!(false)),
        "{state}"
    );
}

/// A compile the user did not ask for, as after a chart's correction, cannot end listening:
/// the session's spec is the stream's, and its compile only checks it.
#[test]
fn listen_live_a_compile_of_the_session_never_ends_listening() {
    let mut live = Live::new("live-unasked");
    live.stream_spec();
    // Sent before the UI has heard that listening started.
    live.start(true);
    assert_eq!(live.command("compile")["ok"], true);
    let state = live.state();
    assert_eq!(
        (&state["live"], &state["liveWaiting"]),
        (&json!(true), &json!(true))
    );
    live.rows(0, 60, f64::from);
    live.window();
}

/// The design's §7 and B05's review: what is said, in order. "Listening live" comes before
/// the first sound, which waits for it; nothing polite talks over the sound; and it all is
/// said once.
#[test]
fn listen_live_says_what_happens() {
    let mut live = Live::new("live-says");
    live.stream_spec();
    live.start(true);
    let said = |live: &Live, start: &str| -> usize {
        live.said()
            .iter()
            .filter(|(text, spoken)| *spoken && text.starts_with(start))
            .count()
    };
    live.wait("nothing says that it waits", |live| {
        (said(live, "Waiting for data from live.ndjson") == 1).then_some(())
    });
    live.rows(0, 60, f64::from);
    live.wait("the start is not said", |live| {
        // No filter was on, so nothing is said about filters.
        live.said()
            .contains(&(
                "Listening live to live.ndjson, about 2 seconds behind.".to_owned(),
                true,
            ))
            .then_some(())
    });
    let state = live.state();
    assert_eq!(
        state["liveWaiting"], true,
        "the sound waits for the words: {state}"
    );
    live.wait("the sound does not start", |live| {
        (live.state()["liveWaiting"] == false).then_some(())
    });
    // It runs dry, and after ten seconds without data that is said, once.
    live.wait("nothing says that no data comes", |live| {
        (said(live, "No new data from live.ndjson") == 1).then_some(())
    });
    std::thread::sleep(Duration::from_millis(1_500));
    live.command("live_stop");
    live.wait("the end is not said", |live| {
        (said(live, "Stopped listening to live.ndjson") == 1).then_some(())
    });
    for text in ["Waiting", "Listening", "No new data", "Stopped"] {
        assert_eq!(said(&live, text), 1, "{text}: {:?}", live.said());
    }
}

/// B05's review: a pause of the stream is its own news, so "No new data" does not follow it.
#[test]
fn listen_live_a_paused_stream_is_not_called_quiet() {
    let mut live = Live::new("live-paused-stream");
    live.stream_spec();
    live.start(true);
    live.rows(0, 60, f64::from);
    live.window();
    live.ok(&json!({ "command": "stream_pause", "args": { "id": "s1" } }));
    std::thread::sleep(Duration::from_millis(11_500));
    let said = live.said();
    assert!(
        !said.iter().any(|(text, _)| text.starts_with("No new data")),
        "{said:?}"
    );
}

/// Speech off: the same texts are logged and not spoken, the sound does not wait for them,
/// and a window that fails is spoken all the same.
#[test]
fn listen_live_with_speech_off_only_a_failure_is_spoken() {
    let mut live = Live::new("live-speech-off");
    live.ok(&json!({ "command": "modality_toggle", "args": { "modality": "speech" } }));
    let source = json!({ "kind": "stream", "transport": "tail", "path": "live.ndjson" });
    live.spec(
        &source,
        &json!({ "pace": { "pointsPerSecond": 20 } }),
        "load",
    );
    live.start(true);
    live.rows(0, 60, f64::from);
    live.wait("the failure is not said", |live| {
        live.said()
            .iter()
            .any(|(text, spoken)| *spoken && text.starts_with("Live sound"))
            .then_some(())
    });
    let said = live.said();
    let waiting = said
        .iter()
        .find(|(text, _)| text.starts_with("Waiting for data"));
    assert_eq!(waiting.map(|(_, spoken)| *spoken), Some(false), "{said:?}");
}

/// A sensor that writes five rows a second for `seconds` and restarts its clock halfway:
/// each row's `temp` is its number, so each row has a pitch of its own.
fn sensor(file: PathBuf, seconds: u32) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut out = std::fs::OpenOptions::new().append(true).open(file).unwrap();
        let (begin, rows) = (Instant::now(), seconds * 5);
        for row in 0..rows {
            let due = begin + Duration::from_millis(200) * row;
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
            let t = f64::from(row % (rows / 2)) / 5.0;
            writeln!(out, "{}", json!({ "t": t, "temp": row })).unwrap();
        }
    })
}

/// T-14 and F-266 along the app's own path, from the consent to the stop: a growing file is
/// followed, set up with the suggested sound and listened to while its sensor restarts.
/// Every row from the first one heard on is heard, once and in order; then the stream is
/// paused and hidden, and says and plays nothing more.
fn follow_a_sensor(label: &str, seconds: u32) {
    let mut live = Live::new(label);
    // The pitch of each row, from a table of all of them.
    let rows = seconds * 5;
    let table: Vec<String> = (0..rows).map(|row| row.to_string()).collect();
    let csv = live.dir.path().join("all.csv");
    std::fs::write(&csv, format!("temp\n{}\n", table.join("\n"))).unwrap();
    live.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
    let feed = sensor(live.file.clone(), seconds);
    let mut sound = live.wait("no sound is suggested", |live| {
        let info = live.ok(&json!({ "command": "stream_fields", "args": { "id": "s1" } }));
        (!info["suggested"].is_null()).then(|| info["suggested"].clone())
    });
    assert_eq!((&sound["y"], &sound["time"]), (&json!("temp"), &json!("t")));
    // The listener knows the sensor's range.
    sound["domain"] = json!([0, rows]);
    let written = json!({ "command": "spec_live", "args": { "stream": "s1", "sound": sound } });
    live.ok(&written);
    let mut all: Value =
        serde_json::from_str(live.command("spec_get")["text"].as_str().unwrap()).unwrap();
    all["data"]["source"] = json!({ "kind": "dataset", "id": "d1" });
    all["substrate"] = json!({ "time": { "pace": { "pointsPerSecond": 5 } } });
    live.ok(&json!({ "command": "spec_set", "args": { "text": all.to_string() } }));
    assert_eq!(live.command("compile")["ok"], true);
    let pitches: Vec<f64> = notes(&live.loaded().unwrap())
        .iter()
        .map(|note| note.1)
        .collect();
    assert_eq!(pitches.len(), rows as usize);
    let row_of = |cents: f64| -> usize {
        let row = pitches.partition_point(|pitch| *pitch < cents - 1e-6);
        assert!(
            (pitches[row] - cents).abs() < 1e-6,
            "{cents} cents is no row's pitch"
        );
        row
    };
    live.ok(&written);
    live.start(true);

    // The rows the engine has played, in order.
    feed.join().unwrap();
    let last = pitches.len() - 1;
    let heard: Vec<usize> = live
        .wait_heard(|heard| heard.last().is_some_and(|note| row_of(note.cents) == last))
        .iter()
        .map(|note| row_of(note.cents))
        .collect();
    let expected: Vec<usize> = (heard[0]..=last).collect();
    assert_eq!(heard, expected, "every row once and in order");
    // The restart is in it.
    assert!(heard[0] < pitches.len() / 2, "{heard:?}");
    let events = live.sink.events();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::LiveNotice { .. }))
    );

    // The rest of T-14: paused and hidden, more rows change nothing and nothing is spoken.
    live.ok(&json!({ "command": "stream_set",
        "args": { "id": "s1", "paused": true, "hidden": true } }));
    std::thread::sleep(Duration::from_millis(1_500));
    let (end, spoken) = (live.state()["durationS"].clone(), live.said());
    live.rows(0, 20, f64::from);
    std::thread::sleep(Duration::from_secs(11));
    assert_eq!(
        live.state()["durationS"],
        end,
        "no row is taken while paused"
    );
    let new: Vec<_> = live
        .said()
        .into_iter()
        .skip(spoken.len())
        .filter(|(_, spoken)| *spoken)
        .collect();
    assert!(new.is_empty(), "{new:?}");
    assert_eq!(live.command("live_stop")["live"], false);
}

#[test]
fn t_14_a_sensor_that_restarts_is_heard_row_by_row() {
    follow_a_sensor("live-sensor", 20);
}

/// The same for a minute, with the restart after 30 seconds.
#[test]
#[ignore = "takes over a minute; run it with --run-ignored all"]
fn t_14_a_sensor_is_followed_for_a_minute() {
    follow_a_sensor("live-sensor-minute", 60);
}

/// The live notices so far.
fn notices(live: &Live) -> Vec<IpcError> {
    live.sink
        .events()
        .into_iter()
        .filter_map(|event| match event {
            Event::LiveNotice { error } => Some(error),
            _ => None,
        })
        .collect()
}

/// Adds rows of the time `t` and `temp`.
fn timed(live: &Live, rows: impl Iterator<Item = (f64, f64)>) {
    let mut out = std::fs::OpenOptions::new()
        .append(true)
        .open(&live.file)
        .unwrap();
    let text: Vec<String> = rows
        .map(|(t, temp)| format!("{}\n", json!({ "t": t, "temp": temp })))
        .collect();
    out.write_all(text.concat().as_bytes()).unwrap();
}

/// F-268: without a window the newest 30 seconds of sound are used, also when the time field
/// counts milliseconds or the pace does not follow it; and that is said once for a listen and
/// once for a compile, not for each window.
#[test]
fn listen_live_without_a_window_has_thirty_seconds_and_a_warning() {
    // 100 rows, 50 ms apart, are all in it. In the field's units it would be the last one.
    let milliseconds = json!({ "field": "t", "pace": { "secondsPerUnit": 0.001 } });
    // 700 rows in 0.7 s of the field: 600 of them sound for 30 s.
    let by_rows = json!({ "field": "t", "pace": { "pointsPerSecond": 20 } });
    for (label, time, rows, step, expected) in [
        ("live-default-ms", milliseconds, 100_u32, 50.0, 100),
        ("live-default-rows", by_rows, 700, 0.001, 600),
    ] {
        let mut live = Live::new(label);
        let source = json!({ "kind": "stream", "transport": "tail", "path": "live.ndjson" });
        live.spec(&source, &time, "temp");
        live.start(true);
        timed(
            &live,
            (0..rows).map(|n| (f64::from(n) * step, f64::from(n % 7))),
        );
        live.wait("not the rows of 30 seconds", |live| {
            (notes(&*live.loaded()?).len() == expected).then_some(())
        });
        // More windows, and no more warnings.
        timed(&live, (rows..rows + 5).map(|n| (f64::from(n) * step, 1.0)));
        std::thread::sleep(Duration::from_millis(2_500));
        let codes: Vec<String> = notices(&live).into_iter().map(|error| error.code).collect();
        assert_eq!(codes, ["SNR-SPEC-049"], "{label}");
        let report = live.command("compile");
        let warnings = report["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|diagnostic| diagnostic["code"] == "SNR-SPEC-049")
            .count();
        assert_eq!((&report["ok"], warnings), (&json!(true), 1), "{report}");
    }
}

/// F-268: a slow sensor whose rows span seven hours still plays, since a window holds 30
/// seconds of them; a window that no Score can hold is refused before anything is unloaded.
#[test]
fn listen_live_goes_on_after_six_hours_of_data() {
    let mut live = Live::new("live-hours");
    let time = json!({ "field": "t", "pace": { "secondsPerUnit": 1 } });
    let mut source = json!({ "kind": "stream", "transport": "tail", "path": "live.ndjson" });
    // One row a minute.
    timed(
        &live,
        (0..420).map(|n| (f64::from(n) * 60.0, f64::from(n % 7))),
    );
    source["window"] = json!({ "s": 21_600 });
    live.spec(&source, &time, "temp");
    let refused = live
        .send(&json!({ "command": "live_start", "args": { "stream": "s1", "play": true } }))
        .unwrap_err();
    assert_eq!(refused.code, "SNR-APP-073");
    assert_eq!(live.state()["live"], false);
    // The longest one that is allowed compiles, and so does none.
    for window in [json!({ "s": 21_540 }), Value::Null] {
        source["window"] = window;
        live.spec(&source, &time, "temp");
        live.start(true);
        live.window();
        live.command("live_stop");
    }
    let failed = notices(&live)
        .into_iter()
        .any(|error| error.code == "SNR-APP-074");
    assert!(!failed, "{:?}", notices(&live));
}

/// A slow sensor, one row a minute: a window of 30 seconds holds one row. `spec` sets what is
/// heard. Each row is played once, by every track. The rows come faster here than their times
/// say, so that nobody waits for minutes: each a second after the one before was played.
fn slow_sensor(label: &str, spec: impl Fn(&mut Live)) {
    let mut live = Live::new(label);
    timed(&live, std::iter::once((0.0, 0.0)));
    live.wait("no row", |live| {
        (live.command("stream_list")["streams"][0]["received"] == 1).then_some(())
    });
    spec(&mut live);
    live.start(true);
    live.window();
    let tracks: Vec<String> = live
        .loaded()
        .unwrap()
        .tracks
        .iter()
        .filter(|track| !track.events.is_empty() && track.role == TrackRole::Data)
        .map(|track| track.id.to_string())
        .collect();
    let mut heard = Vec::new();
    for row in 0..=4_u32 {
        let at = f64::from(row) * 60.0;
        if row > 0 {
            timed(&live, std::iter::once((at, f64::from(row))));
        }
        heard = live.wait_heard(|heard| {
            tracks
                .iter()
                .all(|id| heard.iter().any(|h| h.track == *id && h.at > at - 1.0))
        });
        std::thread::sleep(Duration::from_secs(1));
    }
    for id in &tracks {
        let rows: Vec<f64> = heard
            .iter()
            .filter(|h| h.track == *id)
            .map(|h| (h.at / 60.0).round())
            .collect();
        assert_eq!(rows, [0.0, 1.0, 2.0, 3.0, 4.0], "{id}: {:?}", live.said());
    }
}

/// Follows a sensor of 5 rows a second for `rows` rows, which writes `burst` rows at a time.
/// Every row from the first one heard to the last one is played, once and in order.
fn follow_rows(live: &mut Live, rows: u32, burst: u32, mut meanwhile: impl FnMut(&Live, u32)) {
    let source = json!({ "kind": "stream", "transport": "tail", "path": "live.ndjson",
        "window": { "s": 30 } });
    let time = json!({ "field": "t", "pace": { "secondsPerUnit": 1 } });
    live.spec(&source, &time, "temp");
    let begin = Instant::now();
    live.start(true);
    let mut written = 0;
    while written < rows {
        let next = (written + burst).min(rows);
        timed(
            live,
            (written..next).map(|row| (f64::from(row) / 5.0, f64::from(row % 7))),
        );
        meanwhile(live, next);
        written = next;
        let due = begin + Duration::from_millis(200) * written;
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
    }
    let last = f64::from(rows - 1) / 5.0;
    let heard = live.wait_heard(|heard| heard.iter().any(|h| h.at > last - 0.01));
    assert_every_row(&heard, 5.0, rows);
    assert!(notices(live).is_empty(), "nothing was lost");
}

/// Every row from the first one played to the last of `rows` was played, once and in order,
/// at `rate` rows a second.
fn assert_every_row(heard: &[Heard], rate: f64, rows: u32) {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a few hundred rows of a test"
    )]
    let heard: Vec<i32> = heard.iter().map(|h| (h.at * rate).round() as i32).collect();
    let expected: Vec<i32> = (heard[0]..rows.cast_signed()).collect();
    assert_eq!(heard, expected, "every row once and in order");
}

/// F-313: rows that come in bursts, as from a sensor that sends every six seconds, are all
/// heard, once and in order. The playhead used to jump over half of each burst.
#[test]
fn listen_live_a_burst_of_rows_is_heard_row_by_row() {
    let mut live = Live::new("live-bursts");
    follow_rows(&mut live, 120, 30, |_, _| {});
}

/// F-313: when the control thread stops for some seconds, as on a busy machine, no row is
/// lost, also when windows pile up behind it.
#[test]
fn listen_live_a_stall_of_the_control_thread_loses_nothing() {
    let mut live = Live::new("live-stall-control");
    follow_rows(&mut live, 90, 1, |live, row| {
        if row == 40 {
            live.app.transport.stall(Duration::from_secs(4));
        }
    });
}

/// F-313: when the sound itself stops for some seconds, it goes on where it stopped and
/// catches up.
#[test]
fn listen_live_a_stall_of_the_output_loses_nothing() {
    let mut null = sonarithm_audio::NullConfig::new(48_000, 256);
    // About 3 seconds after the sound starts.
    null.stall = Some((560, Duration::from_millis(3_500)));
    let mut live = Live::with_audio("live-stall-output", AudioOutput::Null(null));
    follow_rows(&mut live, 90, 1, |_, _| {});
    let state = live.state();
    assert_eq!((&state["live"], state["xruns"] != 0), (&json!(true), true));
}

/// F-332: the silent output makes up a late wake of its thread by rendering what is due at once.
/// With 195 ms about once a second, no row is lost, none is played twice and no window is
/// refused.
#[test]
fn listen_live_an_output_that_renders_200_ms_at_once_loses_nothing() {
    static TIMES: sonarithm_audio::NullTimes = sonarithm_audio::NullTimes::new();
    let mut null = sonarithm_audio::NullConfig::new(48_000, 256);
    null.late = Some((190, Duration::from_millis(195)));
    null.times = Some(&TIMES);
    let mut live = Live::with_audio("live-late-output", AudioOutput::Null(null));
    follow_rows(&mut live, 90, 1, |_, _| {});
    assert!(TIMES.made_up() >= Duration::from_millis(195), "{TIMES}");
}

/// The spec the setup writes, with its window of 30 seconds.
#[test]
fn listen_live_a_slow_sensor_is_heard_as_the_setup_writes_it() {
    slow_sensor("live-slow-setup", |live| {
        let sound = json!({ "y": "temp", "time": "t", "domain": [0, 5], "events": false });
        live.ok(&json!({ "command": "spec_live", "args": { "stream": "s1", "sound": sound } }));
    });
}

/// The default window, for a tone and for a glide, which has a single point here.
#[test]
fn listen_live_a_slow_sensor_is_heard_with_the_default_window() {
    slow_sensor("live-slow-default", |live| {
        let track = |id: &str, mark: &str| {
            json!({ "id": id, "mark": mark, "channels": { "pitch": {
                "field": "temp", "scale": { "domain": [0, 5] } } } })
        };
        let spec = json!({
            "specVersion": "0.1",
            "data": { "source": { "kind": "stream", "transport": "tail", "path": "live.ndjson" } },
            "substrate": { "time": { "field": "t", "pace": { "secondsPerUnit": 1 } } },
            "tracks": [track("tone", "tone"), track("glide", "glide")]
        });
        live.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
    });
}

/// A glide with one point, which is what a slow sensor's window has, is not silent.
#[test]
fn listen_live_a_glide_of_one_row_sounds() {
    let snr = sonarithm::Sonarithm::builder()
        .with_default_engines()
        .build()
        .unwrap();
    let peak = |values: Value| -> i32 {
        let spec = json!({
            "specVersion": "0.1", "mode": "monitoring",
            "data": { "source": { "kind": "inline", "values": values } },
            "substrate": { "time": { "field": "t", "pace": { "secondsPerUnit": 1 } } },
            "tracks": [{ "id": "g", "mark": "glide", "channels": { "pitch": {
                "field": "temp", "scale": { "domain": [0, 5] } } } }]
        });
        let compiled = snr
            .compile_with(
                &sonarithm::Spec::from_json_str(spec.to_string()).unwrap(),
                &sonarithm::Datasets::new(),
            )
            .unwrap();
        let (wav, _) = snr
            .render_wav(&compiled, &sonarithm::RenderOptions::default())
            .unwrap();
        // 24-bit samples; the header has none as large as these.
        wav[100..]
            .as_chunks::<3>()
            .0
            .iter()
            .map(|b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8).abs())
            .max()
            .unwrap()
    };
    let one = peak(json!([{ "t": 0, "temp": 3 }]));
    let two = peak(json!([{ "t": 0, "temp": 3 }, { "t": 1, "temp": 3 }]));
    assert!(
        one > two / 2 && one > 100_000,
        "one point {one}, two points {two}"
    );
}

/// F-269: a stream that stops for a while, as when a network drops out, is heard again when
/// it goes on. The sound had run dry, and nobody has to press Play.
#[test]
fn listen_live_is_heard_again_after_a_gap() {
    let mut live = Live::new("live-gap");
    live.stream_spec();
    live.start(true);
    live.rows(0, 60, f64::from);
    let moving = |live: &mut Live| {
        let before = live.state()["positionS"].as_f64().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let state = live.state();
        (state["positionS"].as_f64().unwrap() > before + 0.1).then_some(())
    };
    live.wait("the first rows are not heard", moving);
    live.wait("it does not run dry", |live| {
        let state = live.state();
        (state["positionS"].as_f64() >= state["durationS"].as_f64()).then_some(())
    });
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(live.state()["status"], "playing");
    // First a little, then one row, then much. Each row is played, and once.
    for (from, to) in [(60, 80), (80, 81), (81, 400)] {
        live.rows(from, to, f64::from);
        let last = f64::from(to - 1) / 20.0;
        let heard = live.wait_heard(|heard| heard.iter().any(|h| h.at > last - 0.01));
        assert_every_row(&heard, 20.0, to);
    }
}

/// The owner's sensor of 2026-12-26 for `seconds`: 5 rows a second of a slow rise and fall
/// from about 29 to 71, and once in a while 400.
fn owners_sensor(file: PathBuf, seconds: u32) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut out = std::fs::OpenOptions::new().append(true).open(file).unwrap();
        let begin = Instant::now();
        for row in 1..=seconds * 5 {
            let due = begin + Duration::from_millis(200) * row;
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
            let t = f64::from(row) / 5.0;
            let load = if row % 60 == 0 {
                400.0
            } else {
                50.0 + 21.0 * (t * std::f64::consts::TAU / 10.0).sin()
            };
            writeln!(out, "{}", json!({ "t": t, "load": load })).unwrap();
        }
    })
}

/// F-311 and F-312 from start to end: a listening that starts after two seconds has too small
/// a range, which is said once, while the sound plays; a new setup takes the range of what
/// came, without the 400, and nothing more is said.
#[test]
fn listen_live_a_range_that_is_too_small_is_said_once_and_a_new_setup_mends_it() {
    let mut live = Live::new("live-range");
    let feed = owners_sensor(live.file.clone(), 50);
    let set_up = |live: &mut Live| -> Value {
        let sound = live.wait("no sound is suggested", |live| {
            let info = live.ok(&json!({ "command": "stream_fields", "args": { "id": "s1" } }));
            (!info["suggested"].is_null()).then(|| info["suggested"].clone())
        });
        live.ok(&json!({ "command": "spec_live", "args": { "stream": "s1", "sound": sound } }));
        live.start(true);
        sound["domain"].clone()
    };
    let about = |live: &Live| -> Vec<(String, bool)> {
        live.said()
            .into_iter()
            .filter(|(text, _)| text.starts_with("Many values"))
            .collect()
    };
    let first = set_up(&mut live);
    assert!(first[0].as_f64().unwrap() > 32.0, "{first}");

    let start = Instant::now();
    while about(&live).is_empty() {
        assert!(
            start.elapsed() < Duration::from_secs(25),
            "{:?}",
            live.said()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let state = live.state();
    assert_eq!(state["status"], "playing", "said while it plays: {state}");
    let said = about(&live);
    let (text, spoken) = &said[0];
    assert!(*spoken);
    assert_eq!(
        *text,
        format!(
            "Many values of load are below the range you hear, {} to {}, and sound the same. To \
             change the range, use \"Set up live listening…\" in the command palette.",
            first[0], first[1]
        )
        .replace(".0", "")
    );
    // The same text for the stream's row, once.
    std::thread::sleep(Duration::from_secs(4));
    let shown: Vec<(String, String)> = notices(&live)
        .into_iter()
        .map(|error| (error.code, error.message))
        .collect();
    assert_eq!(shown, [("SNR-APP-103".to_owned(), text.clone())]);
    assert_eq!(about(&live).len(), 1);

    // The sound that is kept has the old range; a new setup has a better one.
    live.ok(&json!({ "command": "spec_live", "args": { "stream": "s1", "sound": null } }));
    let kept: Value =
        serde_json::from_str(live.command("spec_get")["text"].as_str().unwrap()).unwrap();
    assert_eq!(
        kept["tracks"][0]["channels"]["pitch"]["scale"]["domain"],
        first
    );
    assert_eq!(set_up(&mut live), json!([20.0, 80.0]));
    std::thread::sleep(Duration::from_secs(24));
    assert_eq!(about(&live).len(), 1, "{:?}", live.said());
    assert_eq!(live.state()["status"], "playing");
    feed.join().unwrap();
}

/// F-313: rows that no window can hold any more when their turn comes are lost, and that is
/// said once, while the sound plays.
#[test]
fn listen_live_rows_that_were_not_played_are_reported_once() {
    let mut live = Live::new("live-not-played");
    let source = json!({ "kind": "stream", "transport": "tail", "path": "live.ndjson",
        "window": { "s": 3 } });
    let time = json!({ "field": "t", "pace": { "secondsPerUnit": 1 } });
    live.spec(&source, &time, "temp");
    live.start(true);
    let rows = |live: &Live, from: u32, to: u32| {
        timed(
            live,
            (from..to).map(|row| (f64::from(row) / 5.0, f64::from(row % 7))),
        );
    };
    rows(&live, 0, 15);
    live.wait_heard(|heard| heard.iter().any(|h| h.at > 2.7));
    // Twice 8 seconds of rows at once, of which a window holds 3.
    for from in [15, 55] {
        rows(&live, from, from + 40);
        live.wait_heard(|heard| {
            heard
                .iter()
                .any(|h| h.at > f64::from(from + 39) / 5.0 - 0.1)
        });
    }
    let lost =
        "Some values from live.ndjson were not played, because the sound was too far behind.";
    live.wait("the loss is not said", |live| {
        live.said().contains(&(lost.to_owned(), true)).then_some(())
    });
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(
        live.said().iter().filter(|(text, _)| text == lost).count(),
        1
    );
    let codes: Vec<String> = notices(&live).into_iter().map(|error| error.code).collect();
    assert_eq!(codes, ["SNR-APP-104"]);
}
