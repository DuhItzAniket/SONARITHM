// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Playback without the series a listener took out (C05-T14, RFC-0009 §3 second amendment
//! 2026-12-26, ADR-0017 "Filters and playback"; A11Y-24, SDR-35).
//!
//! The check of most of these tests: a Score of two series played without the second one has
//! the insights, cues and captions of a spec that never had it.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::collections::BTreeSet;

use serde_json::{Value, json};
use sonarithm::{Capacity, Compiled, Datasets, Format, ReadOptions, Sonarithm, Spec, StreamTable};
use sonarithm_core::{Earcon, EarconKind, Score, ScoreEvent, ScoreTrack, TableId, TrackId};

const INSIGHTS: &str = "echometric.insights";
const SOUNDSCAPE: &str = "monitor-events";

/// 40 rows of two level series: `a` spikes at rows 10 and 30, `b` at rows 12, 20 and 30.
fn rows() -> Vec<(u32, f64, f64)> {
    let level = |t: u32| f64::from(t % 3) * 0.1;
    (0..40)
        .map(|t| {
            let a = if [10, 30].contains(&t) {
                100.0
            } else {
                level(t)
            };
            let b = if [12, 20, 30].contains(&t) {
                100.0
            } else {
                level(t + 1)
            };
            (t, a, b)
        })
        .collect()
}

/// A spec of `tracks` over `source`, at 20 points per second: 50 ms apart, so an insight
/// at row 10 and one at row 12 share a cue (150 ms).
fn spec(source: &Value, tracks: &[&str], analysis: &Value) -> Value {
    let tracks: Vec<Value> = tracks
        .iter()
        .map(|id| json!({ "id": id, "mark": "tone", "channels": { "pitch": { "field": id } } }))
        .collect();
    json!({
        "specVersion": "0.1",
        "data": { "source": source },
        "substrate": { "time": { "field": "t", "pace": { "pointsPerSecond": 20 } } },
        "tracks": tracks,
        "analysis": analysis
    })
}

fn compile(tracks: &[&str], analysis: &Value) -> Compiled {
    let values: Vec<Value> = rows()
        .into_iter()
        .map(|(t, a, b)| json!({ "t": t, "a": a, "b": b }))
        .collect();
    let source = json!({ "kind": "inline", "values": values });
    let spec = spec(&source, tracks, analysis).to_string();
    Sonarithm::new()
        .compile(&Spec::from_json_str(spec).unwrap())
        .unwrap()
}

/// The same data as a Monitoring stream, whose outliers are configured alarms.
fn monitor(tracks: &[&str]) -> Compiled {
    let lines: Vec<String> = rows()
        .into_iter()
        .map(|(t, a, b)| format!("{t},{a},{b}"))
        .collect();
    let csv = format!("t,a,b\n{}\n", lines.join("\n"));
    let options = ReadOptions::default();
    let loaded = sonarithm::read_bytes(csv.as_bytes(), Format::Csv, "live.csv", &options).unwrap();
    let table = loaded.bundle.primary().unwrap();
    let schema = table.schema().clone();
    let mut stream = StreamTable::new(TableId(1), "live", schema, Capacity::rows(100)).unwrap();
    for batch in table.batches() {
        stream.append(batch.clone()).unwrap();
    }
    let source = json!({ "kind": "stream", "transport": "websocket", "url": "ws://localhost:9" });
    let mut spec = spec(
        &source,
        tracks,
        &json!({ "detect": ["outliers", "extrema"] }),
    );
    spec["mode"] = json!("monitoring");
    spec["playback"] =
        json!({ "monitor": { "alarms": [{ "detector": "outliers", "salience": "high" }] } });
    Sonarithm::new()
        .compile_stream(
            &Spec::from_json_str(spec.to_string()).unwrap(),
            &Datasets::new(),
            &stream.snapshot(),
        )
        .unwrap()
}

fn without(compiled: &Compiled, tracks: &[&str]) -> Score {
    let excluded: BTreeSet<TrackId> = tracks.iter().map(|id| TrackId::new(*id)).collect();
    compiled.playback_score(&excluded)
}

fn track<'a>(score: &'a Score, id: &str) -> Option<&'a ScoreTrack> {
    score.tracks.iter().find(|track| track.id.as_str() == id)
}

