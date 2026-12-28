// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The spec as the compiler reads it, for the inspector (B05-T02, ADR-0017 "Spec effective
//! values"): its defaults come from the compiler's own path, so the inspector and a
//! compile never disagree.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::sync::Arc;

use serde_json::{Value, json};
use sonarithm_app::ipc::IpcError;
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, NullSink};

/// A current-version spec with inline data, so it compiles with no dataset open.
const SPEC: &str = r#"{
  "specVersion": "0.4",
  "name": "Temperatures",
  "data": {
    "source": { "kind": "inline", "values": [
      { "day": 1, "temp": 8.5 }, { "day": 2, "temp": 9.25 }, { "day": 3, "temp": 7.0 }
    ] },
    "fields": { "temp": { "type": "quantitative", "unit": "°C", "concept": "temperature" } }
  },
  "substrate": { "time": { "field": "day" } },
  "tracks": [ { "id": "temps", "mark": "tone", "channels": { "pitch": { "field": "temp" } } } ]
}"#;

fn app(dir: &TempDir) -> App {
    let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
    App::new(config, Arc::new(NullSink)).unwrap()
}

fn send(app: &mut App, request: &Value) -> Result<Value, IpcError> {
    app.dispatch_json(&request.to_string())
}

fn set(app: &mut App, text: &str) {
    send(
        app,
        &json!({ "command": "spec_set", "args": { "text": text } }),
    )
    .unwrap();
}

fn hashes(app: &mut App) -> (Value, Value) {
    let report = send(app, &json!({ "command": "compile" })).unwrap();
    assert_eq!(report["ok"], true, "{report}");
    (
        report["score"]["specHash"].clone(),
        report["score"]["scoreHash"].clone(),
    )
}

/// B05-T02: compiling the effective text gives the same spec hash and the same Score as
/// compiling the spec it came from.
#[test]
fn b05_t02_compiling_the_effective_spec_gives_the_same_score() {
    let dir = TempDir::new("effective-score");
    let mut app = app(&dir);
    set(&mut app, SPEC);
    let original = hashes(&mut app);
    let effective = send(&mut app, &json!({ "command": "spec_effective" })).unwrap();
    assert_eq!(effective["reply"], "spec_effective");
    assert_eq!(effective["migrated"], false);
    let text = effective["text"].as_str().unwrap().to_owned();
    set(&mut app, &text);
    assert_eq!(hashes(&mut app), original);
}

/// F-340: why a reset of the rate or the reference tone in the inspector takes the whole
/// object away. Without it the spec compiles as before; an empty one is refused.
#[test]
fn sdr_17_sdr_19_a_reset_takes_the_whole_pace_and_reference() {
    let dir = TempDir::new("effective-reset");
    let mut app = app(&dir);
    let mut spec: Value = serde_json::from_str(SPEC).unwrap();
    set(&mut app, &spec.to_string());
    let original = hashes(&mut app);
    spec["context"] = json!({});
    set(&mut app, &spec.to_string());
    assert_eq!(hashes(&mut app), original);
    for (pointer, key) in [("/substrate/time", "pace"), ("/context", "reference")] {
        let mut empty = spec.clone();
        empty.pointer_mut(pointer).unwrap()[key] = json!({});
        set(&mut app, &empty.to_string());
        let report = send(&mut app, &json!({ "command": "compile" })).unwrap();
        assert_eq!(report["ok"], false, "{key}");
    }
}

/// B05-T02, SDR-08, SDR-09: the defaults the compiler writes in are reported with their
/// rules, at the pointers the inspector edits, and the effective text holds their values.
#[test]
fn sdr_08_sdr_09_the_effective_spec_names_each_default_and_its_rule() {
    let dir = TempDir::new("effective-defaults");
    let mut app = app(&dir);
    set(&mut app, SPEC);
    let effective = send(&mut app, &json!({ "command": "spec_effective" })).unwrap();
    let defaults = effective["defaults"].as_array().unwrap();
    let rules_at = |pointer: &str| {
        defaults
            .iter()
            .find(|d| d["pointer"] == pointer)
            .map(|d| d["rules"].clone())
    };
    assert_eq!(
        rules_at("/tracks/0/channels/pitch/range"),
        Some(json!(["SDR-08"]))
    );
    assert_eq!(
        rules_at("/tracks/0/channels/pitch/space"),
        Some(json!(["SDR-09"]))
    );
    let spec: Value = serde_json::from_str(effective["text"].as_str().unwrap()).unwrap();
    let range: Vec<f64> = spec
        .pointer("/tracks/0/channels/pitch/range/hz")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    assert_eq!(range, [400.0, 1400.0]);
    // A value the spec writes is not a default.
    assert_eq!(rules_at("/tracks/0/channels/pitch/field"), None);
    // The rate and the reference tone are filled in whole, so that is where the inspector
    // looks for their rules (SDR-17, SDR-19), and what a reset takes away.
    assert_eq!(rules_at("/substrate/time/pace"), Some(json!(["SDR-19"])));
    assert_eq!(rules_at("/context/reference"), Some(json!(["SDR-17"])));
    assert_eq!(rules_at("/context/ticks/enabled"), Some(json!(["SDR-16"])));
}

/// B05-T02: the concept table comes with it; `auto` polarity follows each row.
#[test]
fn b05_t02_the_concept_table_lists_every_row_with_its_auto_polarity() {
    let dir = TempDir::new("effective-concepts");
    let mut app = app(&dir);
    let effective = send(&mut app, &json!({ "command": "spec_effective" })).unwrap();
    assert_eq!(effective["text"], Value::Null);
    let concepts = effective["concepts"].as_array().unwrap();
    assert_ne!(concepts.as_slice(), &[] as &[Value]);
    for concept in concepts {
        let auto = concept["autoPolarity"].as_str().unwrap();
        let expected = if concept["polarity"] == "negative" {
            "negative"
        } else {
            "positive"
        };
        assert_eq!(auto, expected, "{concept}");
    }
    // The validator's limits come too (B05-T02): pitch takes 20 to 20000 Hz.
    let pitch = effective["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["channel"] == "pitch")
        .unwrap();
    assert_eq!(pitch["min"].as_f64(), Some(20.0));
    assert_eq!(pitch["max"].as_f64(), Some(20_000.0));
    assert_eq!(pitch["units"], json!(["hz", "midi", "cents"]));
    let names: Vec<&str> = concepts.iter().filter_map(|c| c["id"].as_str()).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted);
}

/// B05-T02: an older version the spec crate reads as written is not migrated, so its
/// pointers are the text's and the inspector edits it; a text that is not a spec says why.
#[test]
fn b05_t02_an_older_or_unreadable_spec_is_reported_as_such() {
    let dir = TempDir::new("effective-migrated");
    let mut app = app(&dir);
    set(&mut app, &SPEC.replace("\"0.4\"", "\"0.1\""));
    let effective = send(&mut app, &json!({ "command": "spec_effective" })).unwrap();
    assert_eq!(effective["migrated"], false);
    assert_ne!(effective["text"], Value::Null);
    // spec_apply keeps a patched spec that no longer reads as a spec (B05-T01).
    set(&mut app, SPEC);
    send(
        &mut app,
        &json!({ "command": "spec_apply", "args": {
            "patch": [{ "op": "replace", "path": "/tracks", "value": "none" }],
            "label": null
        } }),
    )
    .unwrap();
    let effective = send(&mut app, &json!({ "command": "spec_effective" })).unwrap();
    assert_eq!(effective["text"], Value::Null);
    assert_ne!(
        effective["diagnostics"].as_array().unwrap().as_slice(),
        &[] as &[Value]
    );
}
