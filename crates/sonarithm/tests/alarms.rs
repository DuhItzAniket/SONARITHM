// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Every configured alarm of a live stream sounds, however its series plays (F-265, SDR-35;
//! RFC-0009 §3, first amendment 2026-12-26).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use serde_json::{Value, json};
use sonarithm::{Capacity, Compiled, Datasets, Format, ReadOptions, Sonarithm, Spec, StreamTable};
use sonarithm_core::{EarconKind, ScoreEvent, TableId};

/// A Monitoring stream of 40 rows at 20 per second, level but for a spike at row 20, played
/// with `mark`, whose outliers are an alarm of `salience`.
fn monitor(mark: &str, salience: &str) -> Compiled {
    let rows: Vec<String> = (0..40)
        .map(|t| format!("{t},{}", if t == 20 { 1_000 } else { t % 3 }))
        .collect();
    let csv = format!("t,v\n{}\n", rows.join("\n"));
    let options = ReadOptions::default();
    let loaded = sonarithm::read_bytes(csv.as_bytes(), Format::Csv, "live.csv", &options).unwrap();
    let table = loaded.bundle.primary().unwrap();
    let schema = table.schema().clone();
    let mut stream = StreamTable::new(TableId(1), "live", schema, Capacity::rows(100)).unwrap();
    for batch in table.batches() {
        stream.append(batch.clone()).unwrap();
    }
    let mut track = json!({ "id": "v", "mark": mark });
    if mark != "audify" {
        track["channels"] = json!({ "pitch": { "field": "v" } });
    }
    let spec = json!({
        "specVersion": "0.1",
        "mode": "monitoring",
        "data": { "source": { "kind": "stream", "transport": "websocket", "url": "ws://localhost:9" } },
        "substrate": { "time": { "field": "t", "pace": { "pointsPerSecond": 20 } } },
        "tracks": [track],
        "analysis": { "detect": ["outliers"] },
        "playback": { "monitor": { "alarms": [{ "detector": "outliers", "salience": salience }] } }
    });
    Sonarithm::new()
        .compile_stream(
            &Spec::from_json_str(spec.to_string()).unwrap(),
            &Datasets::new(),
            &stream.snapshot(),
        )
        .unwrap_or_else(|err| panic!("{mark}: {err}"))
}

/// The earcons of `compiled`: kind, time and row.
fn earcons(compiled: &Compiled) -> Vec<(EarconKind, f64, Option<u64>)> {
    compiled
        .score()
        .tracks
        .iter()
        .flat_map(|track| &track.events)
        .filter_map(|event| match event {
            ScoreEvent::Earcon(earcon) => {
                Some((earcon.kind, earcon.t.0, earcon.src.map(|src| src.row)))
            }
            _ => None,
        })
        .collect()
}

/// F-265: an alarm sounds as `E-ALARM`, once, at its row's time, on a series of notes, on a
/// glide and on an audification. No landmark sounds for the same insight, the bed brightens
/// for it, and its text names it.
#[test]
fn sdr_35_an_alarm_sounds_however_its_series_plays() {
    for mark in ["tone", "glide", "audify"] {
        let compiled = monitor(mark, "high");
        let found = earcons(&compiled);
        let [(EarconKind::Alarm, at, Some(20))] = found.as_slice() else {
            panic!("{mark}: one alarm at row 20: {found:?}")
        };
        let marker = &compiled.score().markers[0];
        assert!((at - marker.t.0).abs() < 1e-9, "{mark}: {at} at {marker:?}");
        let bed = compiled
            .score()
            .tracks
            .iter()
            .find(|track| track.id.as_str() == "monitor-bed")
            .unwrap();
        let [ScoreEvent::Glide(bed)] = bed.events.as_slice() else {
            panic!("{mark}: {:?}", bed.events)
        };
        let brightest = bed.curve.iter().map(|p| p.brightness).fold(0.0, f64::max);
        // The audified rows last a few milliseconds, too short to brighten far.
        let resting = 0.15;
        assert!(brightest > resting + 1e-3, "{mark}: {brightest}");
        let log = compiled.alarm_log();
        assert!(
            matches!(log.as_slice(), [line] if line.ends_with("outlier, v")),
            "{mark}: {log:?}"
        );
    }
}

/// RFC-0009 §3: an event that is no configured alarm keeps its landmark where no note plays
/// it; on notes it is SONOTRACE's calm chime, as before.
#[test]
fn rfc_0009_an_event_without_an_alarm_keeps_its_landmark_on_a_glide() {
    let kinds = |mark| -> Vec<EarconKind> {
        earcons(&monitor(mark, "medium"))
            .into_iter()
            .map(|(kind, ..)| kind)
            .collect()
    };
    assert_eq!(kinds("glide"), [EarconKind::Landmark]);
    assert_eq!(kinds("audify"), [EarconKind::Landmark]);
    assert_eq!(kinds("tone"), [EarconKind::Stream]);
}

/// SNR-SPEC-048: an alarm whose detector never runs says so when the spec is read.
#[test]
fn snr_spec_048_reaches_the_caller() {
    let spec: Value = json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "inline", "values": [{ "y": 1 }, { "y": 2 }] } },
        "tracks": [{ "id": "y", "mark": "tone", "channels": { "pitch": { "field": "y" } } }],
        "playback": { "monitor": { "alarms": [{ "detector": "outliers", "salience": "high" }] } }
    });
    let compiled = Sonarithm::new()
        .compile(&Spec::from_json_str(spec.to_string()).unwrap())
        .unwrap();
    let warning = compiled
        .diagnostics()
        .iter()
        .find(|d| d.code.as_str() == "SNR-SPEC-048")
        .unwrap_or_else(|| panic!("{:?}", compiled.diagnostics()));
    assert_eq!(
        warning.message,
        "The alarm on `outliers` can never sound: `analysis.detect` does not name that detector."
    );
}
