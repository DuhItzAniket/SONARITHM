// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Functions in the app core (C03-T08; ADR-0017 "Functions"): `function_check` for live
//! diagnostics, `function_open` as a dataset the cursor and the cues work on, the SDR-31
//! calculator. Projects save a function as its definition (tests/projects.rs, RFC-0002 §12).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use sonarithm_app::ipc::{Event, IpcError};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

struct Harness {
    app: App,
    sink: Arc<CollectingSink>,
    dir: TempDir,
}

impl Harness {
    fn new(name: &str) -> Self {
        let dir = TempDir::new(name);
        let sink = Arc::new(CollectingSink::new());
        let app = App::new(config(&dir), sink.clone()).unwrap();
        Self { app, sink, dir }
    }

    /// The text of every announcement so far.
    fn announcements(&self) -> Vec<String> {
        self.sink
            .events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Announcement(info) => Some(info.speech),
                _ => None,
            })
            .collect()
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }
}

fn config(dir: &TempDir) -> AppConfig {
    AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null())
}

fn cubic() -> Value {
    json!({ "command": "function_open", "args": { "expr": "x^3 - 3*x", "domain": [-3, 3] } })
}

#[test]
fn function_check_reads_an_expression_without_opening_anything() {
    let mut h = Harness::new("function-check");
    let good = h.ok(&json!({ "command": "function_check", "args": { "expr": "sin(x) / x" } }));
    assert_eq!(good["reply"], "function_check");
    assert_eq!(good["ok"], true);
    assert_eq!(good["canonical"], "sin(x)/x");
    assert_eq!(good["diagnostics"], json!([]));
    let bad = h.ok(&json!({ "command": "function_check", "args": { "expr": "2x + 1" } }));
    assert_eq!(bad["ok"], false);
    assert_eq!(bad["canonical"], Value::Null);
    assert_eq!(bad["diagnostics"][0]["code"], "SNR-ENG-400");
    assert!(bad["span"].is_array(), "{bad}");
    let variables = h.ok(&json!({ "command": "function_check",
        "args": { "expr": "a*x", "variables": { "a": 2 } } }));
    assert_eq!(variables["canonical"], "a*x");
    let datasets = h.ok(&json!({ "command": "dataset_list" }));
    assert_eq!(datasets["datasets"], json!([]), "nothing was opened");
}

#[test]
fn input_too_large_to_read_is_refused_with_its_code() {
    let mut h = Harness::new("function-too-large");
    let long = "x+".repeat(3000) + "x";
    let err = h
        .send(&json!({ "command": "function_check", "args": { "expr": long } }))
        .unwrap_err();
    assert_eq!(err.code, "SNR-APP-088", "{err}");
    let variables: serde_json::Map<String, Value> =
        (0..65).map(|i| (format!("v{i}"), json!(1.0))).collect();
    let err = h
        .send(&json!({ "command": "function_open",
            "args": { "expr": "x", "domain": [0, 1], "variables": variables } }))
        .unwrap_err();
    assert_eq!(err.code, "SNR-APP-088", "{err}");
}

