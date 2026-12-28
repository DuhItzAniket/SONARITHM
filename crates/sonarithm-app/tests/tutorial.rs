// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The tutorial's project is not the person's work (B07-T01; ADR-0017 "The tutorial").

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use sonarithm_app::ipc::binary::View;
use sonarithm_app::ipc::{Event, IpcError, Request};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

struct Running {
    app: App,
    sink: CollectingSink,
}

impl Running {
    /// A running copy of the app that autosaves every change at once.
    fn start(dir: &Path) -> Self {
        let sink = CollectingSink::new();
        let config = AppConfig::new(dir.join("config"))
            .with_audio(AudioOutput::null())
            .with_data_dir(dir.join("data"))
            .with_autosave_gap(Duration::ZERO);
        let app = App::new(config, Arc::new(sink.clone())).unwrap();
        Self { app, sink }
    }

    fn send(&mut self, command: &str, args: Value) -> Result<Value, IpcError> {
        let mut request = json!({ "command": command });
        if !args.is_null() {
            request["args"] = args;
        }
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, command: &str, args: Value) -> Value {
        self.send(command, args)
            .unwrap_or_else(|err| panic!("{command}: {err}"))
    }

    fn project(&mut self) -> Value {
        self.ok("project_get", Value::Null)
    }

    fn tutorial(&mut self) -> Value {
        self.ok("tutorial_open", json!({ "data": "year" }))
    }

    fn offered(&mut self) -> usize {
        self.ok("project_recovery", Value::Null)["autosaves"]
            .as_array()
            .unwrap()
            .len()
    }

    /// The texts said so far that name the tutorial's data as the person's own.
    fn said_own(&self) -> usize {
        self.sink
            .events()
            .iter()
            .filter(|event| {
                matches!(event, Event::Announcement(info) if info.speech.contains("a project of your own"))
            })
            .count()
    }
}

fn csv(dir: &Path) -> PathBuf {
    let path = dir.join("own.csv");
    std::fs::write(&path, "t,v\n1,2\n2,3\n3,5\n").unwrap();
    path
}

fn spec(name: &str) -> String {
    json!({
        "specVersion": "0.1",
        "name": name,
        "data": { "source": { "kind": "inline", "values": [{ "v": 1 }, { "v": 2 }] } },
        "tracks": [{ "id": "v", "mark": "tone", "channels": { "pitch": { "field": "v" } } }]
    })
    .to_string()
}

/// Every file below the autosave folder but the lock.
fn autosaves(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut open = vec![dir.join("data").join("autosave")];
    while let Some(folder) = open.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                open.push(path);
            } else if path.extension().is_some_and(|e| e == "sonarithm") {
                found.push(path);
            }
        }
    }
    found
}

fn is_tutorial(project: &Value) -> bool {
    project["tutorial"] == json!(true)
}

#[test]
fn b07_t01_the_tutorial_opens_a_sound_and_is_nobodys_work() {
    let dir = TempDir::new("tutorial-open");
    let mut app = Running::start(dir.path());
    assert!(!is_tutorial(&app.project()));
    let project = app.tutorial();
    assert!(is_tutorial(&project));
    assert_eq!(project["unsaved"], false);
    assert_eq!(project["unsavedWork"], false);
    assert_eq!(project["fileName"], Value::Null);
    let datasets = app.ok("dataset_list", Value::Null)["datasets"].clone();
    assert_eq!(datasets.as_array().unwrap().len(), 1);
    assert_eq!(datasets[0]["rows"], 12);
    assert_eq!(datasets[0]["name"], "Made-up temperatures");
    // It neither compiles nor plays by itself (HS-04).
    let state = app.ok("transport_state", Value::Null);
    assert_eq!(state["loaded"], false);
    let report = app.ok("compile", Value::Null);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["counts"]["errors"], 0, "{report}");
    assert_eq!(report["counts"]["warnings"], 0, "{report}");
    // Playing, moving and the volume change nothing about it.
    app.ok("transport_play", Value::Null);
    app.ok("transport_stop", Value::Null);
    app.ok("nav_move", json!({ "verb": { "verb": "maximum" } }));
    let mut settings = app.ok("settings_get", Value::Null);
    settings.as_object_mut().unwrap().remove("reply");
    settings["audio"]["volumeDb"] = json!(-18.0);
    app.ok("settings_set", json!({ "settings": settings }));
    assert!(is_tutorial(&app.project()));
    assert_eq!(app.said_own(), 0);
    assert_eq!(autosaves(dir.path()), Vec::<PathBuf>::new());
    let recent = app.ok("project_recent", Value::Null);
    assert_eq!(recent["projects"], json!([]));
}

#[test]
fn b07_t01_nothing_of_the_tutorial_is_offered_after_it_ends_in_any_way() {
    for way in ["crash", "leave", "shutdown"] {
        let dir = TempDir::new(&format!("tutorial-{way}"));
        let mut app = Running::start(dir.path());
        app.tutorial();
        app.ok("compile", Value::Null);
        match way {
            "crash" => drop(app.app),
            "leave" => app.app.leave(),
            _ => app.app.shutdown(),
        }
        assert_eq!(autosaves(dir.path()), Vec::<PathBuf>::new(), "{way}");
        assert_eq!(Running::start(dir.path()).offered(), 0, "{way}");
    }
}

