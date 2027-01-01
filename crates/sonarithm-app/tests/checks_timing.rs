// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! How long the commands of the Checks take (C05-T11): a measurement to run by hand, not a
//! check. Six edits could settle the findings of its two tracks, so the fixes take six
//! compiles.
//!
//! `cargo test --release -p sonarithm-app --test checks_timing -- --ignored --nocapture`

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "a measurement that prints its figures"
)]

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Instant;

use serde_json::{Value, json};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, NullSink};

/// Runs `request` `rounds` times: the reply, and the times in milliseconds, ascending.
fn time(app: &mut App, request: &Value, rounds: usize) -> (Value, Vec<f64>) {
    let text = request.to_string();
    let mut reply = Value::Null;
    let mut times: Vec<f64> = (0..rounds)
        .map(|_| {
            let start = Instant::now();
            reply = app.dispatch_json(&text).unwrap();
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    times.sort_by(f64::total_cmp);
    (reply, times)
}

fn shown(times: &[f64]) -> String {
    format!(
        "median {:.1} ms, {:.1} to {:.1} ms, n = {}",
        times[times.len() / 2],
        times[0],
        times[times.len() - 1],
        times.len()
    )
}

/// Two tracks over `d1`; with `faults`, findings that six edits could settle. Without them
/// the pace is 6 points per second: at the default 3, 100,000 rows would play for longer than
/// the six hours a Score may last. So at that size the fix of the pace is tried and refused.
fn spec(faults: bool) -> Value {
    let track = |id: &str| {
        let mut channels = json!({ "pitch": { "field": id } });
        if faults {
            channels["pitch"]["range"] = json!({ "hz": [40, 3000] });
            channels["pan"] = json!({ "field": id });
        }
        json!({ "id": id, "mark": "tone", "channels": channels })
    };
    let mut spec = json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "dataset", "id": "d1" } },
        "substrate": { "time": { "field": "t", "pace": { "pointsPerSecond": 6 } } },
        "tracks": [track("a"), track("b")],
    });
    if faults {
        spec["substrate"]["time"]["pace"] = json!({ "pointsPerSecond": 12 });
        spec["context"] = json!({ "reference": { "kind": "static-value", "value": 5 } });
    }
    spec
}

#[test]
#[ignore = "a measurement, run by hand in a release build"]
fn c05_t11_how_long_the_lint_list_takes() {
    for (rows, rounds) in [(100_u32, 20), (100_000, 5)] {
        let dir = TempDir::new("checks-timing");
        let mut csv = String::from("t,a,b\n");
        for t in 0..rows {
            let x = f64::from(t);
            let _ = writeln!(
                csv,
                "{t},{:.3},{:.3}",
                (x / 50.0).sin() * 10.0,
                x / f64::from(rows)
            );
        }
        let path = dir.path().join("d.csv");
        std::fs::write(&path, csv).unwrap();
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let mut app = App::new(config, Arc::new(NullSink)).unwrap();
        time(
            &mut app,
            &json!({ "command": "dataset_open", "args": { "path": path } }),
            1,
        );
        for faults in [false, true] {
            time(
                &mut app,
                &json!({ "command": "spec_set", "args": { "text": spec(faults).to_string() } }),
                1,
            );
            let (report, compile) = time(&mut app, &json!({ "command": "compile" }), rounds);
            assert_eq!(report["ok"], true, "{report}");
            let (list, listing) = time(&mut app, &json!({ "command": "lint_list" }), rounds);
            let (fixes, fixing) = time(&mut app, &json!({ "command": "lint_fixes" }), rounds);
            println!(
                "{rows} rows, {} findings, {} with a fix\n  compile:    {}\n  lint_list:  {}\n  lint_fixes: {}",
                list["findings"].as_array().unwrap().len(),
                fixes["fixes"].as_array().unwrap().len(),
                shown(&compile),
                shown(&listing),
                shown(&fixing)
            );
        }
    }
}

/// A slow wave with noise on it: many turning points, as measured data have.
#[test]
#[ignore = "a measurement, run by hand in a release build"]
fn c05_t11_how_long_suggestions_and_insights_take() {
    for (rows, rounds) in [(1_000_u32, 20), (10_000, 10), (100_000, 5)] {
        let dir = TempDir::new("checks-insights-timing");
        let mut csv = String::from("t,a,b\n");
        for t in 0..rows {
            let x = f64::from(t);
            let noise = ((x * 12.9898).sin() * 43_758.545).fract();
            let _ = writeln!(
                csv,
                "{t},{:.3},{:.3}",
                (x / 50.0).sin() * 10.0 + noise,
                noise
            );
        }
        let path = dir.path().join("d.csv");
        std::fs::write(&path, csv).unwrap();
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let mut app = App::new(config, Arc::new(NullSink)).unwrap();
        time(
            &mut app,
            &json!({ "command": "dataset_open", "args": { "path": path } }),
            1,
        );
        let mut spec = spec(false);
        spec["tracks"].as_array_mut().unwrap().truncate(1);
        spec["analysis"] = json!({ "detect":
            ["extrema", "outliers", "changepoints", "periodicity", "trend-segments"] });
        time(
            &mut app,
            &json!({ "command": "spec_set", "args": { "text": spec.to_string() } }),
            1,
        );
        let (report, compile) = time(&mut app, &json!({ "command": "compile" }), rounds);
        assert_eq!(report["ok"], true, "{report}");
        let (suggested, suggesting) =
            time(&mut app, &json!({ "command": "suggest_mappings" }), rounds);
        let (insights, listing) = time(&mut app, &json!({ "command": "insight_list" }), rounds);
        println!(
            "{rows} rows, {} suggestions, {} insights, {} kB\n  compile:          {}\n  suggest_mappings: {}\n  insight_list:     {}",
            suggested["list"].as_array().unwrap().len(),
            insights["list"].as_array().unwrap().len(),
            insights.to_string().len() / 1_000,
            shown(&compile),
            shown(&suggesting),
            shown(&listing)
        );
    }
}
