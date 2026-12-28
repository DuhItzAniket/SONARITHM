// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The perceptual lint (C05-T07, ADR-0032): each rule has a failing and a passing case,
//! named after the rule; levels and suppressions apply; the retired encoder codes stay
//! registered and point to their successors; and the lint pass leaves the Score as it was.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use serde_json::{Value, json};
use sonarithm_compiler::{Compiled, Compiler, Failure, Platform};
use sonarithm_core::codes::CodeStatus;
use sonarithm_core::diagnostic::Severity;
use sonarithm_core::engine::CancelToken;
use sonarithm_data::DataBundle;
use sonarithm_echometric::Echometric;
use sonarithm_numisona::Numisona;

fn compile_with(spec: &Value, lint: bool) -> Result<Compiled, Failure> {
    let platform = Platform::new();
    let numisona = Numisona::new();
    let echometric = Echometric;
    let mut engines: Vec<&dyn sonarithm_core::engine::Engine<DataBundle>> =
        vec![&platform, &numisona];
    if lint {
        engines.push(&echometric);
    }
    Compiler::new(&engines)
        .unwrap()
        .compile(&spec.to_string(), &CancelToken::new())
}

fn compile(spec: &Value) -> Compiled {
    compile_with(spec, true).unwrap_or_else(|failure| panic!("{failure:?}"))
}

fn codes(compiled: &Compiled) -> Vec<String> {
    compiled
        .diagnostics
        .iter()
        .map(|d| d.code.as_str().to_owned())
        .collect()
}

fn has(compiled: &Compiled, code: &str) -> bool {
    codes(compiled).iter().any(|c| c == code)
}

/// A spec over 40 inline rows (`t`, a smooth `y`, a categorical `kind` of `kinds` values)
/// with `channels` on one tone track, and `extra` merged at the top level.
fn spec(channels: &Value, kinds: usize, extra: &Value) -> Value {
    let rows: Vec<Value> = (0..40_u32)
        .map(|i| {
            json!({
                "t": i,
                "y": f64::from(i) * 0.5,
                "saw": if (i / 2) % 2 == 0 { 0.0 } else { 10.0 },
                "kind": format!("k{}", usize::try_from(i).unwrap() % kinds),
            })
        })
        .collect();
    let mut spec = json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "inline", "values": rows } },
        "substrate": { "time": { "field": "t", "pace": { "pointsPerSecond": 3 } } },
        "tracks": [{ "id": "a", "mark": "tone", "channels": channels }],
    });
    for (key, value) in extra.as_object().unwrap() {
        spec[key] = value.clone();
    }
    spec
}

fn plain(channels: &Value) -> Value {
    spec(channels, 2, &json!({}))
}

/// SDR-19 (DEFAULT): discrete tones faster than about 8 per second are linted.
#[test]
fn sdr_19_fast_tones_are_linted_and_a_calm_pace_is_not() {
    let pitch = json!({ "pitch": { "field": "y" } });
    let fast = spec(
        &pitch,
        2,
        &json!({ "substrate": { "time": { "field": "t", "pace": { "pointsPerSecond": 12 } } } }),
    );
    let linted = compile(&fast);
    let finding = linted
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "SNR-LINT-001")
        .unwrap();
    assert_eq!(finding.severity, Severity::Warning);
    assert!(finding.rules.iter().any(|r| r.as_str() == "SDR-19"));
    assert!(!has(&compile(&plain(&pitch)), "SNR-LINT-001"));
    // A glide is not a discrete mark: at the same fast pace it is not linted.
    let mut glide = fast.clone();
    glide["tracks"][0]["mark"] = json!("glide");
    assert!(!has(&compile(&glide), "SNR-LINT-001"));
}

