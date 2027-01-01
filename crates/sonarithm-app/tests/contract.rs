// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The IPC contract (ADR-0011, ADR-0017): every command answers with the reply kind the
//! generated `REPLY_KINDS` table promises (`ipc::tests` checks `EVENT_CHANNELS`). The
//! TypeScript client relies on both tables.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use sonarithm_app::ipc::binary::View;
use sonarithm_app::ipc::{BINARY_COMMANDS, COMMANDS, Request};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink, OutputOpener};

const CSV: &str = "day,temp\n1,8.5\n2,9.25\n3,7.0\n4,10.5\n";

/// A chart for the correction commands (C02-T06), and where its corrections go.
fn chart(dir: &TempDir) -> (std::path::PathBuf, std::path::PathBuf) {
    let chart = dir.path().join("rain.json");
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../engines/sonarithm-plotsona/tests/corpus/chartjson/vl-line.json"),
        &chart,
    )
    .unwrap();
    (chart, dir.path().join("rain.corrections.json"))
}

/// One request per command, in an order where each can succeed.
/// The relink commands (RFC-0008 §6), run last: a project saved before RFC-0008, whose
/// linked `d2` waits to be checked and relinked.
fn relink_requests(dir: &TempDir) -> Vec<Value> {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pre-470");
    for name in ["pre-470.sonarithm", "more.csv"] {
        std::fs::copy(fixtures.join(name), dir.path().join(name)).unwrap();
    }
    let older = dir.path().join("pre-470.sonarithm");
    vec![
        json!({ "command": "project_open", "args": { "path": older } }),
        json!({ "command": "dataset_relink_check", "args": { "id": "d2" } }),
        json!({ "command": "dataset_relink", "args": { "id": "d2" } }),
    ]
}

/// The raster calibration commands (C02-T10), run last: a chart image opened, checked and
/// applied (it becomes the next dataset), and a second one closed.
fn raster_requests(dir: &TempDir) -> Vec<Value> {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let image = dir.path().join("rain.png");
    std::fs::copy(
        manifest.join("../engines/sonarithm-plotsona/tests/corpus/raster/d3-line@1x.png"),
        &image,
    )
    .unwrap();
    let text =
        std::fs::read_to_string(manifest.join("tests/fixtures/raster/d3-line@1x.calibration.json"))
            .unwrap();
    let spec: Value = serde_json::from_str(&text).unwrap();
    let calibration = json!({ "x": spec["axes"]["x"], "y": spec["axes"]["y"] });
    vec![
        json!({ "command": "chart_raster_open", "args": { "path": image } }),
        json!({ "command": "chart_calibration_check", "args": { "id": 1, "calibration": calibration, "at": [10.5, 10.5] } }),
        json!({ "command": "chart_calibration_apply", "args": { "id": 1, "calibration": calibration } }),
        json!({ "command": "chart_raster_open", "args": { "path": image } }),
        json!({ "command": "chart_raster_close", "args": { "id": 2 } }),
    ]
}

