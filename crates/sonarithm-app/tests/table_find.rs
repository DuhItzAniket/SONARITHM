// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `table_find` (keyboard §5.18, ADR-0017 "Finding a cell"): which cell of the data table a
//! search goes to. The matching itself is tested in `sonarithm-data` (`find`).

#![allow(clippy::unwrap_used, reason = "integration tests on small data")]

use std::sync::Arc;

use serde_json::{Value, json};
use sonarithm_app::ipc::binary::{ROW_COLUMN, Values, View};
use sonarithm_app::ipc::{IpcError, Request};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, NullSink};

/// Ages descending: Mo 41, Ada 36, Lin 29, then Grace, who has none.
const PEOPLE: &str = "name,age,score\nAda,36,9.5\nGrace,,7.25\nLin,29,8.0\nMo,41,\n";

fn app(dir: &TempDir) -> App {
    let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
    App::new(config, Arc::new(NullSink)).unwrap()
}

fn open(app: &mut App, dir: &TempDir, csv: &str) -> String {
    let path = dir.path().join("people.csv");
    std::fs::write(&path, csv).unwrap();
    let reply = app
        .dispatch_json(&json!({ "command": "dataset_open", "args": { "path": path } }).to_string())
        .unwrap();
    reply["id"].as_str().unwrap().to_owned()
}

/// A search for `text`, with `change` over its other arguments.
fn request(dataset: &str, text: &str, change: &Value) -> Value {
    let mut args = json!({
        "dataset": dataset,
        "query": { "text": text, "number": null, "truth": null, "missing": false },
        "field": null, "sort": null, "from": null, "backward": false,
    });
    for (key, value) in change.as_object().unwrap() {
        args[key] = value.clone();
    }
    json!({ "command": "table_find", "args": args })
}

fn find(app: &mut App, request: &Value) -> Result<Value, IpcError> {
    app.dispatch_json(&request.to_string())
}

#[test]
fn a_match_is_named_by_its_place_in_the_order_shown() {
    let dir = TempDir::new("find-order");
    let mut app = app(&dir);
    let id = open(&mut app, &dir, PEOPLE);
    let sort = json!({ "field": "age", "descending": true });
    let reply = find(&mut app, &request(&id, "a", &json!({ "sort": sort }))).unwrap();
    // Ada, then Grace: the second and the fourth row of that order.
    assert_eq!(
        reply,
        json!({
            "reply": "table_match",
            "found": { "position": 1, "field": "name", "index": 1, "wrapped": false },
            "matches": 2,
        })
    );
    // On from Ada, who is row 0 of the dataset.
    let from = json!({ "sort": sort, "from": { "row": 0, "column": 1 } });
    let reply = find(&mut app, &request(&id, "a", &from)).unwrap();
    assert_eq!(reply["found"]["position"], 3);
    assert_eq!(reply["found"]["index"], 2);
    // The place is the offset of a page that starts with that row.
    let page: Request = serde_json::from_value(json!({
        "command": "table_page",
        "args": { "dataset": id, "offset": 3, "limit": 1, "sort": sort }
    }))
    .unwrap();
    let view = View::decode(&app.dispatch_binary(page).unwrap()).unwrap();
    let rows = view.columns.iter().find(|c| c.name == ROW_COLUMN).unwrap();
    assert_eq!(rows.values, Values::I64(vec![1]));
}

#[test]
fn a_number_a_missing_value_and_nothing_are_found_or_not() {
    let dir = TempDir::new("find-kinds");
    let mut app = app(&dir);
    let id = open(&mut app, &dir, PEOPLE);
    let query = |text: &str, number: Option<&str>, missing: bool| json!({ "query": { "text": text, "number": number, "truth": null, "missing": missing } });
    let eight = request(&id, "", &query("8.0", Some("8.0"), false));
    let reply = find(&mut app, &eight).unwrap();
    assert_eq!(reply["found"]["field"], "score");
    assert_eq!(reply["matches"], 1);
    let none = request(&id, "", &query("no value", None, true));
    assert_eq!(find(&mut app, &none).unwrap()["matches"], 2);
    let nothing = find(&mut app, &request(&id, "Zoe", &json!({}))).unwrap();
    assert_eq!(nothing["found"], Value::Null);
    assert_eq!(nothing["matches"], 0);
}

#[test]
fn what_cannot_be_searched_is_refused_with_its_code() {
    let dir = TempDir::new("find-refused");
    let mut app = app(&dir);
    let id = open(&mut app, &dir, PEOPLE);
    let number = |number: &str| json!({ "query": { "text": "x", "number": number, "truth": null, "missing": false } });
    let longest = "ä".repeat(256);
    let refused = [
        (request("d9", "a", &json!({})), "SNR-APP-002"),
        (
            request(&id, &format!("{longest}ä"), &json!({})),
            "SNR-APP-105",
        ),
        (request(&id, "", &number(&"1".repeat(257))), "SNR-APP-105"),
        (request(&id, "", &number("1e3")), "SNR-APP-009"),
        (request(&id, "", &number("+5")), "SNR-APP-009"),
        (
            request(&id, "a", &json!({ "field": "height" })),
            "SNR-DATA-050",
        ),
        (
            request(
                &id,
                "a",
                &json!({ "sort": { "field": "height", "descending": false } }),
            ),
            "SNR-DATA-050",
        ),
    ];
    for (request, code) in refused {
        assert_eq!(
            find(&mut app, &request).unwrap_err().code,
            code,
            "{request}"
        );
    }
    // The longest text, in characters and not in bytes, and a negative zero.
    assert!(find(&mut app, &request(&id, &longest, &json!({}))).is_ok());
    assert!(find(&mut app, &request(&id, "", &number("-0"))).is_ok());
}

/// One search at a time: a newer one takes the place of an older one, and neither needs the
/// app, which a host has released by then.
#[test]
fn a_newer_search_ends_an_older_one() {
    let dir = TempDir::new("find-newest");
    let mut app = app(&dir);
    let id = open(&mut app, &dir, PEOPLE);
    let search =
        |text: &str| -> Request { serde_json::from_value(request(&id, text, &json!({}))).unwrap() };
    let older = app.table_search(search("Ada")).unwrap();
    let newer = app.table_search(search("Lin")).unwrap();
    // The dataset can even be closed meanwhile.
    let close = json!({ "command": "dataset_close", "args": { "id": id } });
    app.dispatch_json(&close.to_string()).unwrap();
    assert_eq!(older.run().unwrap_err().code, "SNR-APP-106");
    let reply = serde_json::to_value(newer.run().unwrap()).unwrap();
    assert_eq!(reply["found"]["position"], 2);
    let other = app.table_search(Request::SpecGet).unwrap_err();
    assert_eq!(other.code, "SNR-APP-009");
}