/// The function opens as a dataset whose critical points name their rows; the cursor goes
/// to a point's row; a spec reading the dataset plays the cues (A11Y-10, A11Y-24).
#[test]
fn a_function_opens_as_a_dataset_the_cursor_and_the_cues_use() {
    let mut h = Harness::new("function-open");
    let opened = h.ok(&cubic());
    assert_eq!(opened["reply"], "function");
    let dataset = &opened["dataset"];
    assert_eq!(dataset["id"], "d1");
    assert_eq!(dataset["name"], "f(x) = x^3 - 3*x");
    let fields: Vec<&str> = dataset["fields"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["name"].as_str())
        .collect();
    assert_eq!(&fields[..3], ["x", "y", "dy"]);
    let function = &opened["function"];
    assert_eq!(function["canonical"], "x^3 - 3*x");
    // What is announced begins with what was found, what is read with the expression.
    let text = |key: &str| function[key].as_str().unwrap().to_owned();
    assert!(
        text("summary").starts_with("f(x) = x^3 - 3*x"),
        "{function}"
    );
    assert!(text("spoken").starts_with("3 zeros, "), "{function}");
    let points = function["criticalPoints"].as_array().unwrap();
    let kinds: Vec<&str> = points.iter().filter_map(|p| p["kind"].as_str()).collect();
    assert!(
        kinds.contains(&"local maximum") && kinds.contains(&"zero"),
        "{function}"
    );
    let maximum = points
        .iter()
        .find(|p| p["kind"] == "local maximum")
        .unwrap();
    assert_eq!(maximum["text"], "local maximum at x = -1, y = 2");
    let row = maximum["row"].as_u64().unwrap();
    let cursor = h.ok(&json!({ "command": "cursor_set",
        "args": { "dataset": "d1", "row": row, "origin": "nav" } }));
    assert_eq!(cursor["row"], row);
    let spec = json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "dataset", "id": "d1" } },
        "substrate": { "time": { "pace": { "duration": { "s": 8 } } } },
        "tracks": [{ "id": "f", "mark": "glide", "channels": { "pitch": { "field": "y" } } }],
        "analysis": { "detect": ["critical-points"], "cue": "earcon" }
    });
    h.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
    let report = h.ok(&json!({ "command": "compile" }));
    assert_eq!(report["ok"], true, "{report}");
    let cues = report["score"]["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "curvasona.cues")
        .unwrap_or_else(|| panic!("{report}"));
    assert_eq!(
        cues["events"], 5,
        "three zeros, two extrema; the inflection merges"
    );
}