/// SDR-21 (SHOULD): a pitch field that reverses more often than the studied stimuli is
/// linted, its reversals counted as NUMISONA counted them; a smooth one is not. With
/// `lint.experimental`, a zigzag inside `extrema`'s hysteresis band is not volatile (INFER).
#[test]
fn sdr_21_a_volatile_series_is_linted_and_a_smooth_one_is_not() {
    let volatile = compile(&plain(&json!({ "pitch": { "field": "saw" } })));
    let advice = volatile
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "SNR-LINT-002")
        .unwrap();
    assert_eq!(advice.severity, Severity::Info);
    assert!(advice.rules.iter().any(|r| r.as_str() == "SDR-21"));
    assert!(!has(
        &compile(&plain(&json!({ "pitch": { "field": "y" } }))),
        "SNR-LINT-002"
    ));
    // A small zigzag around a ramp: volatile by the default count, as NUMISONA reported it
    // (`SNR-ENG-012` before C05-T07); not with the experimental hysteresis.
    let rows: Vec<Value> = (0..20)
        .map(|i| json!({ "t": i, "y": f64::from(i) + if i % 2 == 0 { 0.8 } else { -0.8 } }))
        .collect();
    let zigzag = |experimental: bool| {
        json!({
            "specVersion": "0.4",
            "data": { "source": { "kind": "inline", "values": rows } },
            "substrate": { "time": { "field": "t" } },
            "tracks": [{ "id": "a", "mark": "tone", "channels": { "pitch": { "field": "y" } } }],
            "lint": { "experimental": experimental },
        })
    };
    let counted = compile(&zigzag(false));
    let advice = counted
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "SNR-LINT-002")
        .unwrap();
    assert!(advice.message.contains("18 times"), "{}", advice.message);
    assert!(!has(&compile(&zigzag(true)), "SNR-LINT-002"));
}

/// SDR-23 (MUST): loudness carrying a field is linted; constant loudness is not.
#[test]
fn sdr_23_loudness_carrying_data_is_linted() {
    let loud = compile(&plain(
        &json!({ "pitch": { "field": "y" }, "loudness": { "field": "y" } }),
    ));
    assert!(has(&loud, "SNR-LINT-003"));
    assert!(!has(
        &compile(&plain(&json!({ "pitch": { "field": "y" } }))),
        "SNR-LINT-003"
    ));
}

/// A11Y-14 (MUST): pan alone carrying a field is linted; a constant pan is not.
#[test]
fn a11y_14_pan_alone_is_linted() {
    let alone = compile(&plain(
        &json!({ "pitch": { "field": "y" }, "pan": { "field": "t" } }),
    ));
    assert!(has(&alone, "SNR-LINT-004"));
    let constant = compile(&plain(
        &json!({ "pitch": { "field": "y" }, "pan": { "value": 0.5 } }),
    ));
    assert!(!has(&constant, "SNR-LINT-004"));
}

/// A11Y-14 (issue #500, was AUDAXIS's `SNR-ENG-100`): a track along which only pan varies is
/// said to carry nothing in mono, once, in place of the finding about the field; a pitch or a
/// duration that varies too keeps the information.
#[test]
fn a11y_14_a_track_that_only_pans_is_linted_once() {
    let constant = json!({ "value": { "hz": 600 } });
    let only = compile(&plain(
        &json!({ "pitch": constant, "pan": { "field": "y" } }),
    ));
    let found: Vec<_> = only
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "SNR-LINT-004")
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].message.contains("only the stereo position"),
        "{}",
        found[0].message
    );
    assert_eq!(found[0].severity, Severity::Warning);
    let longer = compile(&plain(&json!({
        "pitch": constant, "pan": { "field": "y" }, "duration": { "field": "y" }
    })));
    assert!(!has(&longer, "SNR-LINT-004"));
}

/// A11Y-14 (issue #500, was `SNR-ENG-101`): timbre alone is linted; with pitch it is not.
#[test]
fn a11y_14_timbre_alone_is_linted() {
    let only = compile(&plain(
        &json!({ "pitch": { "value": { "hz": 600 } }, "timbre": { "field": "kind" } }),
    ));
    assert!(has(&only, "SNR-LINT-011"));
    let both = compile(&plain(
        &json!({ "pitch": { "field": "y" }, "timbre": { "field": "kind" } }),
    ));
    assert!(!has(&both, "SNR-LINT-011"));
}

/// A11Y-14, SDR-08 (issue #500, was `SNR-ENG-102`): data pitches outside 65 to 1480 Hz are
/// linted; a constant pitch out there is not data.
#[test]
fn a11y_14_sdr_08_pitch_extremes_are_linted() {
    let range = |low: u32, high: u32| {
        compile(&plain(
            &json!({ "pitch": { "field": "y", "range": { "hz": [low, high] } } }),
        ))
    };
    assert!(has(&range(400, 1760), "SNR-LINT-012"));
    assert!(!has(&range(400, 1400), "SNR-LINT-012"));
    let constant = compile(&plain(
        &json!({ "pitch": { "value": { "hz": 1760 } }, "duration": { "field": "y" } }),
    ));
    assert!(!has(&constant, "SNR-LINT-012"));
}

