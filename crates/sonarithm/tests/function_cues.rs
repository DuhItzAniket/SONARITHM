// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The golden case `function-cues` (C03-T04, RFC-0007 §2, A11Y-28): one function whose glide
//! carries every earcon that a function can have, compiled as the app and the command line
//! compile it. `cargo xtask golden` renders the Score that this test keeps current.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::path::Path;

use serde_json::json;
use sonarithm::score::{EarconKind, EngineVersion, ScoreEvent};
use sonarithm::{Compiled, Sonarithm, Spec, TrackRole};
use sonarithm_core::SampleRate;
use sonarithm_render::{OfflineRender, PlanConfig, RenderPlan};

/// The function, with one second of sound for each unit of x. The sine gives the zeros and
/// extrema, the fraction a pole at 5.5, and the root ends the function at 7.
const EXPR: &str = "2*sin(x) + sqrt(7 - x)/10 + 0.02/(x - 5.5)";

/// The window of the off-screen cues. Such a cue sounds at the first sampled row outside it,
/// so its edges are chosen to be crossed just before a row (at 0.796 and 4.199; the rows are
/// 0.2 apart).
const WINDOW: [f64; 2] = [-1.59, 1.67];

/// What must sound, and when. The x of each feature was computed apart from CURVASONA, by
/// bisection of the function and its differences.
const CUES: [(f64, EarconKind); 10] = [
    (0.8, EarconKind::Offscreen),
    // The maximum.
    (1.5594, EarconKind::Landmark),
    // An inflection, merged with the zero 0.09 s after it, which has the higher priority.
    (3.1448, EarconKind::Zero),
    (4.2, EarconKind::Offscreen),
    // The minimum.
    (4.7467, EarconKind::Landmark),
    // An inflection.
    (5.2157, EarconKind::Landmark),
    // A maximum, merged with the pole 0.13 s after it.
    (5.37, EarconKind::Asymptote),
    // A minimum.
    (5.6145, EarconKind::Landmark),
    // A zero, merged with the inflection 0.08 s after it.
    (6.2254, EarconKind::Zero),
    (7.0, EarconKind::Undefined),
];

fn compiled() -> Compiled {
    let spec = Spec::from_value(&json!({
        "specVersion": "0.4",
        "data": {
            "source": { "kind": "function", "expr": EXPR, "domain": [0, 8], "samples": 41 }
        },
        "substrate": { "time": { "field": "x", "pace": { "secondsPerUnit": 1 } } },
        "tracks": [{
            "id": "f",
            "mark": "glide",
            "channels": { "pitch": { "field": "y", "scale": { "domain": WINDOW } } }
        }],
        "analysis": { "detect": ["critical-points"], "cue": "earcon" }
    }));
    Sonarithm::new()
        .compile(&spec)
        .unwrap_or_else(|e| panic!("{e}\n{:#?}", e.diagnostics()))
}

/// A11Y-28: each feature has its earcon, of the right kind and at the time its x plays. The
/// Score is the golden one; engine versions are written as `*`. Set `UPDATE_GOLDEN_SCORE=1`
/// to rewrite it, then update the reference.
#[test]
fn a11y_28_the_golden_score_of_function_cues_is_current() {
    let mut score = compiled().score().clone();
    let found: Vec<(f64, EarconKind)> = score
        .tracks
        .iter()
        .flat_map(|track| &track.events)
        .filter_map(|event| match event {
            ScoreEvent::Earcon(earcon) => Some((earcon.t.0, earcon.kind)),
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), CUES.len(), "{found:#?}");
    for ((t, kind), (at, expected)) in found.iter().zip(CUES) {
        assert_eq!(*kind, expected, "at {t} s: {found:#?}");
        assert!((t - at).abs() < 1e-3, "{kind:?} at {t} s, not {at} s");
    }

    for version in score.header.engines.values_mut() {
        *version = EngineVersion("*".to_owned());
    }
    let text = serde_json::to_string_pretty(&score).unwrap() + "\n";
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/function-cues");
    let path = dir.join("score.json");
    if std::env::var_os("UPDATE_GOLDEN_SCORE").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, &text).unwrap();
    }
    let stored = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert!(
        stored == text,
        "tests/golden/function-cues/score.json is stale; run with UPDATE_GOLDEN_SCORE=1, then `cargo xtask golden --update`"
    );
}

/// The harness compares averages over whole seconds, which a cue 0.1 s late or a missing
/// `E-ZERO` under the glide hardly changes. So here the cues are rendered without the glide:
/// a sound starts at the time of each cue, out of silence, and nothing else sounds.
#[test]
fn a11y_28_each_function_cue_is_heard_at_its_time() {
    let mut score = compiled().score().clone();
    for track in &mut score.tracks {
        if track.role == TrackRole::Data {
            track.events.clear();
        }
    }
    let plan = RenderPlan::build(&score, &PlanConfig::new(SampleRate::HZ_48000))
        .unwrap()
        .plan;
    let sound = OfflineRender::new(plan, 256).render_all();
    let loud: Vec<bool> = sound
        .chunks(2)
        .map(|frame| frame.iter().any(|s| s.abs() > 1e-6))
        .collect();
    // A start is sound after 3 ms of silence.
    let mut starts = Vec::new();
    let mut quiet = 144;
    for (frame, loud) in (0_u32..).zip(loud) {
        if loud && quiet >= 144 {
            starts.push(f64::from(frame) / 48_000.0);
        }
        quiet = if loud { 0 } else { quiet + 1 };
    }
    // `E-OFFSCREEN` is two taps, the second 55 ms after the first.
    let mut expected = Vec::new();
    for (at, kind) in CUES {
        expected.push((at, kind));
        if kind == EarconKind::Offscreen {
            expected.push((at + 0.055, kind));
        }
    }
    assert_eq!(starts.len(), expected.len(), "{starts:?}");
    for (start, (at, kind)) in starts.iter().zip(expected) {
        assert!(
            (start - at).abs() < 2e-3,
            "{kind:?} at {start} s, not {at} s"
        );
    }
}