/// C03-T08c (A11Y-23, A11Y-28): Quick spec over a function asks for its critical points, as
/// the facade's own function spec does, so the explorer's N reaches them and the cues have
/// their earcons. Before this, a function opened in the app had no insights at all.
#[test]
fn a11y_28_quick_spec_on_a_function_has_its_critical_points() {
    let mut h = Harness::new("function-quick");
    h.ok(&cubic());
    let quick = h.ok(&json!({ "command": "spec_quick",
        "args": { "dataset": "d1", "x": "x", "y": "y" } }));
    let text: Value = serde_json::from_str(quick["text"].as_str().unwrap()).unwrap();
    assert_eq!(text["analysis"], sonarithm::function_analysis());
    let report = h.ok(&json!({ "command": "compile" }));
    assert_eq!(report["ok"], true, "{report}");
    let cues = report["score"]["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "curvasona.cues")
        .unwrap_or_else(|| panic!("no earcons: {report}"));
    assert_eq!(cues["events"], 5, "three zeros, two extrema");
    let moved = h.ok(&json!({ "command": "nav_move",
        "args": { "verb": { "verb": "nextInsight" } } }));
    assert_eq!(moved["outcome"], "moved", "{moved}");
    // N lands on the first critical point in x order, the zero at x = -√3, with the
    // landmark earcon; the cursor goes to the insight's point (A11Y-10).
    assert_eq!(moved["earcon"], "E-LANDMARK", "{moved}");
    let x = moved["cursor"]["x"].as_f64().unwrap();
    assert!((x + 3f64.sqrt()).abs() < 1e-9, "N lands on a zero: {moved}");
    // The value there is a zero, said and shown without a sign.
    let start = std::time::Instant::now();
    let zero = loop {
        if let Some(text) = h.announcements().into_iter().find(|t| t.contains("-1.732")) {
            break text;
        }
        assert!(start.elapsed().as_secs() < 5, "{:?}", h.announcements());
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    assert!(!zero.split(". ").any(|part| part == "-0"), "{zero}");
    assert!(zero.split(". ").any(|part| part == "0"), "{zero}");
}

/// The explorer calls the whole dataset by its own name: the file's, without its folder, or
/// the function's expression. Before, every quick spec was called "quick".
#[test]
fn quick_spec_is_named_after_its_data() {
    let mut h = Harness::new("quick-title");
    let csv = h.dir.path().join("sensor.csv");
    std::fs::write(&csv, "day,temp\n1,8.5\n2,9.25\n3,7\n").unwrap();
    h.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
    h.ok(&cubic());
    for (dataset, x, y, name) in [
        ("d1", "day", "temp", "sensor.csv"),
        ("d2", "x", "y", "f(x) = x^3 - 3*x"),
    ] {
        let quick = h.ok(&json!({ "command": "spec_quick",
            "args": { "dataset": dataset, "x": x, "y": y } }));
        let text: Value = serde_json::from_str(quick["text"].as_str().unwrap()).unwrap();
        assert_eq!(text["name"], name);
        h.ok(&json!({ "command": "compile" }));
        let root = h.ok(&json!({ "command": "nav_move",
            "args": { "verb": { "verb": "landmark", "landmark": "dataset" } } }));
        let path = root["cursor"]["path"].as_array().unwrap();
        assert_eq!(path[0]["level"], "dataset", "{root}");
        let start = std::time::Instant::now();
        while !h.announcements().iter().any(|said| said.contains(name)) {
            assert!(start.elapsed().as_secs() < 5, "{:?}", h.announcements());
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    let folder = h
        .dir
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(!h.announcements().iter().any(|said| said.contains(&folder)));
}

/// "Choose what to hear" on columns named as people name them, with spaces, units, digits and
/// other scripts: each compiles to a Score with sounds, and the explorer and its filter say
/// the column's own name.
#[test]
fn quick_spec_plays_a_column_of_any_name() {
    let mut h = Harness::new("quick-names");
    let names = [
        "Temp (°C)",
        "co2 ppm",
        "2nd",
        "123",
        "温度",
        "monitor-events",
    ];
    let csv = h.dir.path().join("sensor.csv");
    let rows = "1,1,2,3,4,5,6\n2,2,3,4,5,6,7\n3,1,2,3,4,5,6\n";
    std::fs::write(&csv, format!("Day no.,{}\n{rows}", names.join(","))).unwrap();
    h.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
    for name in names {
        h.ok(&json!({ "command": "spec_quick",
            "args": { "dataset": "d1", "x": "Day no.", "y": name } }));
        let report = h.ok(&json!({ "command": "compile" }));
        assert_eq!(report["ok"], true, "{name}: {report}");
        assert_eq!(
            report["score"]["tracks"][0]["events"], 3,
            "{name}: {report}"
        );
        let go = |verb: Value| json!({ "command": "nav_move", "args": { "verb": verb } });
        h.ok(&go(json!({ "verb": "landmark", "landmark": "dataset" })));
        let series = h.ok(&go(json!({ "verb": "into" })));
        h.ok(&go(json!({ "verb": "landmark", "landmark": "filters" })));
        let filter = h.ok(&go(json!({ "verb": "into" })));
        for moved in [series, filter] {
            let path = moved["cursor"]["path"].as_array().unwrap();
            assert_eq!(path.last().unwrap()["label"], name, "{moved}");
        }
    }
}

#[test]
fn a_function_that_cannot_be_sampled_is_an_error_with_its_code() {
    let mut h = Harness::new("function-bad");
    let err = h
        .send(&json!({ "command": "function_open", "args": { "expr": "2x", "domain": [0, 1] } }))
        .unwrap_err();
    assert_eq!(err.code, "SNR-ENG-400", "{err}");
    let err = h
        .send(&json!({ "command": "function_open",
            "args": { "expr": "x", "domain": [0, 1], "samples": 2_000_000 } }))
        .unwrap_err();
    assert_eq!(err.code, "SNR-ENG-404", "{err}");
}

/// A source the spec validator refuses is refused the same way here, with its code, and
/// nothing opens: never a 2-point grid for `samples: 0`, never a silent choice of `step`.
#[test]
fn a_source_the_spec_validator_refuses_is_refused_with_its_code() {
    let mut h = Harness::new("function-source");
    for (args, says) in [
        (json!({ "samples": 0 }), "at least 2"),
        (json!({ "samples": 1 }), "at least 2"),
        (json!({ "samples": 100, "step": 0.1 }), "not both"),
        (json!({ "step": 0 }), "positive"),
        (json!({ "domain": [1, 1] }), "min below max"),
    ] {
        let mut request = json!({ "expr": "x", "domain": [0, 1] });
        for (key, value) in args.as_object().unwrap() {
            request[key] = value.clone();
        }
        let err = h
            .send(&json!({ "command": "function_open", "args": request }))
            .unwrap_err();
        assert_eq!(err.code, "SNR-SPEC-051", "{args}: {err}");
        assert!(err.message.contains(says), "{args}: {err}");
    }
    let datasets = h.ok(&json!({ "command": "dataset_list" }));
    assert_eq!(datasets["datasets"], json!([]), "nothing was opened");
}

/// SDR-31: the calculator gives the numbers a compile reports, on the same grid.
#[test]
fn sdr_31_the_calculator_agrees_with_the_compile() {
    let mut h = Harness::new("function-audify");
    h.ok(&json!({ "command": "function_open",
        "args": { "expr": "sin(x)", "domain": [0, 100], "samples": 2000 } }));
    let readout = h.ok(&json!({ "command": "audify_calculate",
        "args": { "dataset": "d1", "k": 100 } }));
    assert_eq!(readout["reply"], "audify_readout");
    assert_eq!(readout["k"], 100.0);
    assert_eq!(readout["series"], "y");
    assert_eq!(readout["codes"], json!(["SNR-ENG-461"]), "{readout}");
    let spec = json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "dataset", "id": "d1" } },
        "tracks": [{ "id": "a", "mark": "audify", "audify": { "k": 100 } }]
    });
    h.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
    let report = h.ok(&json!({ "command": "compile" }));
    let message = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "SNR-ENG-460")
        .and_then(|d| d["message"].as_str())
        .unwrap_or_else(|| panic!("{report}"))
        .to_owned();
    let duration = readout["durationS"].as_f64().unwrap();
    assert!(
        message.contains(&format!("{duration:.3} s long")),
        "{message} / {readout}"
    );
    let default = h.ok(&json!({ "command": "audify_calculate", "args": { "dataset": "d1" } }));
    let top = default["bandHz"][1].as_f64().unwrap();
    assert!(
        (top - 4000.0).abs() < 1e-6,
        "SDR-44's default top: {default}"
    );
    let err = h
        .send(&json!({ "command": "audify_calculate", "args": { "dataset": "d1", "k": 0 } }))
        .unwrap_err();
    assert_eq!(err.code, "SNR-ENG-463", "{err}");
}

