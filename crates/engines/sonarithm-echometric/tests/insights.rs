// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Navigable insights and insight cues (C05-T04, RFC-0009 §2–4): every insight of the spec's
//! ECHOMETRIC detectors has a marker in the Score linked to its rows, an insight node in the
//! navigation tree on its own series, and a cue with a text equivalent in the
//! `echometric.insights` track.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::path::Path;

use serde_json::{Value, json};
use sonarithm_audaxis::Audaxis;
use sonarithm_compiler::{Compiled, Compiler, Platform};
use sonarithm_core::engine::CancelToken;
use sonarithm_core::nav::NavKind;
use sonarithm_core::score::{
    EarconKind, EngineVersion, MarkerKind, ScoreEvent, ScoreTrack, TrackRole,
};
use sonarithm_data::DataBundle;
use sonarithm_echometric::Echometric;
use sonarithm_echometric::insights::{INSIGHT_TRACK, cue_log, cues};
use sonarithm_numisona::Numisona;

/// Two series over 20 rows: a steady temperature, and a humidity that rises, with one spike
/// at row 12.
fn two_series(analysis: &Value) -> Value {
    let rows: Vec<Value> = (0..20_u32)
        .map(|i| {
            let temp = 10.0 + f64::from(i % 3) * 0.1;
            let humidity = if i == 12 {
                95.0
            } else {
                40.0 + f64::from(i) * 0.5 + f64::from(i % 4) * 0.25
            };
            json!({ "t": i, "temp": temp, "humidity": humidity })
        })
        .collect();
    json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "inline", "values": rows } },
        "substrate": { "time": { "field": "t", "pace": { "pointsPerSecond": 4 } } },
        "tracks": [
            { "id": "temp", "mark": "tone", "channels": { "pitch": { "field": "temp" } } },
            { "id": "humidity", "mark": "tone", "channels": { "pitch": { "field": "humidity" } } }
        ],
        "analysis": analysis
    })
}

fn compile(spec: &Value) -> Compiled {
    let platform = Platform::new();
    let numisona = Numisona::new();
    let echometric = Echometric;
    let audaxis = Audaxis::new();
    let compiler: Compiler<DataBundle> =
        Compiler::new(&[&platform, &numisona, &echometric, &audaxis]).unwrap();
    compiler
        .compile(&spec.to_string(), &CancelToken::new())
        .unwrap_or_else(|failure| panic!("{failure:?}"))
}

fn insight_track(compiled: &Compiled) -> Option<&ScoreTrack> {
    compiled
        .score
        .tracks
        .iter()
        .find(|t| t.id.as_str() == INSIGHT_TRACK)
}

/// The onset of `row` on the track `id`.
fn onset(compiled: &Compiled, id: &str, row: u64) -> f64 {
    compiled
        .score
        .tracks
        .iter()
        .find(|t| t.id.as_str() == id)
        .unwrap()
        .events
        .iter()
        .find_map(|event| match event {
            ScoreEvent::Note(note) if note.src.is_some_and(|src| src.row == row) => Some(note.t.0),
            _ => None,
        })
        .unwrap()
}

/// A11Y-23, RFC-0009 §2 and §4: each insight has a marker with its label and rows, timed at
/// its first row's onset, sorted by time; and an insight node whose point is that row, on
/// the series of the annotation's field.
#[test]
fn a11y_23_every_insight_has_a_marker_and_a_node_linked_to_its_rows() {
    let compiled = compile(&two_series(&json!({ "detect": ["extrema", "outliers"] })));
    let markers = &compiled.score.markers;
    assert_eq!(markers.len(), compiled.annotations.len());
    assert_ne!(markers.as_slice(), []);
    assert!(markers.windows(2).all(|w| w[0].t.0 <= w[1].t.0), "sorted");
    for annotation in &compiled.annotations {
        let marker = markers
            .iter()
            .find(|m| m.src == Some(annotation.range) && m.label == annotation.label)
            .unwrap_or_else(|| panic!("no marker for {annotation:?}"));
        assert_eq!(marker.kind, MarkerKind::Insight);
        let track = annotation.track.as_ref().unwrap().as_str();
        let first = onset(&compiled, track, annotation.range.start);
        assert!((marker.t.0 - first).abs() < 1e-9, "{annotation:?}");
    }
    // The humidity spike is an outlier at row 12, timed where row 12 plays.
    let outlier = markers.iter().find(|m| m.label == "outlier").unwrap();
    assert_eq!(outlier.src.unwrap().start, 12);
    assert!((outlier.t.0 - onset(&compiled, "humidity", 12)).abs() < 1e-9);

    let tree = compiled.nav.as_ref().unwrap();
    let insights: Vec<_> = tree
        .iter()
        .filter_map(|(_, node)| match &node.kind {
            NavKind::Insight(insight) => Some(insight),
            _ => None,
        })
        .collect();
    assert_eq!(insights.len(), markers.len());
    for insight in insights {
        let target = insight.target.unwrap();
        let Some(NavKind::Point(point)) = tree.node(target).map(|n| &n.kind) else {
            panic!("an insight lands on a point");
        };
        assert_eq!(point.row.row, insight.rows.start, "linked to its first row");
    }
}