#[test]
fn b07_t01_earlier_work_survives_the_tutorial() {
    let dir = TempDir::new("tutorial-earlier");
    let mut crashed = Running::start(dir.path());
    crashed.ok("spec_set", json!({ "text": spec("mine") }));
    assert!(crashed.app.autosave_now());
    drop(crashed.app);
    let mut app = Running::start(dir.path());
    assert_eq!(app.offered(), 1);
    app.tutorial();
    assert_eq!(app.offered(), 1);
    app.app.shutdown();
    let mut next = Running::start(dir.path());
    assert_eq!(next.offered(), 1);
    let id = next.ok("project_recovery", Value::Null)["autosaves"][0]["id"].clone();
    next.tutorial();
    let recovered = next.ok("project_recover", json!({ "id": id }));
    assert!(!is_tutorial(&recovered));
    assert_eq!(recovered["unsavedWork"], true);
}

#[test]
fn b07_t01_own_data_starts_without_the_tutorials() {
    let dir = TempDir::new("tutorial-own-data");
    let file = csv(dir.path());
    let mut app = Running::start(dir.path());
    app.tutorial();
    // A file that cannot be read leaves the tutorial as it was.
    app.send(
        "dataset_open",
        json!({ "path": dir.path().join("none.csv") }),
    )
    .unwrap_err();
    assert!(is_tutorial(&app.project()));
    let opened = app.ok("dataset_open", json!({ "path": file }));
    let project = app.project();
    assert!(!is_tutorial(&project));
    assert_eq!(project["activeSpec"], Value::Null);
    let datasets = project["datasets"].as_array().unwrap();
    assert_eq!(datasets.len(), 1);
    assert_eq!(datasets[0]["name"], "own.csv");
    // The next one has an ID of its own.
    let second = app.ok("dataset_open", json!({ "path": file }));
    assert_ne!(second["id"], opened["id"]);
    assert_eq!(app.project()["datasets"].as_array().unwrap().len(), 2);
    assert_eq!(app.said_own(), 0);

    app.tutorial();
    app.ok(
        "function_open",
        json!({ "expr": "x^2", "domain": [0.0, 1.0] }),
    );
    let project = app.project();
    assert!(!is_tutorial(&project));
    assert_eq!(project["datasets"].as_array().unwrap().len(), 1);
}

#[test]
fn b07_t01_closing_its_data_leaves_an_empty_project() {
    let dir = TempDir::new("tutorial-close");
    let mut app = Running::start(dir.path());
    app.tutorial();
    app.send("dataset_close", json!({ "id": "none" }))
        .unwrap_err();
    assert!(is_tutorial(&app.project()));
    let id = app.project()["datasets"][0]["id"].clone();
    let left = app.ok("dataset_close", json!({ "id": id }));
    assert_eq!(left["datasets"], json!([]));
    let project = app.project();
    assert!(!is_tutorial(&project));
    assert_eq!(project["activeSpec"], Value::Null);
    assert_eq!(project["unsavedWork"], false);
}

#[test]
fn b07_t01_an_edited_tutorial_is_the_persons_work_and_that_is_said_once() {
    let dir = TempDir::new("tutorial-edit");
    let mut app = Running::start(dir.path());
    app.tutorial();
    let text = app.ok("spec_get", Value::Null)["text"].clone();
    // The same text is no edit.
    app.ok("spec_set", json!({ "text": text }));
    assert!(is_tutorial(&app.project()));
    let edited = text.as_str().unwrap().replace("[0, 30]", "[0, 40]");
    app.ok("spec_set", json!({ "text": edited }));
    let project = app.project();
    assert!(!is_tutorial(&project));
    assert_eq!(project["unsavedWork"], true);
    assert_eq!(project["datasets"].as_array().unwrap().len(), 1);
    app.ok("history_undo", Value::Null);
    assert!(!is_tutorial(&app.project()));
    // The announcement comes from the control thread.
    let start = std::time::Instant::now();
    while app.said_own() == 0 && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(app.said_own(), 1);
    // Now it is autosaved, as any work is.
    assert!(app.app.autosave_now());
    drop(app.app);
    assert_eq!(Running::start(dir.path()).offered(), 1);
}

#[test]
fn b07_t01_a_saved_tutorial_is_a_project_like_any_other() {
    let dir = TempDir::new("tutorial-save");
    let path = dir.path().join("mine.sonarithm");
    let mut app = Running::start(dir.path());
    app.tutorial();
    let saved = app.ok(
        "project_save_as",
        json!({ "path": path, "embedData": true, "overwrite": false }),
    );
    assert!(!is_tutorial(&saved));
    assert_eq!(saved["fileName"], "mine.sonarithm");
    assert_eq!(saved["name"], "mine");
    app.tutorial();
    let opened = app.ok("project_open", json!({ "path": path }));
    assert!(!is_tutorial(&opened));
    assert_eq!(opened["datasets"].as_array().unwrap().len(), 1);
}

