// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Profiles through the app core (ADR-0020; B03-T08): presets, import and export, the
//! layers of 12 §3, the one-key flip (SDR-15), every personalization field (SDR-38), the
//! project profile, and a Score that re-renders from its manifest without the profile.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use sonarithm::{Datasets, Sonarithm, Spec};
use sonarithm_app::ipc::IpcError;
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, NullSink};
use sonarithm_core::TableId;
use sonarithm_data::{BundleId, ReadOptions, read_file};

const CSV: &str = "day,temp\n1,8.5\n2,9.25\n3,7.0\n4,10.5\n5,11.0\n6,9.0\n7,8.0\n8,12.5\n";

fn spec(extra_data: &Value) -> String {
    let mut data = json!({ "source": { "kind": "dataset", "id": "d1" } });
    if let (Some(data), Some(extra)) = (data.as_object_mut(), extra_data.as_object()) {
        for (k, v) in extra {
            data.insert(k.clone(), v.clone());
        }
    }
    json!({
        "specVersion": "0.1",
        "data": data,
        "substrate": { "time": { "field": "day" } },
        "tracks": [{ "id": "temp", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }]
    })
    .to_string()
}

fn profile(sound: &Value, interaction: &Value) -> Value {
    json!({
        "format": "sonarithm-profile", "formatVersion": "1.0", "name": "Test listener",
        "sound": sound, "interaction": interaction
    })
}

struct Harness {
    app: App,
    dir: Arc<TempDir>,
}

impl Harness {
    fn new(label: &str) -> Self {
        Self::in_dir(Arc::new(TempDir::new(label)))
    }