/// SDR-17 (issue #500, was `SNR-ENG-104`): a static reference tone is linted, a dynamic one
/// is not, and since the move the spec can suppress it.
#[test]
fn sdr_17_a_static_reference_is_linted() {
    let with = |reference: &Value, lint: &Value| {
        compile(&spec(
            &json!({ "pitch": { "field": "y" } }),
            2,
            &json!({ "context": { "reference": reference }, "lint": lint }),
        ))
    };
    let fixed = json!({ "kind": "static-value", "value": 3 });
    let linted = with(&fixed, &json!({}));
    let found = finding(&linted, "SNR-LINT-013").unwrap();
    assert_eq!(found.severity, Severity::Warning);
    assert!(found.rules.iter().any(|r| r.as_str() == "SDR-17"));
    let dynamic = with(&json!({ "kind": "dynamic-extreme" }), &json!({}));
    assert!(!has(&dynamic, "SNR-LINT-013"));
    let suppressed = with(
        &fixed,
        &json!({ "suppress": [{ "rule": "SDR-17", "reason": "0 is the lesson" }] }),
    );
    assert!(!has(&suppressed, "SNR-LINT-013") && has(&suppressed, "SNR-LINT-007"));
}

/// SDR-27 (SHOULD): pan repeating the pitch field is linted in Analysis mode only.
#[test]
fn sdr_27_pan_repeating_pitch_is_linted_in_analysis_mode() {
    let both = json!({ "pitch": { "field": "y" }, "pan": { "field": "y" } });
    let analysis = compile(&spec(&both, 2, &json!({ "mode": "analysis" })));
    assert!(has(&analysis, "SNR-LINT-005"));
    let presentation = compile(&spec(&both, 2, &json!({ "mode": "presentation" })));
    assert!(!has(&presentation, "SNR-LINT-005"));
}

/// A11Y-14 and SDR-25: more categories than timbres, so timbres repeat, is linted; a few
/// categories are not.
#[test]
fn a11y_14_repeating_timbres_are_linted() {
    let channels = json!({ "pitch": { "field": "y" }, "timbre": { "field": "kind" } });
    assert!(has(
        &compile(&spec(&channels, 9, &json!({}))),
        "SNR-LINT-006"
    ));
    assert!(!has(
        &compile(&spec(&channels, 3, &json!({}))),
        "SNR-LINT-006"
    ));
    // Counted over the rows the track plays: 9 categories in the data, but a filter that
    // keeps 3 of them is not reported (maint-decisions review).
    let mut filtered = spec(&channels, 9, &json!({}));
    filtered["tracks"][0]["filter"] = json!({ "expr": "t < 3" });
    assert!(!has(&compile(&filtered), "SNR-LINT-006"));
}

/// `count` tone tracks over ten rows, each on its own pitch range: `gap` cents apart, or all
/// on the same one for 0.
fn many(count: u32, gap: f64, lint: &Value) -> Value {
    let rows: Vec<Value> = (0..10_u32)
        .map(|i| json!({ "t": i, "y": f64::from(i) }))
        .collect();
    let tracks: Vec<Value> = (0..count)
        .map(|k| {
            // Two notes a semitone apart, then `gap` cents up for the next track.
            let low = 300.0 * sonarithm_core::math::pow(2.0, f64::from(k) * gap / 1200.0);
            json!({
                "id": format!("t{k}"),
                "mark": "tone",
                "channels": { "pitch": {
                    "field": "y",
                    "range": { "hz": [low, low * sonarithm_core::math::pow(2.0, 1.0 / 12.0)] },
                } },
            })
        })
        .collect();
    json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "inline", "values": rows } },
        "substrate": { "time": { "field": "t", "pace": { "pointsPerSecond": 3 } } },
        "tracks": tracks,
        "lint": lint,
    })
}

fn finding<'a>(
    compiled: &'a Compiled,
    code: &str,
) -> Option<&'a sonarithm_core::diagnostic::Diagnostic> {
    compiled
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == code)
}

/// SDR-26 (INFER): five series at once are linted, four are not; the message says that the
/// rule is experimental, and it is information.
#[test]
fn sdr_26_more_than_four_streams_at_once_are_linted() {
    let on = json!({ "experimental": true });
    let five = compile(&many(5, 400.0, &on));
    let crowd = finding(&five, "SNR-LINT-008").unwrap();
    assert_eq!(crowd.severity, Severity::Info);
    assert!(crowd.message.contains("5 data tracks"), "{}", crowd.message);
    assert!(crowd.message.contains("experimental"), "{}", crowd.message);
    assert!(crowd.rules.iter().any(|r| r.as_str() == "SDR-26"));
    assert!(finding(&compile(&many(4, 400.0, &on)), "SNR-LINT-008").is_none());
}

