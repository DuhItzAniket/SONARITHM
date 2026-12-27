// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Setting up listening to a live stream through the app core ("Listen live"; ADR-0017):
//! `stream_fields` reads what a stream holds and suggests a first sound, `spec_live` writes
//! it, and `stream_list` says which streams the session's spec plays. The numbers in the
//! names are the findings of the design's §3. The stream follows a local file written by a
//! synthetic feed, so nothing touches the network, and the output is the silent device.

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
use sonarithm_app::testing::{FileFeed, TempDir};
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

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

    /// Follows `name` in the test's folder, an empty file, as the user would after the
    /// consent prompt; the file's path.
    fn follow(&mut self, name: &str) -> std::path::PathBuf {
        let file = self.dir.path().join(name);
        std::fs::write(&file, "").unwrap();
        self.connect(&file);
        file
    }

    fn connect(&mut self, file: &Path) {
        let offer = self.ok(&json!({ "command": "stream_offer",
            "args": { "transport": "tail", "path": file } }));
        self.ok(&json!({ "command": "stream_connect", "args": { "token": offer["token"] } }));
    }

    fn fields(&mut self, id: &str) -> Value {
        self.ok(&json!({ "command": "stream_fields", "args": { "id": id } }))
    }

    /// Asks for the fields until a sound is suggested, as the setup dialog does.
    fn suggestion(&mut self, id: &str) -> Value {
        let start = Instant::now();
        loop {
            let info = self.fields(id);
            if !info["suggested"].is_null() || start.elapsed() > Duration::from_secs(15) {
                return info;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn spec_live(&mut self, id: &str, sound: &Value) -> Result<Value, IpcError> {
        self.send(&json!({ "command": "spec_live", "args": { "stream": id, "sound": sound } }))
    }

    fn spec(&mut self) -> Value {
        let reply = self.ok(&json!({ "command": "spec_get" }));
        serde_json::from_str(reply["text"].as_str().unwrap_or("null")).unwrap()
    }

    /// The `playable` of each open stream, in order.
    fn playable(&mut self) -> Vec<bool> {
        let list = self.ok(&json!({ "command": "stream_list" }));
        list["streams"]
            .as_array()
            .unwrap()
            .iter()
            .map(|stream| stream["playable"].as_bool().unwrap())
            .collect()
    }

    /// Everything the app core has announced so far.
    fn said(&self) -> Vec<String> {
        self.sink
            .events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Announcement(info) => Some(info.speech),
                _ => None,
            })
            .collect()
    }
}

/// T-14, the app core's side of its new middle: connect, set up with what is suggested,
/// listen. The keyboard side is the UI's (`streams.spec.ts`, with the control).
#[test]
fn t_14_a_stream_is_set_up_with_the_suggested_sound_and_plays() {
    let mut h = Harness::new("listen-live-setup");
    let file = h.follow("sensor.ndjson");
    let before = h.fields("s1");
    assert_eq!(
        (before["rows"].clone(), before["suggested"].clone()),
        (json!(0), Value::Null)
    );
    assert_eq!(h.playable(), [false]);

    let _feed = FileFeed::start(&file, 50.0);
    let info = h.suggestion("s1");
    let sound = info["suggested"].clone();
    // The feed writes `t`, in seconds, and `v`, a slow sine.
    assert_eq!(
        (sound["y"].clone(), sound["time"].clone()),
        (json!("v"), json!("t")),
        "{info}"
    );
    let rate = info["rowsPerS"].as_f64().unwrap();
    assert!((35.0..65.0).contains(&rate), "{info}");

    let reply = h.spec_live("s1", &sound).unwrap();
    assert_eq!(reply["reply"], "spec");
    assert!(reply["undoToken"].is_u64(), "one undoable edit: {reply}");
    assert_eq!(h.playable(), [true]);
    let started = h.ok(&json!({ "command": "live_start", "args": { "stream": "s1" } }));
    assert_eq!(started["live"], true);
    let start = Instant::now();
    loop {
        let state = h.ok(&json!({ "command": "transport_state" }));
        if state["loaded"] == true && state["durationS"].as_f64().unwrap() > 0.5 {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(8), "{state}");
        std::thread::sleep(Duration::from_millis(50));
    }
    let failed = h
        .sink
        .events()
        .into_iter()
        .any(|event| matches!(event, Event::LiveNotice { .. }));
    assert!(!failed, "every window compiled");
}