/// The date `day` days after 2016-01-01.
fn date(mut day: u32) -> String {
    let (mut year, mut month) = (2016, 1);
    loop {
        let days = match month {
            2 if year % 4 == 0 => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        if day < days {
            return format!("{year}-{month:02}-{:02}", day + 1);
        }
        day -= days;
        month += 1;
        if month > 12 {
            (year, month) = (year + 1, 1);
        }
    }
}

/// What the calculator answers for one file without a k.
enum Answer {
    /// It plays, with this k and duration, and the note about a click or not.
    Plays(f64, f64, bool),
    /// It says this instead.
    Refused(String),
}

/// F-258, RFC-0007 amendment 4: hourly data of ten years play, daily data of a year play with
/// the note about a click. Rows too far apart for the limit, such as monthly ones or those of
/// a file whose last row is in the year 9999, are told in words, with no k that nobody entered.
/// A chosen k passes up to 10^10 and not above it.
#[test]
fn f_258_slow_data_play_or_are_told_in_words() {
    let mut h = Harness::new("audify-slow");
    let far = |gap: &str| {
        Answer::Refused(format!(
            "The rows are too far apart for audification: {gap}. Play the data as notes instead."
        ))
    };
    let close = "The rows are too close together for audification. Play the data as notes instead.";
    let times = |rows: u32, time: &dyn Fn(u32) -> String| (0..rows).map(time).collect::<Vec<_>>();
    // Ten years from 2016 have 3,653 days.
    let hours = 3_653 * 24;
    let files = [
        (
            "hourly",
            times(hours, &|i| format!("{}T{:02}:00:00Z", date(i / 24), i % 24)),
            Answer::Plays(28_800_000.0, f64::from(hours) / 8_000.0, false),
        ),
        (
            "daily",
            times(365, &date),
            Answer::Plays(691_200_000.0, 365.0 / 8_000.0, true),
        ),
        (
            "minutes",
            times(600, &|i| {
                format!("2026-01-01T{:02}:{:02}:00Z", i / 60, i % 60)
            }),
            Answer::Plays(480_000.0, 600.0 / 8_000.0, true),
        ),
        (
            "monthly",
            times(120, &|i| format!("{}-{:02}-01", 2016 + i / 12, 1 + i % 12)),
            far("30 days on average"),
        ),
        // B05's file: rows a minute apart but for the last one.
        (
            "last-far-away",
            times(60, &|i| match i {
                59 => "9999-12-31T00:00:00Z".to_owned(),
                i => format!("2026-01-01T00:{i:02}:00Z"),
            }),
            far("135 years on average"),
        ),
        (
            "numbers",
            times(100, &|i| (i * 2_000_000).to_string()),
            far("2,000,000 on average in when"),
        ),
        (
            "fine-numbers",
            times(100, &|i| format!("{i}e-9")),
            Answer::Refused(close.to_owned()),
        ),
    ];
    for (n, (name, times, expected)) in files.into_iter().enumerate() {
        let file = h.dir.path().join(format!("{name}.csv"));
        let lines: Vec<String> = times
            .iter()
            .enumerate()
            .map(|(i, time)| format!("{time},{}", i % 17))
            .collect();
        std::fs::write(&file, format!("when,level\n{}\n", lines.join("\n"))).unwrap();
        h.ok(&json!({ "command": "dataset_open", "args": { "path": file } }));
        let id = format!("d{}", n + 1);
        let mut ask = |k: Value| {
            let args = json!({ "dataset": id, "time": "when", "k": k });
            h.send(&json!({ "command": "audify_calculate", "args": args }))
        };
        match (ask(Value::Null), expected) {
            (Err(error), Answer::Refused(text)) => {
                assert_eq!((error.code.as_str(), error.message), ("SNR-ENG-463", text));
            }
            (Ok(readout), Answer::Plays(k, duration, short)) => {
                let near = |key: &str, wanted: f64| {
                    let got = readout[key].as_f64().unwrap();
                    assert!((got / wanted - 1.0).abs() < 1e-12, "{name} {key}: {got}");
                };
                near("k", k);
                near("durationS", duration);
                assert_eq!(readout["samples"], times.len(), "{name}");
                let codes = readout["codes"].as_array().unwrap();
                assert_eq!(codes.contains(&json!("SNR-ENG-467")), short, "{name}");
            }
            (Ok(readout), Answer::Refused(text)) => panic!("{name}: {readout}, not {text}"),
            (Err(error), Answer::Plays(..)) => panic!("{name}: {error}"),
        }
        assert_eq!(ask(json!(1e10)).unwrap()["k"], 1e10, "{name}");
        let error = ask(json!(1e10_f64.next_up())).unwrap_err();
        assert_eq!(
            error.message, "The speed-up k = 10000000000.000002 is outside 0.001 to 10 billion.",
            "{name}"
        );
    }
    assert_eq!(h.announcements(), Vec::<String>::new());
}

/// Format 1.1 (RFC-0002 §12) retires the autosave notice of C03-T08a: autosave keeps a
/// function dataset as its definition, says nothing about it, and a recovery after a crash
/// brings the function back with the rest.
#[test]
fn rfc_0002_12_autosave_keeps_a_function_and_recovers_it() {
    let mut h = Harness::new("function-autosave");
    let csv = h.dir.path().join("temps.csv");
    std::fs::write(
        &csv,
        "day,temp
1,20.5
2,21.0
3,19.8
",
    )
    .unwrap();
    h.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
    h.ok(&cubic());
    let spec = json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "dataset", "id": "d1" } },
        "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }]
    })
    .to_string();
    h.ok(&json!({ "command": "spec_set", "args": { "text": spec } }));
    h.app.autosave_now();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(h.announcements(), Vec::<String>::new(), "nothing to say");
    // Dropped without shutdown: a crash. The next start recovers both datasets.
    let Harness { app, dir, .. } = h;
    drop(app);
    let mut next = App::new(config(&dir), Arc::new(CollectingSink::new())).unwrap();
    let recovery = next
        .dispatch_json(&json!({ "command": "project_recovery" }).to_string())
        .unwrap();
    let id = recovery["autosaves"][0]["id"].clone();
    let recovered = next
        .dispatch_json(&json!({ "command": "project_recover", "args": { "id": id } }).to_string())
        .unwrap();
    let datasets = recovered["datasets"].as_array().unwrap();
    assert_eq!(datasets.len(), 2, "{recovered}");
    assert_eq!(datasets[1]["id"], "d2");
    assert_eq!(datasets[1]["name"], "f(x) = x^3 - 3*x", "{recovered}");
    assert_eq!(datasets[1]["available"], true);
    next.shutdown();
}