/// SDR-28 (INFER): tones in the same pitch range are linted, tones four semitones apart
/// (more than 1 ERB there) are not.
#[test]
fn sdr_28_tones_within_a_critical_band_are_linted() {
    let on = json!({ "experimental": true });
    let same = compile(&many(3, 0.0, &on));
    let close: Vec<_> = same
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "SNR-LINT-009")
        .collect();
    assert_eq!(close.len(), 2, "one for each later track: {close:?}");
    for d in &close {
        assert_eq!(d.severity, Severity::Info);
        assert!(d.message.contains("experimental"), "{}", d.message);
        assert!(d.message.contains("(100 %)"), "{}", d.message);
        assert!(d.rules.iter().any(|r| r.as_str() == "SDR-28"));
    }
    assert!(
        close[1].message.contains("`t0`") && close[1].message.contains("`t1`"),
        "{}",
        close[1].message
    );
    assert!(finding(&compile(&many(3, 400.0, &on)), "SNR-LINT-009").is_none());
    // One track alone is never too close to itself.
    assert!(finding(&compile(&many(1, 0.0, &on)), "SNR-LINT-009").is_none());
}

/// SDR-28 on glides: two lines that cross are close only around the crossing.
#[test]
fn sdr_28_crossing_glides_are_close_for_part_of_the_time() {
    let rows: Vec<Value> = (0..20_u32)
        .map(|i| json!({ "t": i, "up": i, "down": 19 - i }))
        .collect();
    let track =
        |id: &str| json!({ "id": id, "mark": "glide", "channels": { "pitch": { "field": id } } });
    let crossing = compile(&json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "inline", "values": rows } },
        "substrate": { "time": { "field": "t" } },
        "tracks": [track("up"), track("down")],
        "lint": { "rules": { "SDR-28": "warning" } },
    }));
    let found = finding(&crossing, "SNR-LINT-009").unwrap();
    assert_eq!(found.severity, Severity::Warning, "the spec's level");
    assert!(!found.message.contains("(100 %)"), "{}", found.message);
    assert!(
        !found.message.contains("first at 0.0 s"),
        "{}",
        found.message
    );
}

/// SDR-39 (INFER): a Score longer than 45 minutes is reported with its two figures; a
/// shorter one is not. The message says what the 45 minutes are and that nothing was
/// measured in the sound.
#[test]
fn sdr_39_a_long_session_is_reported_as_information() {
    // Ten rows: the last one sounds nine spacings after the first.
    let lasting = |minutes: f64| {
        let mut spec = many(2, 0.0, &json!({ "experimental": true }));
        spec["substrate"]["time"]["pace"] = json!({ "secondsPerUnit": minutes * 60.0 / 9.0 });
        spec["tracks"][0]["mark"] = json!("glide");
        spec["tracks"][1]["mark"] = json!("glide");
        spec
    };
    let long = compile(&lasting(50.0));
    let found = finding(&long, "SNR-LINT-010").unwrap();
    assert_eq!(found.severity, Severity::Info);
    for part in [
        "experimental",
        "not a measured limit",
        "not measured in the sound",
        "within 1 ERB of each other for 100 %",
        "brighter than 0.5 for 0 %",
    ] {
        assert!(found.message.contains(part), "{part}: {}", found.message);
    }
    assert!(found.rules.iter().any(|r| r.as_str() == "SDR-39"));
    assert!(finding(&compile(&lasting(30.0)), "SNR-LINT-010").is_none());
}