/// SDR-38: a choice of single notes or a continuous sound reaches the spec; a request without
/// one is still taken; and "keep this project's sound" keeps the mark the spec has.
#[test]
fn sdr_38_a_live_sound_is_single_notes_or_continuous() {
    let mut h = Harness::new("listen-live-mark");
    h.follow("sensor.ndjson");
    let mark = |h: &mut Harness| h.spec()["tracks"][0]["mark"].clone();
    let mut sound = json!({ "y": "v", "time": null, "domain": [0, 40], "events": false });
    h.spec_live("s1", &sound).unwrap();
    assert_eq!(mark(&mut h), "tone", "without a choice, as before");
    for chosen in ["glide", "tone", "glide"] {
        sound["mark"] = json!(chosen);
        h.spec_live("s1", &sound).unwrap();
        assert_eq!(mark(&mut h), chosen);
    }
    h.spec_live("s1", &Value::Null).unwrap();
    assert_eq!(mark(&mut h), "glide", "the kept sound");
    sound["mark"] = json!("grain");
    assert!(h.spec_live("s1", &sound).is_err());
    assert_eq!(mark(&mut h), "glide");
}

/// B05's real-app run: someone who opens the setup again, as the notice about the range says,
/// finds what they chose, and the range of the data. Another stream starts afresh.
#[test]
fn sdr_38_the_setup_of_a_played_stream_starts_with_its_sound() {
    let mut h = Harness::new("listen-live-again");
    let file = h.follow("sensor.ndjson");
    let _feed = FileFeed::start(&file, 50.0);
    let first = h.suggestion("s1")["suggested"].clone();
    // Fifty rows a second are heard as one continuous sound, along the time.
    assert_eq!(
        (&first["mark"], &first["time"], &first["events"]),
        (&json!("glide"), &json!("t"), &json!(false))
    );
    let chosen = json!({
        "y": "v", "time": null, "domain": [-50, 50], "events": true, "mark": "tone"
    });
    h.spec_live("s1", &chosen).unwrap();
    let again = h.suggestion("s1")["suggested"].clone();
    for key in ["y", "time", "events", "mark"] {
        assert_eq!(again[key], chosen[key], "{key}: {again}");
    }
    assert!(again["domain"][1].as_f64().unwrap() < 5.0, "{again}");
    // Undone, the choice is gone with the spec.
    h.ok(&json!({ "command": "history_undo" }));
    assert_eq!(h.suggestion("s1")["suggested"]["mark"], "glide");
}

/// Finding 2: the setup's domain is in the spec, whatever the caller leaves out.
#[test]
fn listen_live_2_a_live_spec_has_a_fixed_domain() {
    let mut h = Harness::new("listen-live-domain");
    h.follow("sensor.ndjson");
    let sound = json!({ "y": "v", "time": null, "domain": [0, 40], "events": false });
    h.spec_live("s1", &sound).unwrap();
    let spec = h.spec();
    assert_eq!(
        spec["tracks"][0]["channels"]["pitch"]["scale"]["domain"],
        json!([0.0, 40.0])
    );
    let missing = json!({ "y": "v", "time": null, "events": false });
    assert!(h.spec_live("s1", &missing).is_err(), "a domain is required");
}

/// AGENTS rule 9: neither the spec nor the stream list names the folder.
#[test]
fn listen_live_the_spec_and_the_list_hold_no_folder() {
    let mut h = Harness::new("listen-live-private");
    let file = h.follow("sensor.ndjson");
    let sound = json!({ "y": "v", "time": null, "domain": [0, 1], "events": false });
    h.spec_live("s1", &sound).unwrap();
    assert_eq!(h.spec()["data"]["source"]["path"], "sensor.ndjson");
    let folder = file
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy();
    let list = h.ok(&json!({ "command": "stream_list" })).to_string();
    let text = h.ok(&json!({ "command": "spec_get" })).to_string();
    for place in [&list, &text] {
        assert!(!place.contains(&*folder), "{place}");
    }
    // The name alone is enough to find the stream again.
    assert_eq!(h.playable(), [true]);
}