/// One request per command, in an order the dataset IDs depend on (`d1`, `d2`, `d3`), so
/// the list stays one function however long it grows.
#[allow(clippy::too_many_lines, reason = "a list of requests, in order")]
fn requests(dir: &TempDir) -> Vec<Value> {
    let csv = dir.path().join("t.csv");
    std::fs::write(&csv, CSV).unwrap();
    let spec = json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "dataset", "id": "d1" } },
        "substrate": { "time": { "field": "day" } },
        "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }]
    })
    .to_string();
    let live = json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "stream", "transport": "tail", "path": csv } },
        "substrate": { "time": { "field": "day", "pace": { "secondsPerUnit": 1 } } },
        "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }]
    })
    .to_string();
    let wav = dir.path().join("t.wav");
    let project = dir.path().join("t.sonarithm");
    let exported = dir.path().join("contract.json");
    let (chart, corrections) = chart(dir);
    vec![
        json!({ "command": "hello", "args": { "protocol": 1 } }),
        json!({ "command": "dataset_open", "args": { "path": csv } }),
        json!({ "command": "dataset_list" }),
        json!({ "command": "spec_set", "args": { "text": spec } }),
        json!({ "command": "spec_get" }),
        json!({ "command": "spec_apply", "args": { "patch": [
            { "op": "replace", "path": "/tracks/0/id", "value": "t" }
        ], "label": "Rename track" } }),
        json!({ "command": "spec_validate", "args": { "text": "{}" } }),
        json!({ "command": "spec_effective" }),
        json!({ "command": "compile" }),
        json!({ "command": "transport_state" }),
        json!({ "command": "transport_seek", "args": { "seconds": 0.5 } }),
        json!({ "command": "transport_seek_by", "args": { "deltaS": -0.25 } }),
        json!({ "command": "transport_set_speed", "args": { "speed": 1.5 } }),
        json!({ "command": "transport_set_loop", "args": { "range": null } }),
        json!({ "command": "transport_play" }),
        json!({ "command": "transport_pause" }),
        json!({ "command": "announce_repeat" }),
        json!({ "command": "nav_move", "args": { "verb": { "verb": "into" } } }),
        json!({ "command": "nav_where" }),
        json!({ "command": "braille_route", "args": { "cell": 0 } }),
        json!({ "command": "nav_query", "args": { "query": { "query": "maximum" } } }),
        json!({ "command": "lint_list" }),
        json!({ "command": "lint_fixes" }),
        json!({ "command": "suggest_mappings" }),
        json!({ "command": "insight_list" }),
        json!({ "command": "table_find", "args": { "dataset": "d1",
            "query": { "text": "7", "number": "7", "truth": null, "missing": false },
            "field": null, "sort": { "field": "temp", "descending": true },
            "from": { "row": 0, "column": 0 }, "backward": false } }),
        json!({ "command": "announce", "args": { "text": "Exported t.wav", "kind": "message", "ticket": 1 } }),
        json!({ "command": "music_scales", "args": { "track": "t", "tonic": "C" } }),
        json!({ "command": "instrument_preview", "args": { "track": "t" } }),
        json!({ "command": "stream_offer", "args": { "transport": "tail", "path": csv } }),
        // The first offer's token.
        json!({ "command": "stream_connect", "args": { "token": 1 } }),
        json!({ "command": "live_outputs", "args": { "ports": true } }),
        json!({ "command": "live_output_offer", "args": { "target": {
            "kind": "osc", "address": "127.0.0.1:57120" } } }),
        // The second offer's token. The stand-in opens no socket.
        json!({ "command": "live_output_open", "args": { "token": 2 } }),
        json!({ "command": "live_output_close", "args": { "kind": "osc" } }),
        json!({ "command": "stream_list" }),
        json!({ "command": "stream_fields", "args": { "id": "s1" } }),
        // No row has come (a followed file is read from its end), so no field is checked.
        json!({ "command": "spec_live", "args": { "stream": "s1", "sound": {
            "y": "temp", "time": "day", "domain": [5, 15], "events": false, "mark": "glide" } } }),
        json!({ "command": "spec_set", "args": { "text": live } }),
        json!({ "command": "live_start", "args": { "stream": "s1" } }),
        json!({ "command": "live_stop" }),
        json!({ "command": "spec_set", "args": { "text": spec } }),
        // Listening unloaded the Score that the export below renders.
        json!({ "command": "compile" }),
        json!({ "command": "stream_hide", "args": { "id": "s1" } }),
        json!({ "command": "stream_pause", "args": { "id": "s1" } }),
        json!({ "command": "stream_set", "args": { "id": "s1", "paused": true, "hidden": true } }),
        json!({ "command": "stream_resume", "args": { "id": "s1" } }),
        json!({ "command": "stream_stop", "args": { "id": "s1" } }),
        json!({ "command": "stop_all" }),
        json!({ "command": "transport_stop" }),
        json!({ "command": "export_render", "args": { "options": { "path": wav, "cues": false, "preserveLevel": false } } }),
        json!({ "command": "job_status", "args": { "id": 1 } }),
        json!({ "command": "job_cancel", "args": { "id": 1 } }),
        json!({ "command": "job_list" }),
        json!({ "command": "history_undo" }),
        json!({ "command": "history_redo" }),
        json!({ "command": "settings_get" }),
        json!({ "command": "settings_notices" }),
        json!({ "command": "devices_list" }),
        json!({ "command": "device_select", "args": { "id": null } }),
        // Session 1 crashed before this one started (see `crash`).
        json!({ "command": "project_recovery" }),
        json!({ "command": "project_recover", "args": { "id": 1 } }),
        json!({ "command": "project_discard_recovery" }),
        json!({ "command": "project_get" }),
        json!({ "command": "project_save_as", "args": { "path": project, "embedData": true } }),
        json!({ "command": "project_data_choice", "args": { "embedData": true } }),
        json!({ "command": "project_save" }),
        json!({ "command": "project_recent" }),
        json!({ "command": "project_open_recent", "args": { "index": 0 } }),
        json!({ "command": "project_open", "args": { "path": project } }),
        json!({ "command": "profile_list" }),
        json!({ "command": "profile_get", "args": { "id": "preset:analyst" } }),
        json!({ "command": "profile_save", "args": { "profile": {
            "format": "sonarithm-profile", "formatVersion": "1.0", "name": "Contract" } } }),
        json!({ "command": "profile_activate", "args": { "id": "contract" } }),
        json!({ "command": "profile_export", "args": { "id": "contract", "path": exported } }),
        json!({ "command": "profile_import", "args": { "path": exported } }),
        json!({ "command": "profile_flip_polarity", "args": { "field": "temp" } }),
        json!({ "command": "settings_effective" }),
        json!({ "command": "modality_toggle", "args": { "modality": "visual" } }),
        json!({ "command": "choices_reset" }),
        json!({ "command": "spec_quick", "args": { "dataset": "d1", "x": "day", "y": "temp" } }),
        json!({ "command": "cursor_set", "args": { "dataset": "d1", "row": 0, "origin": "table" } }),
        json!({ "command": "cursor_get" }),
        json!({ "command": "dataset_open", "args": { "path": chart } }),
        json!({ "command": "corrections_get", "args": { "dataset": "d2" } }),
        json!({ "command": "corrections_apply", "args": { "dataset": "d2", "patch": [{ "op": "add", "path": "/edits/-", "value": {
            "op": "move", "id": "e1", "series": "north", "point": 0, "was": { "y": 99.2 }, "to": { "y": 100 }, "before": { "class": "exact" } } }] } }),
        json!({ "command": "corrections_export", "args": { "dataset": "d2", "path": corrections } }),
        json!({ "command": "corrections_import", "args": { "dataset": "d2", "path": corrections } }),
        json!({ "command": "chart_points", "args": { "dataset": "d2", "limit": 3 } }),
        json!({ "command": "chart_point_edit", "args": { "dataset": "d2", "edit": { "op": "add", "series": "south", "x": "Dec", "y": 1.0 } } }),
        json!({ "command": "function_check", "args": { "expr": "x^2 - 1" } }),
        json!({ "command": "function_open", "args": { "expr": "sin(x)", "domain": [0, 10] } }),
        json!({ "command": "function_info", "args": { "dataset": "d3" } }),
        json!({ "command": "audify_calculate", "args": { "dataset": "d3", "k": 1000 } }),
        json!({ "command": "dataset_close", "args": { "id": "d1" } }),
        json!({ "command": "project_new" }),
        json!({ "command": "tutorial_open", "args": { "data": "year" } }),
    ]
}