/// A11Y-24, A11Y-08, RFC-0009 §3: the `echometric.insights` track plays an `E-LANDMARK`
/// earcon per cue, each on its rows, and the cue log names every insight.
#[test]
fn a11y_24_every_insight_cue_has_a_text_equivalent() {
    let compiled = compile(&two_series(&json!({ "detect": ["extrema", "outliers"] })));
    let track = insight_track(&compiled).expect("an insight track");
    assert_eq!(track.role, TrackRole::Earcon);
    let found = cues(&compiled.score);
    assert_eq!(track.events.len(), found.len());
    for event in &track.events {
        let ScoreEvent::Earcon(earcon) = event else {
            panic!("earcons only: {event:?}");
        };
        assert_eq!(earcon.kind, EarconKind::Landmark);
        assert!(earcon.src.is_some(), "linked to a row");
    }
    let log = cue_log(&found).join("\n");
    for marker in &compiled.score.markers {
        assert!(log.contains(&marker.label), "{} in {log}", marker.label);
    }
}

/// RFC-0009 §3: `analysis.cue` `speech` speaks the labels; `none` adds no track, and the
/// insights stay in the markers and the tree.
#[test]
fn rfc_0009_speech_and_none_cues() {
    let spoken = compile(&two_series(
        &json!({ "detect": ["outliers"], "cue": "speech" }),
    ));
    let track = insight_track(&spoken).unwrap();
    assert_eq!(track.role, TrackRole::Speech);
    assert!(track.events.iter().any(|event| matches!(
        event,
        ScoreEvent::Speech(speech) if speech.text.contains("outlier")
    )));

    let quiet = compile(&two_series(
        &json!({ "detect": ["outliers"], "cue": "none" }),
    ));
    assert!(insight_track(&quiet).is_none());
    assert_ne!(quiet.score.markers, [] as [sonarithm_core::Marker; 0]);
}

/// RFC-0009 §3 amendment 2026-12-26: Monitoring mode alone silences nothing. A compile
/// with no monitoring soundscape keeps every landmark earcon.
#[test]
fn rfc_0009_monitoring_without_a_soundscape_keeps_its_landmarks() {
    let mut spec = two_series(&json!({ "detect": ["extrema", "outliers"] }));
    let analysis = compile(&spec);
    spec["mode"] = json!("monitoring");
    let monitoring = compile(&spec);
    let track = insight_track(&monitoring).expect("the landmarks stay");
    assert_eq!(track.events, insight_track(&analysis).unwrap().events);
}

/// RFC-0009 §5: a spec without ECHOMETRIC detectors gets no markers and no insight track.
#[test]
fn rfc_0009_no_detectors_no_markers() {
    let mut spec = two_series(&json!({}));
    spec.as_object_mut().unwrap().remove("analysis");
    let compiled = compile(&spec);
    assert_eq!(compiled.score.markers, [] as [sonarithm_core::Marker; 0]);
    assert!(insight_track(&compiled).is_none());
}

/// RFC-0009's Testing: one Score snapshot per detector, of its markers and its cue track.
#[test]
fn rfc_0009_markers_and_cues_per_detector() {
    for detector in [
        "extrema",
        "outliers",
        "changepoints",
        "periodicity",
        "trend-segments",
    ] {
        let compiled = compile(&two_series(&json!({ "detect": [detector] })));
        let snapshot = json!({
            "markers": compiled.score.markers,
            "cues": insight_track(&compiled).map(|t| &t.events),
        });
        insta::assert_snapshot!(
            format!("insights_{detector}"),
            serde_json::to_string_pretty(&snapshot).unwrap()
        );
    }
}

/// The `insight-cues` golden case (`cargo xtask golden`) renders this Score: two series with
/// a landmark earcon on each turn, and one earcon where a turn and the outlier share a row.
/// Engine versions are written as `*`. Set `UPDATE_GOLDEN_SCORE=1` to rewrite it, then
/// update the reference.
#[test]
fn insight_golden_score_is_current() {
    let mut score = compile(&two_series(&json!({ "detect": ["extrema", "outliers"] }))).score;
    for version in score.header.engines.values_mut() {
        *version = EngineVersion("*".to_owned());
    }
    let text = serde_json::to_string_pretty(&score).unwrap() + "\n";
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/golden/insight-cues");
    let path = dir.join("score.json");
    if std::env::var_os("UPDATE_GOLDEN_SCORE").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, &text).unwrap();
    }
    let stored = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(
        stored, text,
        "run with UPDATE_GOLDEN_SCORE=1, then `cargo xtask golden --update`"
    );
}