/// `spec_live` replaces the spec as one edit, and does not say the mode it changes: the
/// start of listening is what is said (B05's review).
#[test]
fn listen_live_7_the_setup_is_one_undo_and_says_no_mode() {
    let mut h = Harness::new("listen-live-undo");
    let mine = json!({
        "specVersion": "0.1",
        "mode": "presentation",
        "data": { "source": { "kind": "inline", "values": [{ "x": 1, "v": 2 }, { "x": 2, "v": 3 }] } },
        "tracks": [{ "id": "mine", "mark": "tone", "channels": { "pitch": { "field": "v" } } }]
    });
    h.ok(&json!({ "command": "spec_set", "args": { "text": mine.to_string() } }));
    h.follow("sensor.ndjson");
    let sound = json!({ "y": "v", "time": null, "domain": [0, 1], "events": true });
    h.spec_live("s1", &sound).unwrap();
    assert_eq!(h.spec()["mode"], "monitoring");
    std::thread::sleep(Duration::from_millis(300));
    let said = h.said();
    assert!(!said.iter().any(|text| text.contains("mode")), "{said:?}");
    h.ok(&json!({ "command": "history_undo" }));
    assert_eq!(h.spec(), mine);
    assert_eq!(h.playable(), [false]);
}

/// A reopened project whose stream has another address keeps its sound.
#[test]
fn listen_live_keeping_the_sound_changes_only_the_stream() {
    let mut h = Harness::new("listen-live-keep");
    // Nothing to keep yet, and then a spec that plays no stream.
    h.follow("first.ndjson");
    assert_eq!(
        h.spec_live("s1", &Value::Null).unwrap_err().code,
        "SNR-APP-003"
    );
    let sound = json!({ "y": "v", "time": null, "domain": [0, 1], "events": false });
    h.spec_live("s1", &sound).unwrap();
    h.ok(&json!({ "command": "spec_apply", "args": { "patch": [
        { "op": "add", "path": "/tracks/0/channels/pitch/range", "value": { "hz": [300, 900] } }
    ], "label": "Set range" } }));
    let before = h.spec();
    h.follow("second.ndjson");
    assert_eq!(h.playable(), [true, false]);
    h.spec_live("s2", &Value::Null).unwrap();
    assert_eq!(h.playable(), [false, true]);
    let mut after = h.spec();
    assert_eq!(after["data"]["source"]["path"], "second.ndjson");
    after["data"]["source"]["path"] = json!("first.ndjson");
    assert_eq!(after, before);
}

#[test]
fn listen_live_setup_of_an_unknown_stream_is_refused() {
    let mut h = Harness::new("listen-live-unknown");
    let fields = json!({ "command": "stream_fields", "args": { "id": "s9" } });
    assert_eq!(h.send(&fields).unwrap_err().code, "SNR-APP-070");
    let sound = json!({ "y": "v", "time": null, "domain": [0, 1], "events": false });
    assert_eq!(h.spec_live("s9", &sound).unwrap_err().code, "SNR-APP-070");
}

/// The stream list says how many rows of a followed CSV file were kept although they did not
/// fit its columns, and how many lines could not be read.
#[test]
fn listen_live_the_list_counts_the_rows_that_were_repaired() {
    let mut h = Harness::new("listen-live-repaired");
    let file = h.dir.path().join("sensor.csv");
    std::fs::write(&file, "t,v\n0,1.5\n1,2.5\n").unwrap();
    h.connect(&file);
    let start = Instant::now();
    let list = |h: &mut Harness| h.ok(&json!({ "command": "stream_list" }))["streams"][0].clone();
    while list(&mut h)["connection"] != "connected" {
        assert!(start.elapsed() < Duration::from_secs(20), "not connected");
        std::thread::sleep(Duration::from_millis(20));
    }
    // A whole row, a short one and one with a word for a number.
    let mut rows = std::fs::OpenOptions::new()
        .append(true)
        .open(&file)
        .unwrap();
    std::io::Write::write_all(&mut rows, b"2,3.5\n3\n4,abc\n").unwrap();
    let stream = loop {
        let stream = list(&mut h);
        if stream["received"] == 3 {
            break stream;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{stream}");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(
        (stream["repaired"].clone(), stream["invalid"].clone()),
        (json!(2), json!(0)),
        "{stream}"
    );
}
