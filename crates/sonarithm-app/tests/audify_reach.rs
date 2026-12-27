// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! From an opened file of ten years of hours to its audification (F-324), with the requests
//! that the page sends: `dataset_open`, `spec_quick` and `compile`, which refuses 8 hours of
//! notes, `audify_calculate`, and the spec that "Make an audification" writes.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::fmt::Write as _;
use std::sync::Arc;

use serde_json::{Value, json};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

/// Ten years of hours.
const HOURS: u32 = 87_672;

struct Harness {
    app: App,
    dir: TempDir,
}

impl Harness {
    fn new(name: &str) -> Self {
        let dir = TempDir::new(name);
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let app = App::new(config, Arc::new(CollectingSink::new())).unwrap();
        Self { app, dir }
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.app
            .dispatch_json(&request.to_string())
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    /// Opens `hours` hourly rows from 2015 on and returns the dataset's ID.
    fn open_hours(&mut self, hours: u32) -> Value {
        let mut csv = String::from("when,level\n");
        for hour in 0..hours {
            let (year, month, day) = date(hour / 24);
            let level = 10 + (hour % 24).min(24 - hour % 24);
            writeln!(
                csv,
                "{year}-{month:02}-{day:02}T{:02}:00:00Z,{level}",
                hour % 24
            )
            .unwrap();
        }
        let path = self.dir.path().join("hours.csv");
        std::fs::write(&path, csv).unwrap();
        self.ok(&json!({ "command": "dataset_open", "args": { "path": path } }))["id"].clone()
    }

    fn set_and_compile(&mut self, spec: &Value) -> Value {
        self.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
        self.ok(&json!({ "command": "compile" }))
    }
}

/// The date `days` after 1 January 2015, for the years to 2099.
fn date(mut days: u32) -> (u32, usize, u32) {
    let mut year = 2015;
    let leap = |year: u32| year.is_multiple_of(4);
    while days >= 365 + u32::from(leap(year)) {
        days -= 365 + u32::from(leap(year));
        year += 1;
    }
    let mut months = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    months[1] += u32::from(leap(year));
    let mut month = 0;
    while days >= months[month] {
        days -= months[month];
        month += 1;
    }
    (year, month + 1, days + 1)
}

/// The diagnostics of `report` with this code.
fn messages(report: &Value, code: &str) -> Vec<String> {
    let all = report["diagnostics"].as_array().unwrap();
    all.iter()
        .filter(|d| d["code"] == code)
        .map(|d| d["message"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn f_324_ten_years_of_hours_are_too_long_for_notes_and_play_as_an_audification() {
    let mut h = Harness::new("audify-reach");
    let id = h.open_hours(HOURS);

    // "Make the sound": one note an hour lasts too long, and the reason is in words.
    h.ok(&json!({ "command": "spec_quick",
        "args": { "dataset": id, "x": "when", "y": "level" } }));
    let refused = h.ok(&json!({ "command": "compile" }));
    assert_eq!(refused["ok"], false);
    assert_eq!(
        messages(&refused, "SNR-COMP-021"),
        ["The sound would last 8.1 hours; the longest is 6 hours."]
    );
    // It points at the pace, where the editor's F8 goes.
    let error = refused["diagnostics"].as_array().unwrap();
    let error = error.iter().find(|d| d["severity"] == "error").unwrap();
    assert_eq!(error["pointer"], "/substrate/time");

    // The spec that the calculator's button writes, with the k that it shows.
    let readout = h.ok(&json!({ "command": "audify_calculate",
        "args": { "dataset": id, "time": null, "k": null, "topHz": null } }));
    let made = h.set_and_compile(&json!({
        "specVersion": "0.4",
        "name": "hours.csv",
        "data": { "source": { "kind": "dataset", "id": id } },
        "tracks": [{ "id": "audification", "mark": "audify", "audify": { "k": readout["k"] } }]
    }));
    assert_eq!(made["ok"], true, "{made}");
    let length = made["score"]["durationS"].as_f64().unwrap();
    assert!((length - readout["durationS"].as_f64().unwrap()).abs() < 1e-9);
    assert!((length - 10.959).abs() < 1e-9, "{length}");
    // Nothing false is said of it: no missing ticks, no reference tone.
    assert_eq!(messages(&made, "SNR-ENG-105"), Vec::<String>::new());
    assert_eq!(messages(&made, "SNR-ENG-106"), Vec::<String>::new());
    assert_eq!(
        messages(&made, "SNR-ENG-107"),
        ["Ticks are off, because an audification plays no single notes."]
    );
    let playing = h.ok(&json!({ "command": "transport_play" }));
    assert_eq!(playing["status"], "playing");
}

/// What a spec asks for in words is still answered, and truly: before, the reference tone
/// was left out because the track had "fewer than two different values".
#[test]
fn f_324_context_cues_that_are_asked_for_beside_an_audification_get_the_true_reason() {
    let mut h = Harness::new("audify-asked");
    let id = h.open_hours(4_000);
    let made = h.set_and_compile(&json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "dataset", "id": id } },
        "tracks": [{ "id": "a", "mark": "audify" }],
        "context": {
            "ticks": { "enabled": true },
            "reference": { "kind": "static-value", "value": 12 }
        }
    }));
    assert_eq!(made["ok"], true, "{made}");
    assert_eq!(
        messages(&made, "SNR-ENG-106"),
        ["Ticks are left out: an audification plays no single notes."]
    );
    assert_eq!(
        messages(&made, "SNR-ENG-105"),
        [
            "The reference tone is left out: track `a` is an audification, which has no single notes to compare with."
        ]
    );
}

/// The Inspector removes every channel but loudness when "Audification" is chosen
/// (`AUDIFY_CHANNELS` in `apps/desktop/src/inspector/model.ts`): the validator refuses just
/// those, so the page's list cannot drift from it unseen.
#[test]
fn f_324_an_audification_takes_no_channel_but_loudness() {
    let mut h = Harness::new("audify-channels");
    let effective = h.ok(&json!({ "command": "spec_effective" }));
    let channels: Vec<String> = effective["channels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|channel| channel["channel"].as_str().unwrap().to_owned())
        .collect();
    let taken: Vec<&str> = channels
        .iter()
        .map(String::as_str)
        .filter(|channel| {
            let spec = json!({
                "specVersion": "0.4",
                "data": { "source": { "kind": "dataset", "id": "d1" } },
                "tracks": [{ "id": "a", "mark": "audify",
                    "channels": { *channel: { "field": "level" } } }]
            });
            let checked = h.ok(&json!({ "command": "spec_validate",
                "args": { "text": spec.to_string() } }));
            messages(&checked, "SNR-SPEC-022").is_empty()
        })
        .collect();
    assert_eq!(taken, ["loudness"], "of {channels:?}");
}