    fn in_dir(dir: Arc<TempDir>) -> Self {
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let app = App::new(config, Arc::new(NullSink)).unwrap();
        Self { app, dir }
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    fn csv(&self) -> std::path::PathBuf {
        let csv = self.dir.path().join("temps.csv");
        std::fs::write(&csv, CSV).unwrap();
        csv
    }

    /// Opens the data, sets `text` as the spec and compiles.
    fn compile(&mut self, text: &str) -> Value {
        let csv = self.csv();
        if self.ok(&json!({ "command": "dataset_list" }))["datasets"]
            .as_array()
            .is_none_or(Vec::is_empty)
        {
            self.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
        }
        self.ok(&json!({ "command": "spec_set", "args": { "text": text } }));
        let report = self.ok(&json!({ "command": "compile" }));
        assert_eq!(report["ok"], true, "{report}");
        report
    }

    /// Saves `profile` as a new user profile and activates it; its ID.
    fn activate(&mut self, profile: &Value) -> String {
        let before: Vec<String> = ids(&self.ok(&json!({ "command": "profile_list" })));
        let after = self.ok(&json!({ "command": "profile_save", "args": { "profile": profile } }));
        let id = ids(&after)
            .into_iter()
            .find(|id| !before.contains(id))
            .unwrap();
        self.ok(&json!({ "command": "profile_activate", "args": { "id": id } }));
        id
    }

    fn effective(&mut self, key: &str) -> (Value, String) {
        let reply = self.ok(&json!({ "command": "settings_effective" }));
        reply["settings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["key"] == key)
            .map_or((Value::Null, "default".to_owned()), |s| {
                (s["value"].clone(), s["layer"].as_str().unwrap().to_owned())
            })
    }

    /// Exports the compiled Score; the render manifest.
    fn render(&mut self) -> Value {
        let wav = self.dir.path().join("render.wav");
        self.ok(&json!({ "command": "export_render", "args": { "options": { "path": wav } } }));
        assert!(self.app.wait_for_jobs(Duration::from_secs(60)));
        let manifest = std::fs::read(self.dir.path().join("render.render.json")).unwrap();
        serde_json::from_slice(&manifest).unwrap()
    }
}

fn ids(list: &Value) -> Vec<String> {
    list["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn presets_are_listed_read_only_and_proposals() {
    let mut h = Harness::new("presets");
    let list = h.ok(&json!({ "command": "profile_list" }));
    let presets: Vec<&Value> = list["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["preset"] == true)
        .collect();
    assert_eq!(presets.len(), 5);
    assert_eq!(presets[0]["name"], "BLV chart reading");
    let changed = h.send(&json!({ "command": "profile_save", "args": {
        "id": "preset:analyst", "profile": profile(&json!({}), &json!({})) } }));
    assert_eq!(changed.unwrap_err().code, "SNR-APP-083");
    let unknown = h.send(&json!({ "command": "profile_activate", "args": { "id": "nobody" } }));
    assert_eq!(unknown.unwrap_err().code, "SNR-APP-083");
}

#[test]
fn a_profile_imports_and_exports_byte_for_byte() {
    let mut h = Harness::new("import");
    let file = h.dir.path().join("mine.json");
    let mine = profile(
        &json!({ "timbre": "square" }),
        &json!({ "verbosity": "verbose" }),
    );
    std::fs::write(&file, serde_json::to_vec_pretty(&mine).unwrap()).unwrap();
    let imported = h.ok(&json!({ "command": "profile_import", "args": { "path": file } }));
    assert!(ids(&imported).contains(&"test-listener".to_owned()));
    let out = h.dir.path().join("out.json");
    h.ok(&json!({ "command": "profile_export",
        "args": { "id": "test-listener", "path": out } }));
    let exported = std::fs::read(&out).unwrap();
    // Importing the export and exporting again gives the same bytes (canonical form).
    h.ok(&json!({ "command": "profile_import", "args": { "path": out } }));
    let again = h.dir.path().join("again.json");
    h.ok(&json!({ "command": "profile_export",
        "args": { "id": "test-listener-2", "path": again } }));
    assert_eq!(std::fs::read(&again).unwrap(), exported);

    let bad = h.dir.path().join("bad.json");
    std::fs::write(&bad, br#"{"format":"sonarithm-profile","formatVersion":"1.0","name":"x","sound":{"timbre":"/etc"}}"#).unwrap();
    let refused = h.send(&json!({ "command": "profile_import", "args": { "path": bad } }));
    assert_eq!(refused.unwrap_err().code, "SNR-APP-080");
}

/// SDR-15: the one-key flip is saved in the active profile and survives a restart.
#[test]
fn sdr_15_the_polarity_flip_persists_across_a_restart() {
    let dir = Arc::new(TempDir::new("flip"));
    let mut h = Harness::in_dir(Arc::clone(&dir));
    h.compile(&spec(&json!({})));
    assert_eq!(h.effective("sound.polarity.temp").1, "default");
    let report = h.ok(&json!({ "command": "profile_flip_polarity", "args": { "field": "temp" } }));
    assert_eq!(report["reply"], "compile");
    assert_eq!(report["ok"], true);
    assert_eq!(
        h.effective("sound.polarity.temp"),
        (json!("negative"), "profile".to_owned())
    );
    drop(h);

    let mut restarted = Harness::in_dir(dir);
    restarted.compile(&spec(&json!({})));
    assert_eq!(
        restarted.effective("sound.polarity.temp"),
        (json!("negative"), "profile".to_owned()),
        "the flip survived the restart"
    );
    // Flipping again restores the spec's polarity.
    restarted.ok(&json!({ "command": "profile_flip_polarity", "args": { "field": "temp" } }));
    assert_eq!(restarted.effective("sound.polarity.temp").1, "default");
}

#[test]
fn sdr_38_the_pitch_range_comes_from_the_profile() {
    let mut h = Harness::new("range");
    h.activate(&profile(
        &json!({ "pitchRange": { "hz": [300, 1200] } }),
        &json!({}),
    ));
    h.compile(&spec(&json!({})));
    let (range, layer) = h.effective("sound.pitchRange.temp");
    assert_eq!(layer, "profile");
    let hz: Vec<f64> = range["hz"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    assert_eq!(hz, [300.0, 1200.0]);
    let manifest = h.render();
    assert_eq!(
        manifest["spec"]["embedded"]["tracks"][0]["channels"]["pitch"]["range"],
        json!({ "hz": [300, 1200] })
    );
}

#[test]
fn sdr_38_the_timbre_comes_from_the_profile() {
    let mut h = Harness::new("timbre");
    h.activate(&profile(&json!({ "timbre": "square" }), &json!({})));
    let report = h.compile(&spec(&json!({})));
    assert_eq!(report["score"]["tracks"][0]["instrument"], "square");
}

#[test]
fn sdr_38_the_rate_comes_from_the_profile() {
    let mut h = Harness::new("rate");
    let default = h.compile(&spec(&json!({})))["score"]["durationS"]
        .as_f64()
        .unwrap();
    h.activate(&profile(
        &json!({ "pace": { "pointsPerSecond": 1 } }),
        &json!({}),
    ));
    let slower = h.compile(&spec(&json!({})))["score"]["durationS"]
        .as_f64()
        .unwrap();
    assert!(slower > 2.0 * default, "{slower} s against {default} s");
}

/// The hashes of the spec and of the Score, each of the canonical bytes (ADR-0013).
fn hashes(report: &Value) -> [String; 2] {
    ["specHash", "scoreHash"].map(|key| report["score"][key].as_str().unwrap().to_owned())
}

/// Compiles the quick spec of `y` along `x` as it is and with the template's own rate, 3
/// points per second (SDR-19), written into it: the hashes of both.
fn open_and_stated(h: &mut Harness, dataset: &str, x: &str, y: &str) -> [[String; 2]; 2] {
    let quick = h.ok(&json!({ "command": "spec_quick",
        "args": { "dataset": dataset, "x": x, "y": y } }));
    let mut spec: Value = serde_json::from_str(quick["text"].as_str().unwrap()).unwrap();
    assert_eq!(spec["substrate"]["time"], json!({ "field": x }));
    let open = hashes(&h.ok(&json!({ "command": "compile" })));
    spec["substrate"]["time"]["pace"] = json!({ "pointsPerSecond": 3 });
    h.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
    [open, hashes(&h.ok(&json!({ "command": "compile" })))]
}

/// A quick spec leaves the rate open for the listener's own. Without a profile its whole Score
/// is byte for byte the one of the rate written out, for data and for a function's values.
#[test]
fn sdr_19_a_quick_spec_without_its_rate_has_the_same_score() {
    let mut h = Harness::new("quickrate");
    let csv = h.csv();
    h.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
    let [open, stated] = open_and_stated(&mut h, "d1", "day", "temp");
    assert_eq!(open, stated);
    let function = h.ok(&json!({ "command": "function_open",
        "args": { "expr": "x^3 - 3*x", "domain": [-3, 3] } }));
    let id = function["dataset"]["id"].as_str().unwrap().to_owned();
    // Along x a function has a pace of its own, for its length as a whole, which stays written
    // and which no rate of a profile changes.
    let along_x = json!({ "command": "spec_quick",
        "args": { "dataset": id, "x": "x", "y": "y" } });
    let quick = h.ok(&along_x);
    let spec: Value = serde_json::from_str(quick["text"].as_str().unwrap()).unwrap();
    let pace = spec["substrate"]["time"]["pace"].as_object().unwrap();
    assert!(!pace.contains_key("pointsPerSecond"), "{spec}");
    let glide = hashes(&h.ok(&json!({ "command": "compile" })));
    // Along another field it goes the way of data.
    let [open, stated] = open_and_stated(&mut h, &id, "y", "x");
    assert_eq!(open, stated);
    h.activate(&profile(
        &json!({ "pace": { "pointsPerSecond": 1 } }),
        &json!({}),
    ));
    h.ok(&along_x);
    assert_eq!(hashes(&h.ok(&json!({ "command": "compile" }))), glide);
}

/// The listener's own range, rate and instrument hold in a quick spec too, and not only in a
/// spec written by hand.
#[test]
fn sdr_38_range_rate_and_timbre_reach_a_quick_spec() {
    let mut h = Harness::new("quickprofile");
    let csv = h.csv();
    h.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
    h.activate(&profile(
        &json!({
            "pitchRange": { "hz": [300, 1200] },
            "timbre": "square",
            "pace": { "pointsPerSecond": 2 },
        }),
        &json!({}),
    ));
    h.ok(&json!({ "command": "spec_quick",
        "args": { "dataset": "d1", "x": "day", "y": "temp" } }));
    for key in ["sound.pitchRange.temp", "sound.timbre.temp", "sound.pace"] {
        assert_eq!(h.effective(key).1, "profile", "{key}");
    }
}

#[test]
fn sdr_38_marks_follow_the_profile_in_quick_specs() {
    let mut h = Harness::new("marks");
    let csv = h.csv();
    h.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
    for (marks, mark) in [("continuous", "glide"), ("discrete", "tone")] {
        h.activate(&profile(&json!({ "marks": marks }), &json!({})));
        let quick = h.ok(&json!({ "command": "spec_quick",
            "args": { "dataset": "d1", "x": "day", "y": "temp" } }));
        let text: Value = serde_json::from_str(quick["text"].as_str().unwrap()).unwrap();
        assert_eq!(text["tracks"][0]["mark"], mark, "{marks}");
        assert_eq!(
            text["data"]["source"],
            json!({ "kind": "dataset", "id": "d1" })
        );
    }
}

/// C03-T08c: Quick spec over data that is not a function is exactly what it was before
/// functions gained their critical-point analysis, so only function datasets changed. (Its
/// name is the dataset's since 2026-12-26; it was "quick".)
///
/// Changed once since C03-T08c, with the coordinator's approval of 2026-12-28 (B05-T10): the
/// spec no longer states the template's rate of 3 points per second. A stated rate wins over
/// the listener's own (ADR-0020 §3), and without one the compiler takes the same 3 (SDR-19;
/// `sdr_19_a_quick_spec_without_its_rate_has_the_same_score`).
#[test]
fn c03_t08c_quick_spec_on_data_is_unchanged() {
    let mut h = Harness::new("quick-unchanged");
    let csv = h.csv();
    h.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
    let quick = h.ok(&json!({ "command": "spec_quick",
        "args": { "dataset": "d1", "x": "day", "y": "temp" } }));
    insta::assert_snapshot!(quick["text"].as_str().unwrap());
}

#[test]
fn sdr_38_polarity_by_concept_comes_from_the_profile() {
    let mut h = Harness::new("concept");
    h.activate(&profile(
        &json!({ "polarity": { "concepts": { "cost": "negative" } } }),
        &json!({}),
    ));
    h.compile(&spec(
        &json!({ "fields": { "temp": { "concept": "cost" } } }),
    ));
    assert_eq!(
        h.effective("sound.polarity.temp"),
        (json!("negative"), "profile".to_owned())
    );
}

/// 12 §3 through the app: settings < profile < project.
#[test]
fn interaction_settings_follow_the_layers() {
    let mut h = Harness::new("layers");
    let mut settings = h.ok(&json!({ "command": "settings_get" }));
    let settings = settings.as_object_mut().unwrap();
    settings.remove("reply");
    settings["verbosity"] = json!("verbose");
    h.ok(&json!({ "command": "settings_set", "args": { "settings": settings } }));
    assert_eq!(
        h.effective("interaction.verbosity"),
        (json!("verbose"), "settings".to_owned())
    );
    h.ok(&json!({ "command": "profile_activate", "args": { "id": "preset:analyst" } }));
    assert_eq!(
        h.effective("interaction.verbosity"),
        (json!("terse"), "profile".to_owned())
    );
    h.ok(
        &json!({ "command": "profile_save", "args": { "id": "project",
        "profile": profile(&json!({}), &json!({ "verbosity": "verbose" })) } }),
    );
    assert_eq!(
        h.effective("interaction.verbosity"),
        (json!("verbose"), "project".to_owned())
    );
}

#[test]
fn the_project_profile_travels_in_the_bundle() {
    let dir = Arc::new(TempDir::new("projectprofile"));
    let mut h = Harness::in_dir(Arc::clone(&dir));
    h.compile(&spec(&json!({})));
    h.ok(
        &json!({ "command": "profile_save", "args": { "id": "project",
        "profile": profile(&json!({ "timbre": "sine" }), &json!({})) } }),
    );
    let bundle = dir.path().join("p.sonarithm");
    h.ok(&json!({ "command": "project_save_as", "args": { "path": bundle, "embedData": true } }));
    drop(h);
    let mut other = Harness::in_dir(dir);
    other.ok(&json!({ "command": "project_open", "args": { "path": bundle } }));
    assert!(ids(&other.ok(&json!({ "command": "profile_list" }))).contains(&"project".to_owned()));
    let report = other.ok(&json!({ "command": "compile" }));
    assert_eq!(report["score"]["tracks"][0]["instrument"], "sine");
    assert_eq!(other.effective("sound.timbre.temp").1, "project");
}

/// Keyboard §13 (B03-T09): keys in a project's profile are never applied, and opening the
/// project says so (`SNR-APP-092`), while the rest of that profile still applies.
#[test]
fn keyboard_13_a_projects_keys_are_ignored_with_a_notice() {
    let dir = Arc::new(TempDir::new("projectkeys"));
    let mut h = Harness::in_dir(Arc::clone(&dir));
    h.compile(&spec(&json!({})));
    h.ok(
        &json!({ "command": "profile_save", "args": { "id": "project",
        "profile": profile(&json!({}), &json!({ "verbosity": "verbose", "keymap": { "nav.next": "L" } })) } }),
    );
    let bundle = dir.path().join("keys.sonarithm");
    h.ok(&json!({ "command": "project_save_as", "args": { "path": bundle, "embedData": true } }));
    drop(h);
    let sink = sonarithm_app::CollectingSink::new();
    let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
    let mut app = App::new(config, Arc::new(sink.clone())).unwrap();
    // The page has asked for the notices of the start: there are none.
    let ask = json!({ "command": "settings_notices" }).to_string();
    assert_eq!(app.dispatch_json(&ask).unwrap()["notices"], json!([]));
    let open = json!({ "command": "project_open", "args": { "path": bundle } });
    app.dispatch_json(&open.to_string()).unwrap();
    let notices: Vec<(String, String)> = sink
        .events()
        .into_iter()
        .filter_map(|event| match event {
            sonarithm_app::ipc::Event::SettingsNotice { error, notice } => {
                assert_eq!(notice, sonarithm_app::ipc::SettingsNotice::ProjectKeys);
                Some((error.code, error.message))
            }
            _ => None,
        })
        .collect();
    // A notice, once, and the project still opened (ADR-0020's one layer exception).
    let codes: Vec<&str> = notices.iter().map(|(code, _)| code.as_str()).collect();
    assert_eq!(codes, ["SNR-APP-092"]);
    // It says the keys were ignored without listing them.
    let message = &notices[0].1;
    assert!(
        !message.contains("nav.next") && !message.contains("\"L\""),
        "{message}"
    );
    // The listener's own keys are unchanged.
    let settings = app
        .dispatch_json(&json!({ "command": "settings_get" }).to_string())
        .unwrap();
    assert_eq!(settings["keymap"], json!({}), "{settings}");
    let effective = app
        .dispatch_json(&json!({ "command": "settings_effective" }).to_string())
        .unwrap();
    let keys: Vec<&Value> = effective["settings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| {
            s["key"]
                .as_str()
                .is_some_and(|k| k.starts_with("interaction.keymap."))
        })
        .collect();
    assert!(keys.is_empty(), "{keys:?}");
    let verbosity = effective["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "interaction.verbosity")
        .cloned();
    assert_eq!(
        verbosity.map(|s| s["layer"].clone()),
        Some(json!("project"))
    );
}

/// ADR-0020's acceptance condition: a Score compiled with a profile re-renders from the
/// spec its manifest records, with no profile at all, to the same Score hash.
#[test]
fn adr_0020_a_score_re_renders_from_its_manifest_without_the_profile() {
    let mut h = Harness::new("reproduce");
    h.activate(&profile(
        &json!({
            "pitchRange": { "hz": [300, 1200] },
            "timbre": "square",
            "pace": { "pointsPerSecond": 2 },
            "polarity": { "concepts": { "cost": "negative" }, "flippedFields": ["temp"] },
            "context": { "ticks": true, "referenceTone": false, "spokenLegend": false }
        }),
        &json!({}),
    ));
    let report = h.compile(&spec(
        &json!({ "fields": { "temp": { "concept": "cost" } } }),
    ));
    let manifest = h.render();
    let embedded = manifest["spec"]["embedded"].clone();
    // The flip inverted the profile's negative: explicit in the recorded spec.
    assert_eq!(
        embedded["tracks"][0]["channels"]["pitch"]["polarity"],
        "positive"
    );

    // The same data, read as the app reads it (dataset d1 is table 1), and no profile.
    let options = ReadOptions::new().with_ids(BundleId(1), TableId(1));
    let csv = std::fs::canonicalize(h.dir.path().join("temps.csv")).unwrap();
    let bundle = read_file(&csv, None, &options).unwrap().bundle;
    let snr = Sonarithm::builder()
        .with_default_engines()
        .with_navigation()
        .build()
        .unwrap();
    let spec = Spec::from_json_str(embedded.to_string()).unwrap();
    let again = snr
        .compile_with(&spec, &Datasets::new().with("d1", bundle))
        .unwrap();
    assert_eq!(
        Some(again.score_hash().unwrap()),
        report["score"]["scoreHash"].as_str().map(str::to_owned)
    );
}

/// Keyboard §13 rule 6 (#513 review): a profile the user saves or imports may set keys,
/// but never a reserved one, so it cannot turn Tab into a keyboard trap.
#[test]
fn keyboard_13_rule_6_a_profile_cannot_bind_a_reserved_key() {
    let mut h = Harness::new("reserved");
    let trap = profile(
        &json!({}),
        &json!({ "keymap": { "app.preferences": "Tab" } }),
    );
    let saved = h.send(&json!({ "command": "profile_save", "args": { "profile": trap } }));
    assert_eq!(saved.unwrap_err().code, "SNR-APP-091");
    let file = h.dir.path().join("trap.json");
    std::fs::write(&file, serde_json::to_vec(&trap).unwrap()).unwrap();
    let imported = h.send(&json!({ "command": "profile_import", "args": { "path": file } }));
    assert_eq!(imported.unwrap_err().code, "SNR-APP-091");
    // Other keys are the listener's to set in a profile they activate (ADR-0020).
    let other_keys = profile(&json!({}), &json!({ "keymap": { "nav.next": "L" } }));
    h.ok(&json!({ "command": "profile_save", "args": { "profile": other_keys } }));
}

/// Keyboard §13 rule 6: a profile file edited by hand to bind Tab is still read, but the
/// reserved binding is dropped from the effective keymap, and the rest of it applies.
#[test]
fn keyboard_13_rule_6_a_hand_edited_profile_never_binds_tab() {
    let mut h = Harness::new("handedit");
    let id = h.activate(&profile(&json!({}), &json!({ "verbosity": "verbose" })));
    let edited = profile(
        &json!({}),
        &json!({ "verbosity": "verbose", "keymap": { "app.preferences": "Tab", "nav.next": "L" } }),
    );
    let path = h
        .dir
        .path()
        .join("config")
        .join("profiles")
        .join(format!("{id}.json"));
    assert!(path.is_file(), "{}", path.display());
    std::fs::write(&path, serde_json::to_vec_pretty(&edited).unwrap()).unwrap();
    assert_eq!(
        h.effective("interaction.keymap.app.preferences").1,
        "default"
    );
    assert_eq!(
        h.effective("interaction.keymap.nav.next"),
        (json!("L"), "profile".to_owned())
    );
    assert_eq!(
        h.effective("interaction.verbosity"),
        (json!("verbose"), "profile".to_owned())
    );
    // At the next start the dropped binding is said once, by command, never by the chord
    // the file holds (#513 review).
    let dir = Arc::clone(&h.dir);
    drop(h);
    let sink = sonarithm_app::CollectingSink::new();
    let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
    let mut app = App::new(config, Arc::new(sink)).unwrap();
    let reply = app
        .dispatch_json(&json!({ "command": "settings_notices" }).to_string())
        .unwrap();
    let notices = reply["notices"].as_array().unwrap();
    assert_eq!(notices.len(), 1, "{reply}");
    assert_eq!(notices[0]["error"]["code"], "SNR-APP-091");
    assert_eq!(
        notices[0]["notice"],
        json!({ "kind": "keys_refused", "source": "profile", "commands": ["app.preferences"] })
    );
    let message = notices[0]["error"]["message"].as_str().unwrap();
    assert!(message.contains("app.preferences"), "{message}");
    assert!(!message.contains("Tab"), "{message}");
}

const SILENT: &str =
    r#"{ "modalities": { "sonification": false, "speech": false, "braille": false } }"#;

fn silent() -> Value {
    serde_json::from_str(SILENT).unwrap()
}

fn toggle(modality: &str) -> Value {
    json!({ "command": "modality_toggle", "args": { "modality": modality } })
}

fn activate(id: &str) -> Value {
    json!({ "command": "profile_activate", "args": { "id": id } })
}

const SPEECH: &str = "interaction.modalities.speech";
const SOUND: &str = "interaction.modalities.sonification";

/// INFER (OD-30): with the sound off, the preset "Analyst" (no speech, no braille) would
/// leave an app that says nothing. The refusal names the way out, and that way works.
#[test]
fn a11y_10_a_preset_that_would_leave_no_output_is_refused() {
    let mut h = Harness::new("silentpreset");
    h.ok(&toggle("sonification"));
    let refused = h.send(&activate("preset:analyst")).unwrap_err();
    assert_eq!(refused.code, "SNR-APP-094");
    assert!(
        refused.message.contains("Turn the sound on first."),
        "{}",
        refused.message
    );
    // Nothing changed: no profile is in use, and speech is as it was.
    let list = h.ok(&json!({ "command": "profile_list" }));
    assert!(
        list["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["active"] == false)
    );
    assert_eq!(h.effective(SPEECH).0, json!(true));
    h.ok(&toggle("sonification"));
    h.ok(&activate("preset:analyst"));
    assert_eq!(h.effective(SPEECH), (json!(false), "profile".to_owned()));
}

/// The same for a profile that turns everything off by itself, for saving such values into
/// the profile in use, and for the settings.
#[test]
fn a11y_10_no_profile_or_setting_can_turn_every_output_off() {
    let mut h = Harness::new("silentprofile");
    let ids_before = ids(&h.ok(&json!({ "command": "profile_list" })));
    let list = h.ok(&json!({ "command": "profile_save",
        "args": { "profile": profile(&json!({}), &silent()) } }));
    let id = ids(&list)
        .into_iter()
        .find(|id| !ids_before.contains(id))
        .unwrap();
    // It may lie in the list; it cannot be used.
    let refused = h.send(&activate(&id)).unwrap_err();
    assert_eq!(refused.code, "SNR-APP-094");
    assert!(
        refused.message.contains("Choose a profile"),
        "{}",
        refused.message
    );

    let mine = h.activate(&profile(&json!({}), &json!({ "verbosity": "verbose" })));
    let refused = h
        .send(&json!({ "command": "profile_save",
            "args": { "id": mine, "profile": profile(&json!({}), &silent()) } }))
        .unwrap_err();
    assert_eq!(refused.code, "SNR-APP-094");
    // The file is as it was.
    let kept = h.ok(&json!({ "command": "profile_get", "args": { "id": mine } }));
    assert_eq!(kept["profile"]["interaction"]["verbosity"], "verbose");

    let mut settings = h.ok(&json!({ "command": "settings_get" }));
    settings.as_object_mut().unwrap().remove("reply");
    for output in ["sonification", "speech", "braille"] {
        settings["modalities"][output] = json!(false);
    }
    let refused = h
        .send(&json!({ "command": "settings_set", "args": { "settings": settings } }))
        .unwrap_err();
    assert_eq!(refused.code, "SNR-APP-094");
    assert_eq!(h.effective(SPEECH).0, json!(true));
}

/// "Use the profile's choices" takes away the choice that keeps the sound on.
#[test]
fn a11y_10_the_reset_of_the_toggles_is_refused_when_it_would_silence_the_app() {
    let mut h = Harness::new("silentreset");
    // The sound off and on again is an explicit choice, above every profile.
    h.ok(&toggle("sonification"));
    h.ok(&toggle("sonification"));
    h.activate(&profile(&json!({}), &silent()));
    assert_eq!(h.effective(SPEECH).0, json!(false));
    assert_eq!(h.effective(SOUND), (json!(true), "session".to_owned()));
    let refused = h.send(&json!({ "command": "choices_reset" })).unwrap_err();
    assert_eq!(refused.code, "SNR-APP-094");
    assert!(
        refused.message.contains("another profile"),
        "{}",
        refused.message
    );
    assert_eq!(h.effective(SOUND), (json!(true), "session".to_owned()));
}

/// A project cannot be refused for its profile: speech stays on, that is said once, and
/// speech does not go off as the sound comes back.
#[test]
fn a11y_10_a_project_that_turns_every_output_off_leaves_speech_on() {
    let dir = Arc::new(TempDir::new("silentproject"));
    let mut h = Harness::in_dir(Arc::clone(&dir));
    h.compile(&spec(&json!({})));
    // With speech as an explicit choice the project's profile may be saved.
    h.ok(&toggle("speech"));
    h.ok(&toggle("speech"));
    h.ok(&json!({ "command": "profile_save",
        "args": { "id": "project", "profile": profile(&json!({}), &silent()) } }));
    let bundle = dir.path().join("silent.sonarithm");
    h.ok(&json!({ "command": "project_save_as", "args": { "path": bundle, "embedData": true } }));
    drop(h);

    let sink = sonarithm_app::CollectingSink::new();
    let config = AppConfig::new(dir.path().join("other")).with_audio(AudioOutput::null());
    let app = App::new(config, Arc::new(sink.clone())).unwrap();
    let mut h = Harness { app, dir };
    let none = h.ok(&json!({ "command": "settings_notices" }));
    assert_eq!(none["notices"], json!([]));
    let open = json!({ "command": "project_open", "args": { "path": bundle } });
    h.ok(&open);
    let kept = || {
        sink.events()
            .into_iter()
            .filter(|event| {
                matches!(event, sonarithm_app::ipc::Event::SettingsNotice { error, notice }
                    if error.code == "SNR-APP-094"
                    && *notice == sonarithm_app::ipc::SettingsNotice::SpeechKept { project: true })
            })
            .count()
    };
    assert_eq!(kept(), 1);
    assert_eq!(h.effective(SPEECH), (json!(true), "default".to_owned()));
    // The transport follows the project at once: its sound is off.
    let state = h.ok(&json!({ "command": "transport_state" }));
    assert_eq!(state["muted"], true, "{state}");
    // Not said again for the same project, nor by a change that leaves it so.
    h.ok(&open);
    h.ok(&toggle("visual"));
    assert_eq!(kept(), 1);
    // The highlight says nothing about speech: that stays on by the rule, not as a choice.
    assert_eq!(h.effective(SPEECH), (json!(true), "default".to_owned()));
    // Speech cannot be turned off, being the last output.
    assert_eq!(h.send(&toggle("speech")).unwrap_err().code, "SNR-APP-094");
    h.ok(&toggle("sonification"));
    assert_eq!(h.effective(SOUND).0, json!(true));
    assert_eq!(h.effective(SPEECH).0, json!(true));
    h.ok(&toggle("speech"));
    assert_eq!(h.effective(SPEECH).0, json!(false));
}

/// A settings file edited by hand: the app starts with speech on, and says so once.
#[test]
fn a11y_10_the_app_never_starts_without_an_output() {
    let dir = Arc::new(TempDir::new("silentstart"));
    let mut h = Harness::in_dir(Arc::clone(&dir));
    h.ok(&toggle("visual"));
    drop(h);
    let file = dir.path().join("config").join("settings.json");
    let mut settings: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    settings["choices"] = silent()["modalities"].clone();
    std::fs::write(&file, settings.to_string()).unwrap();

    let mut h = Harness::in_dir(dir);
    assert_eq!(h.effective(SPEECH), (json!(true), "default".to_owned()));
    let reply = h.ok(&json!({ "command": "settings_notices" }));
    let notices = reply["notices"].as_array().unwrap();
    assert_eq!(notices.len(), 1, "{reply}");
    assert_eq!(
        notices[0]["notice"],
        json!({ "kind": "speech_kept", "project": false })
    );
    // Another setting can still be changed.
    let mut settings = h.ok(&json!({ "command": "settings_get" }));
    settings.as_object_mut().unwrap().remove("reply");
    settings["theme"] = json!("dark");
    h.ok(&json!({ "command": "settings_set", "args": { "settings": settings } }));
}

/// An import gets a file of its own. A damaged file with that name is kept too, and if it is
/// the profile in use, the imported one does not take its place unasked.
#[test]
fn an_import_never_replaces_a_profile_file_that_cannot_be_read() {
    let mut h = Harness::new("importdamaged");
    let id = h.activate(&profile(&json!({}), &json!({})));
    let profiles = h.dir.path().join("config").join("profiles");
    let file = profiles.join(format!("{id}.json"));
    std::fs::write(&file, "damaged").unwrap();
    let incoming = h.dir.path().join("incoming.json");
    std::fs::write(
        &incoming,
        profile(&json!({}), &json!({ "verbosity": "verbose" })).to_string(),
    )
    .unwrap();
    let list = h.ok(&json!({ "command": "profile_import", "args": { "path": incoming } }));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "damaged");
    assert!(ids(&list).contains(&format!("{id}-2")), "{list}");
    assert_eq!(h.effective("interaction.verbosity").1, "default");
    // The same when the file of the profile in use is gone.
    std::fs::remove_file(&file).unwrap();
    let list = h.ok(&json!({ "command": "profile_import", "args": { "path": incoming } }));
    assert!(ids(&list).contains(&format!("{id}-3")), "{list}");
    assert_eq!(h.effective("interaction.verbosity").1, "default");
}