/// A session that opens the first dataset and sets the first spec of `requests`, then
/// crashes: its autosave is what `project_recover` opens.
fn crash(config: &AppConfig, requests: &[Value]) {
    let mut app = App::new(config.clone(), Arc::new(CollectingSink::new())).unwrap();
    for command in ["dataset_open", "spec_set"] {
        let request = requests.iter().find(|r| r["command"] == command).unwrap();
        app.dispatch_json(&request.to_string()).unwrap();
    }
    assert!(app.autosave_now());
}

#[test]
fn every_command_answers_with_its_declared_reply_kind() {
    let dir = TempDir::new("contract");
    let sink = CollectingSink::new();
    let outputs = OutputOpener::new(
        || Ok(Vec::new()),
        |_, _| Ok(Box::new(sonarithm_axonote_live::Sinks::default())),
    );
    let config = AppConfig::new(dir.path().join("config"))
        .with_audio(AudioOutput::null())
        .with_output_opener(outputs);
    let mut requests = requests(&dir);
    crash(&config, &requests);
    let mut app = App::new(config, Arc::new(sink)).unwrap();
    let table: std::collections::BTreeMap<&str, &str> = COMMANDS.iter().copied().collect();
    let mut seen = BTreeSet::new();
    requests.extend(relink_requests(&dir));
    requests.extend(raster_requests(&dir));
    // settings_set needs the settings as they are.
    let settings = app
        .dispatch_json(&json!({ "command": "settings_get" }).to_string())
        .unwrap();
    let mut settings = settings.as_object().unwrap().clone();
    settings.remove("reply");
    requests.push(json!({ "command": "settings_set", "args": { "settings": settings } }));
    for request in requests {
        let parsed: Request = serde_json::from_value(request.clone()).unwrap();
        let command = parsed.name();
        let reply = app
            .dispatch_json(&request.to_string())
            .unwrap_or_else(|err| panic!("{command} failed: {err}"));
        assert_eq!(
            reply["reply"].as_str(),
            table.get(command).copied(),
            "{command}"
        );
        if command == "export_render" {
            assert!(app.wait_for_jobs(Duration::from_secs(60)));
        }
        seen.insert(command);
    }
    let all: BTreeSet<&str> = table.keys().copied().collect();
    assert_eq!(seen, all, "every command in COMMANDS is exercised");
    assert_eq!(table.len(), COMMANDS.len(), "no command is listed twice");

    // The binary commands answer with views through their own entry point.
    let csv = dir.path().join("t.csv");
    let reopened = app
        .dispatch_json(&json!({ "command": "dataset_open", "args": { "path": csv } }).to_string())
        .unwrap();
    let id = reopened["id"].as_str().unwrap();
    let mut binary = BTreeSet::new();
    for request in [
        json!({ "command": "view_get", "args": { "dataset": id, "x": "day", "y": "temp",
                "range": null, "pxWidth": 8, "method": "m4" } }),
        json!({ "command": "table_page", "args": { "dataset": id, "offset": 0, "limit": 2,
                "sort": null } }),
        json!({ "command": "playhead_map", "args": { "dataset": id, "x": "day", "y": "temp",
                "range": null, "pxWidth": 8 } }),
    ] {
        let parsed: Request = serde_json::from_value(request).unwrap();
        let command = parsed.name();
        assert!(
            !table.contains_key(command),
            "{command} is not a JSON command"
        );
        let bytes = app.dispatch_binary(parsed).unwrap();
        assert!(View::decode(&bytes).is_ok(), "{command}");
        binary.insert(command);
    }
    assert_eq!(
        binary,
        BINARY_COMMANDS.iter().copied().collect::<BTreeSet<_>>()
    );
}