fn events(score: &Score, id: &str) -> Vec<ScoreEvent> {
    track(score, id)
        .map(|track| track.events.clone())
        .unwrap_or_default()
}

fn earcons(score: &Score, kind: EarconKind) -> Vec<Earcon> {
    events(score, SOUNDSCAPE)
        .into_iter()
        .filter_map(|event| match event {
            ScoreEvent::Earcon(earcon) if earcon.kind == kind => Some(earcon),
            _ => None,
        })
        .collect()
}

#[test]
fn a11y_24_an_excluded_series_leaves_no_cue_and_no_caption() {
    for cue in ["earcon", "speech", "none"] {
        let analysis = json!({ "detect": ["outliers", "extrema"], "cue": cue });
        let both = compile(&["a", "b"], &analysis);
        let only_a = compile(&["a"], &analysis);
        let playing = without(&both, &["b"]);

        assert!(both.score().markers.len() > only_a.score().markers.len());
        assert_eq!(playing.markers, only_a.score().markers, "{cue}");
        assert_eq!(
            events(&playing, INSIGHTS),
            events(only_a.score(), INSIGHTS),
            "{cue}"
        );
        assert_eq!(
            sonarithm_export::cues::cues(&playing),
            sonarithm_export::cues::cues(only_a.score()),
            "{cue}: the captions"
        );
        assert_eq!(track(&playing, INSIGHTS).is_none(), cue == "none");

        // The rest is the compiled Score's own.
        assert_eq!(playing.header, both.score().header);
        assert_eq!(track(&playing, "a"), track(both.score(), "a"));
        assert!(track(&playing, "b").is_none());
        assert_eq!(playing.check(), Ok(()));

        let silent = without(&both, &["a", "b"]);
        assert_eq!(silent.markers, Vec::new());
        assert!(track(&silent, INSIGHTS).is_none(), "{cue}: no track left");
    }
}

/// With nothing excluded the copy is the Score, byte for byte. Excluding a series the Score
/// does not have builds the cues again from every marker, which must give the same bytes.
#[test]
fn rfc_0009_rebuilt_cues_are_the_compiled_ones() {
    let mut scores: Vec<Compiled> = ["earcon", "speech", "none"]
        .into_iter()
        .map(|cue| {
            compile(
                &["a", "b"],
                &json!({ "detect": ["outliers", "extrema"], "cue": cue }),
            )
        })
        .collect();
    scores.push(monitor(&["a", "b"]));
    for compiled in scores {
        let canonical = compiled.score().canonical_json().unwrap();
        for excluded in [&[][..], &["elsewhere"]] {
            let copy = without(&compiled, excluded);
            assert_eq!(copy.canonical_json().unwrap(), canonical, "{excluded:?}");
        }
    }
}

/// RFC-0009 §3 (5), SDR-35: without `b`, its `E-STREAM` earcons are silent and those of `a`
/// stay, at row 30 too, where both have a maximum. Its configured alarms still sound, and
/// their text names the series.
#[test]
fn sdr_35_an_excluded_series_keeps_only_its_configured_alarms() {
    let both = monitor(&["a", "b"]);
    let only_a = monitor(&["a"]);
    let playing = without(&both, &["b"]);

    let streams = earcons(&playing, EarconKind::Stream);
    assert_eq!(streams, earcons(only_a.score(), EarconKind::Stream));
    let at_30 = |earcons: &[Earcon]| {
        earcons
            .iter()
            .filter(|earcon| earcon.src.is_some_and(|src| src.row == 30))
            .count()
    };
    assert_eq!(at_30(&earcons(both.score(), EarconKind::Stream)), 2);
    assert_eq!(at_30(&streams), 1);

    let alarms = earcons(&playing, EarconKind::Alarm);
    assert_eq!(alarms, earcons(both.score(), EarconKind::Alarm));
    assert_eq!(alarms.len(), 5);
    let log = both.alarm_log();
    assert_eq!(log.len(), 5, "{log:?}");
    assert_eq!(
        log.iter()
            .filter(|line| line.ends_with("outlier, b"))
            .count(),
        3,
        "{log:?}"
    );
    assert_eq!(playing.check(), Ok(()));
}