/// #498 review: `function_info` gives the function behind any open dataset by its ID: a
/// second function as well as the first, one reopened from a project, and `null` for a
/// dataset that is not a function.
#[test]
fn function_info_finds_each_function_by_its_dataset() {
    let mut h = Harness::new("function-info");
    let csv = h.dir.path().join("temps.csv");
    std::fs::write(&csv, "day,temp\n1,20.5\n2,21.0\n3,19.8\n").unwrap();
    h.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
    let cubic_open = h.ok(&cubic());
    let sine_open = h.ok(&json!({ "command": "function_open",
        "args": { "expr": "sin(x)", "domain": [0, 10] } }));
    let info = |h: &mut Harness, id: &str| {
        h.ok(&json!({ "command": "function_info", "args": { "dataset": id } }))
    };
    let cubic_id = cubic_open["dataset"]["id"].as_str().unwrap().to_owned();
    let sine_id = sine_open["dataset"]["id"].as_str().unwrap().to_owned();
    let cubic = info(&mut h, &cubic_id);
    assert_eq!(cubic["reply"], "function_details");
    assert_eq!(
        cubic["function"], cubic_open["function"],
        "the same as function_open gave"
    );
    assert_eq!(info(&mut h, &sine_id)["function"], sine_open["function"]);
    assert_eq!(
        info(&mut h, "d1")["function"],
        Value::Null,
        "a CSV is not a function"
    );
    let unknown = h
        .send(&json!({ "command": "function_info", "args": { "dataset": "d99" } }))
        .unwrap_err();
    assert!(unknown.code.starts_with("SNR-APP-"), "{unknown}");
    // Reopened from a project, the functions still describe themselves.
    let spec = json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "dataset", "id": sine_id } },
        "tracks": [{ "id": "t", "mark": "glide", "channels": { "pitch": { "field": "y" } } }]
    })
    .to_string();
    h.ok(&json!({ "command": "spec_set", "args": { "text": spec } }));
    let path = h.dir.path().join("functions.sonarithm");
    h.ok(&json!({ "command": "project_save_as", "args": { "path": path, "embedData": true } }));
    let reopened = h.ok(&json!({ "command": "project_open", "args": { "path": path } }));
    let datasets = reopened["datasets"].as_array().unwrap();
    let sine = datasets
        .iter()
        .find(|d| d["name"] == "f(x) = sin(x)")
        .unwrap_or_else(|| panic!("{reopened}"));
    let id = sine["id"].as_str().unwrap().to_owned();
    assert_eq!(info(&mut h, &id)["function"], sine_open["function"]);
}