/// The data of a round of practice (B07-T01 part 4): made from its seed, which is in the spec.
#[test]
fn b07_t01_a_round_of_practice_can_be_replayed_and_is_nobodys_work() {
    let dir = TempDir::new("tutorial-practice");
    let mut app = Running::start(dir.path());
    let practice = |seed: Value| json!({ "data": { "practice": { "seed": seed } } });
    let mut rounds = Vec::new();
    for seed in [7_u32, 8, 7, u32::MAX] {
        let project = app.ok("tutorial_open", practice(json!(seed)));
        assert!(is_tutorial(&project));
        assert_eq!(project["unsavedWork"], false);
        assert_eq!(project["datasets"][0]["name"], "Made-up temperatures");
        let text = app.ok("spec_get", Value::Null)["text"].clone();
        let spec: Value = serde_json::from_str(text.as_str().unwrap()).unwrap();
        assert_eq!(spec["seed"], json!(seed));
        let scale = &spec["tracks"][0]["channels"]["pitch"]["scale"];
        assert_eq!(scale["domain"], json!([0, 30]));
        let report = app.ok("compile", Value::Null);
        assert_eq!(report["ok"], true, "{report}");
        assert_eq!(report["counts"]["warnings"], 0, "{report}");
        let page: Request = serde_json::from_value(json!({
            "command": "table_page",
            "args": {
                "dataset": project["datasets"][0]["id"], "offset": 0, "limit": 100, "sort": null,
            },
        }))
        .unwrap();
        let view = View::decode(&app.app.dispatch_binary(page).unwrap()).unwrap();
        assert_eq!(view.rows, 12);
        let temperatures = view.columns.into_iter().find(|c| c.name == "temperature");
        rounds.push(temperatures.unwrap().values);
        // It does not play by itself (HS-04).
        assert_eq!(app.ok("transport_state", Value::Null)["status"], "stopped");
    }
    assert_eq!(rounds[0], rounds[2]);
    assert_ne!(rounds[0], rounds[1]);
    assert_ne!(rounds[0], rounds[3]);
    assert_eq!(autosaves(dir.path()), Vec::<PathBuf>::new());
    // Nothing but a whole number of 32 bits is a seed, and a refusal changes nothing.
    for seed in [json!(-1), json!(4_294_967_296_u64), json!(1.5), Value::Null] {
        app.send("tutorial_open", practice(seed)).unwrap_err();
    }
    assert!(is_tutorial(&app.project()));
}

/// The steps in the chart explorer (B07-T01 part 3) are done by these replies: the level and
/// the row of the cursor, and the ends of the months.
#[test]
fn b07_t01_the_explorer_answers_what_the_steps_wait_for() {
    let dir = TempDir::new("tutorial-explorer");
    let mut app = Running::start(dir.path());
    app.tutorial();
    assert_eq!(app.ok("compile", Value::Null)["ok"], true);
    let level = |reply: &Value| {
        let path = reply["cursor"]["path"].as_array().unwrap();
        path.last().unwrap()["level"].clone()
    };
    // Down goes from the dataset to a series, a segment and one month.
    for reached in ["series", "segment", "point"] {
        let reply = app.ok("nav_move", json!({ "verb": { "verb": "into" } }));
        assert_eq!(reply["outcome"], "moved", "{reply}");
        assert_eq!(level(&reply), reached, "{reply}");
    }
    app.ok("nav_move", json!({ "verb": { "verb": "last" } }));
    let end = app.ok("nav_move", json!({ "verb": { "verb": "next" } }));
    assert_eq!(end["outcome"], "boundary", "{end}");
    assert_eq!(end["edge"], "last");
    assert_eq!(end["cursor"]["row"], 11);
    assert_eq!(level(&end), "point");
    // The warmest month is month 7, and "Go to an x value" finds month 3.
    for (verb, row) in [
        (json!({ "verb": "maximum" }), 6),
        (json!({ "verb": "goTo", "x": { "number": 3.0 } }), 2),
    ] {
        let reply = app.ok("nav_move", json!({ "verb": verb }));
        assert_eq!(reply["outcome"], "moved", "{reply}");
        assert_eq!(reply["cursor"]["row"], row, "{reply}");
        assert_eq!(level(&reply), "point");
    }
}

/// HS-03: whoever sets the volume knows that it can be set.
#[test]
fn hs_03_a_change_of_the_volume_ends_the_first_level() {
    let dir = TempDir::new("tutorial-first-level");
    let mut app = Running::start(dir.path());
    let mut settings = app.ok("settings_get", Value::Null);
    settings.as_object_mut().unwrap().remove("reply");
    assert_eq!(settings["audio"]["volumeDb"], json!(-20.0));
    assert_eq!(settings["audio"]["firstLevel"], true);
    settings["theme"] = json!("dark");
    let same = app.ok("settings_set", json!({ "settings": settings }));
    assert_eq!(same["audio"]["firstLevel"], true);
    settings["audio"]["volumeDb"] = json!(-18.0);
    let set = app.ok("settings_set", json!({ "settings": settings }));
    assert_eq!(set["audio"]["firstLevel"], false);
}