/// RFC-0004 §4, ADR-0032: the experimental rules are silent by default; the spec turns them
/// on together, or one by naming it, and a suppression for either track covers a pair.
#[test]
fn c05_t08_experimental_rules_run_only_when_asked_for() {
    let quiet = |compiled: &Compiled| {
        codes(compiled)
            .iter()
            .all(|c| !["SNR-LINT-007", "SNR-LINT-008", "SNR-LINT-009"].contains(&c.as_str()))
    };
    assert!(quiet(&compile(&many(5, 0.0, &json!({})))));
    assert!(quiet(&compile(&many(
        5,
        0.0,
        &json!({ "experimental": false })
    ))));
    let named = compile(&many(5, 0.0, &json!({ "rules": { "SDR-26": "info" } })));
    assert!(has(&named, "SNR-LINT-008") && !has(&named, "SNR-LINT-009"));
    let off = compile(&many(
        5,
        0.0,
        &json!({ "experimental": true, "rules": { "SDR-26": "off" } }),
    ));
    assert!(!has(&off, "SNR-LINT-008") && has(&off, "SNR-LINT-007"));
    let suppressed = compile(&many(
        2,
        0.0,
        &json!({ "experimental": true, "suppress": [
            { "rule": "SDR-28", "track": "t0", "reason": "a duet" } ] }),
    ));
    assert!(!has(&suppressed, "SNR-LINT-009"));
    let note = finding(&suppressed, "SNR-LINT-007").unwrap();
    assert!(note.message.contains("a duet"), "{}", note.message);
}

/// RFC-0004 §4: a rule's level comes from `lint.rules`; an off or suppressed rule is
/// reported once, as information (`SNR-LINT-007`), instead of its finding.
#[test]
fn c05_t07_levels_and_suppressions_apply() {
    let loud = json!({ "pitch": { "field": "y" }, "loudness": { "field": "y" } });
    let error = spec(
        &loud,
        2,
        &json!({ "lint": { "rules": { "SDR-23": "error" } } }),
    );
    let Err(Failure::Invalid(diagnostics)) = compile_with(&error, true) else {
        panic!("an error-level finding stops the compile");
    };
    assert!(
        diagnostics
            .iter()
            .any(|d| { d.code.as_str() == "SNR-LINT-003" && d.severity == Severity::Error })
    );
    let off = compile(&spec(
        &loud,
        2,
        &json!({ "lint": { "rules": { "SDR-23": "off" } } }),
    ));
    assert!(!has(&off, "SNR-LINT-003"));
    assert!(has(&off, "SNR-LINT-007"));
    let suppressed = compile(&spec(
        &loud,
        2,
        &json!({ "lint": { "suppress": [{ "rule": "SDR-23", "track": "a", "reason": "a demonstration" }] } }),
    ));
    assert!(!has(&suppressed, "SNR-LINT-003"));
    let note = suppressed
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "SNR-LINT-007")
        .unwrap();
    assert!(note.message.contains("a demonstration"), "{}", note.message);
}

/// ADR-0032: the moved encoder codes stay registered as retired, each pointing to its
/// successor, so a search for an old code finds the new one.
#[test]
fn c05_t07_retired_codes_stay_registered_and_point_to_their_successors() {
    let moved = [
        ("SNR-ENG-012", "SNR-LINT-002"),
        ("SNR-ENG-049", "SNR-LINT-001"),
        ("SNR-ENG-051", "SNR-LINT-003"),
        ("SNR-ENG-052", "SNR-LINT-004"),
        ("SNR-ENG-053", "SNR-LINT-005"),
        ("SNR-ENG-054", "SNR-LINT-006"),
    ];
    for (old, new) in moved {
        let info = sonarithm_numisona::codes::CODES
            .codes
            .iter()
            .find(|c| c.code == old)
            .unwrap_or_else(|| panic!("{old} is still registered"));
        assert_eq!(info.status, CodeStatus::Retired, "{old}");
        assert!(info.help.contains(new), "{old}: {}", info.help);
    }
    // SDR-14's flagged concept stays with NUMISONA (ADR-0032 amendment).
    let flagged = sonarithm_numisona::codes::CODES
        .codes
        .iter()
        .find(|c| c.code == "SNR-ENG-021")
        .unwrap();
    assert_eq!(flagged.status, CodeStatus::Active);
}

/// ADR-0032: the lint pass reads the compile and records nothing, so a Score is the same,
/// byte for byte, with or without it.
#[test]
fn c05_t07_the_lint_pass_leaves_the_score_unchanged() {
    let busy = spec(
        &json!({ "pitch": { "field": "saw" }, "loudness": { "field": "y" }, "pan": { "field": "t" } }),
        2,
        &json!({ "substrate": { "time": { "field": "t", "pace": { "pointsPerSecond": 12 } } } }),
    );
    let with = compile_with(&busy, true).unwrap();
    let without = compile_with(&busy, false).unwrap();
    assert_eq!(
        with.score.canonical_hash().unwrap(),
        without.score.canonical_hash().unwrap()
    );
    assert!(has(&with, "SNR-LINT-001") && !has(&without, "SNR-LINT-001"));
}
