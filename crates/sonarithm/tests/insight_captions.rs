// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The `WebVTT` captions of ECHOMETRIC's insights through the facade (RFC-0009 §3 amendment
//! 2026-12-26; A11Y-24): every insight is captioned exactly once, whatever `analysis.cue`
//! says. The compiler, ECHOMETRIC and the exporter share no code for this, so this test
//! holds the spoken text and the captions together.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use serde_json::json;
use sonarithm::{Compiled, Sonarithm, Spec};

/// 40 rows at 20 points per second, level but for a spike up at row 20 and one down at
/// row 21: their insights are 50 ms apart, so their cues merge (150 ms).
fn compiled(cue: &str) -> Compiled {
    let rows: Vec<serde_json::Value> = (0..40_u32)
        .map(|t| {
            let y = match t {
                20 => 100.0,
                21 => -100.0,
                _ => f64::from(t % 3) * 0.1,
            };
            json!({ "t": t, "y": y })
        })
        .collect();
    let spec = json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "inline", "values": rows } },
        "substrate": { "time": { "field": "t", "pace": { "pointsPerSecond": 20 } } },
        "tracks": [
            { "id": "y", "mark": "tone", "channels": { "pitch": { "field": "y" } } }
        ],
        "analysis": { "detect": ["extrema", "outliers"], "cue": cue }
    });
    Sonarithm::new()
        .compile(&Spec::from_json_str(spec.to_string()).unwrap())
        .unwrap_or_else(|err| panic!("{cue}: {err}"))
}

/// The insight names the captions say, sorted: one per line, or several in a merged cue.
fn captioned(compiled: &Compiled) -> Vec<String> {
    let mut names: Vec<String> = sonarithm_export::cues::cues(compiled.score())
        .iter()
        .flat_map(|cue| cue.text.lines())
        .flat_map(|line| line.split(", "))
        .map(str::to_owned)
        .collect();
    names.sort();
    names
}

#[test]
fn a11y_24_every_insight_is_captioned_once_for_every_cue_value() {
    for cue in ["earcon", "speech", "none"] {
        let compiled = compiled(cue);
        let mut labels: Vec<String> = compiled
            .score()
            .markers
            .iter()
            .map(|marker| marker.label.clone())
            .collect();
        labels.sort();
        assert!(labels.len() > 1, "{cue}: {labels:?}");
        assert_eq!(captioned(&compiled), labels, "{cue}");
    }
}

#[test]
fn a11y_24_a_merged_spoken_cue_is_one_caption() {
    let compiled = compiled("speech");
    let captions = sonarithm_export::cues::cues(compiled.score());
    let merged = captions
        .iter()
        .find(|cue| cue.text.contains(", "))
        .unwrap_or_else(|| panic!("a merged cue: {captions:?}"));
    assert_eq!(merged.text.lines().count(), 1, "{merged:?}");
}