/// C03-T08: the requests that "New function…" sends for a name with a value and for a step.
/// Two functions that differ only in a value have different names.
#[test]
fn c03_t08_values_and_a_step_open_a_function() {
    let mut h = Harness::new("function-values");
    let mut open = |a: f64| {
        h.ok(&json!({ "command": "function_open", "args": {
            "expr": "a*x - 1", "domain": [0, 1], "samples": null, "step": 0.25,
            "variables": { "a": a }, "name": null } }))
    };
    let two = open(2.0);
    assert_eq!(two["dataset"]["name"], "f(x) = a*x - 1 with a = 2");
    assert_eq!(two["dataset"]["rows"], 5, "0, 0.25, 0.5, 0.75 and 1");
    assert_eq!(
        two["function"]["spoken"],
        "1 zero. f(x) = a*x - 1 with a = 2 from x = 0 to 1, a step of 0.25"
    );
    assert_eq!(open(4.0)["dataset"]["name"], "f(x) = a*x - 1 with a = 4");
    // What the page offers a value for: the code and the place of a name that is not known.
    let check = h.ok(&json!({ "command": "function_check", "args": { "expr": "x + rate" } }));
    assert_eq!(check["diagnostics"][0]["code"], "SNR-ENG-401");
    assert_eq!(check["span"], json!([5, 4]));
}
