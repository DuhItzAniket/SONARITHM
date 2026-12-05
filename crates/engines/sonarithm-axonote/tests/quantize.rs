// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! AXONOTE's Quantize shaper in a compile (C04-T02, RFC-0004 §7, SDR-10): a Presentation
//! spec's data pitches move to the scale and the loss is reported in cents; in any other
//! mode quantization never runs, whatever the spec says.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::fmt::Write as _;

use proptest::prelude::*;
use serde_json::{Value, json};
use sonarithm_axonote::Axonote;
use sonarithm_compiler::{Compiled, Compiler, Failure, Platform};
use sonarithm_core::engine::CancelToken;
use sonarithm_core::score::review::ReviewOptions;
use sonarithm_core::score::{EngineVersion, Score, ScoreEvent, ShaperStage};
use sonarithm_data::DataBundle;
use sonarithm_numisona::Numisona;

/// A v0.2 Presentation spec: eight rising values as tones, quantized to `quantize`.
fn presentation(quantize: &Value) -> Value {
    let rows: Vec<Value> = [3.0, 3.4, 4.1, 4.6, 5.2, 6.9, 7.3, 9.0]
        .iter()
        .zip(0_u32..)
        .map(|(v, t)| json!({ "t": t, "v": v }))
        .collect();
    json!({
        "specVersion": "0.2",
        "mode": "presentation",
        "data": { "source": { "kind": "inline", "values": rows } },
        "substrate": { "time": { "field": "t" } },
        "tracks": [
            { "id": "v", "mark": "tone", "channels": { "pitch": { "field": "v" } } }
        ],
        "music": { "quantize": quantize }
    })
}

fn compile(spec: &Value, with_axonote: bool) -> Result<Compiled, Failure> {
    let platform = Platform::new();
    let numisona = Numisona::new();
    let axonote = Axonote::for_spec(spec);
    let compiler: Compiler<DataBundle> = if with_axonote {
        Compiler::new(&[&platform, &numisona, &axonote]).unwrap()
    } else {
        Compiler::new(&[&platform, &numisona]).unwrap()
    };
    compiler.compile(&spec.to_string(), &CancelToken::new())
}

fn release_independent(score: &Score) -> Score {
    let mut score = score.clone();
    for version in score.header.engines.values_mut() {
        *version = EngineVersion("*".to_owned());
    }
    score
}

/// Every pitch of every event, in order.
fn pitches(score: &Score) -> Vec<f64> {
    score
        .tracks
        .iter()
        .flat_map(|track| &track.events)
        .flat_map(|event| match event {
            ScoreEvent::Note(note) => vec![note.pitch.0],
            ScoreEvent::Glide(glide) => glide.curve.iter().map(|point| point.pitch.0).collect(),
            _ => Vec::new(),
        })
        .collect()
}

fn codes(compiled: &Compiled) -> Vec<String> {
    compiled
        .diagnostics
        .iter()
        .map(|d| d.code.as_str().to_owned())
        .collect()
}

#[test]
fn rfc_0004_presentation_score_snapshot() {
    let compiled = compile(
        &presentation(&json!({ "scale": "C major pentatonic" })),
        true,
    )
    .unwrap_or_else(|failure| panic!("{failure:?}"));
    let mut text = release_independent(&compiled.score).review_json(&ReviewOptions::default());
    text.push_str("\nAXONOTE diagnostics:\n");
    for diagnostic in &compiled.diagnostics {
        if diagnostic.code.as_str().starts_with("SNR-ENG-5") {
            let _ = writeln!(
                text,
                "- {}: {}",
                diagnostic.code.as_str(),
                diagnostic.message
            );
        }
    }
    insta::assert_snapshot!(text);
}

#[test]
fn sdr_10_presentation_quantizes_and_records_the_stage() {
    let spec = presentation(&json!({ "scale": "C major pentatonic" }));
    let quantized = compile(&spec, true).unwrap_or_else(|f| panic!("{f:?}"));
    let plain = compile(&spec, false).unwrap_or_else(|f| panic!("{f:?}"));
    assert!(
        quantized
            .score
            .header
            .shapers
            .contains(&ShaperStage::Quantize)
    );
    assert!(
        quantized
            .score
            .header
            .engines
            .contains_key(&sonarithm_axonote::ENGINE)
    );
    assert!(!plain.score.header.shapers.contains(&ShaperStage::Quantize));
    assert_ne!(pitches(&quantized.score), pitches(&plain.score));
    assert!(codes(&quantized).contains(&"SNR-ENG-501".to_owned()));
}

#[test]
fn sdr_10_analysis_spec_with_music_is_refused() {
    let mut spec = presentation(&json!({ "scale": "C major" }));
    spec["mode"] = json!("analysis");
    let Err(Failure::Invalid(diagnostics)) = compile(&spec, true) else {
        panic!("music in Analysis mode must be refused");
    };
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code.as_str() == "SNR-SPEC-040")
    );
}

/// An unknown scale is refused by validation in every spec version, before AXONOTE runs;
/// the shaper's own `SNR-ENG-503` is only a backstop (unit-tested in `quantize::tests`).
#[test]
fn an_unknown_scale_is_refused_in_every_spec_version() {
    for version in ["0.1", "0.2"] {
        let mut spec = presentation(&json!({ "scale": "C ionian" }));
        spec["specVersion"] = json!(version);
        let Err(Failure::Invalid(diagnostics)) = compile(&spec, true) else {
            panic!("an unreadable scale must fail in {version}");
        };
        assert!(
            diagnostics
                .iter()
                .any(|d| d.code.as_str() == "SNR-SPEC-043"),
            "{version}: {diagnostics:?}"
        );
    }
}

#[test]
fn a_spec_without_music_registers_nothing() {
    let spec = presentation(&json!({ "scale": "C major" }));
    let mut without = spec.clone();
    without.as_object_mut().unwrap().remove("music");
    assert!(sonarithm_axonote::is_used_by(&spec));
    assert!(!sonarithm_axonote::is_used_by(&without));
    let with = compile(&without, true).unwrap_or_else(|f| panic!("{f:?}"));
    let plain = compile(&without, false).unwrap_or_else(|f| panic!("{f:?}"));
    // Same Score, same hash: AXONOTE adds no header entry to a spec it does not touch.
    assert_eq!(with.score, plain.score);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// C04's exit criterion (SDR-10): over generated specs in every mode, with a
    /// `music.quantize` section added to each and AXONOTE registered, quantization runs
    /// only in Presentation. Outside it the compile is refused (`SNR-SPEC-040`) or, without
    /// `music`, gives the same Score as a compile without AXONOTE.
    #[test]
    fn sdr_10_quantization_never_runs_in_analysis_mode(
        spec in sonarithm_spec::testing::valid_spec_json(),
        mode in prop::sample::select(vec!["analysis", "monitoring", "presentation"]),
        scale in prop::sample::select(vec!["C major", "D minor pentatonic", "Eb blues", "F# whole tone"]),
    ) {
        let mut spec = spec;
        spec["mode"] = json!(mode);
        spec["specVersion"] = json!("0.2");
        spec["music"] = json!({ "quantize": { "scale": scale } });
        let presentation = mode == "presentation";
        match compile(&spec, true) {
            Ok(compiled) => {
                prop_assert!(presentation, "music outside Presentation must not compile");
                prop_assert!(compiled.score.check().is_ok());
                prop_assert!(compiled.score.header.shapers.contains(&ShaperStage::Quantize));
            }
            Err(Failure::Invalid(diagnostics)) => {
                if !presentation {
                    prop_assert!(diagnostics.iter().any(|d| d.code.as_str() == "SNR-SPEC-040"));
                }
                prop_assert!(!diagnostics.iter().any(|d| d.code.as_str() == "SNR-ENG-500"));
            }
            Err(other) => prop_assert!(false, "unexpected failure: {other:?}"),
        }
        // Without `music`, AXONOTE registered with a scale changes nothing outside
        // Presentation: the compiler skips the stage and invariant 5 holds.
        if !presentation {
            spec.as_object_mut().unwrap().remove("music");
            let platform = Platform::new();
            let numisona = Numisona::new();
            let scale = sonarithm_axonote::Scale::from_spec(&json!(scale), None).unwrap();
            let axonote = Axonote::with_scale(scale);
            let with: Compiler<DataBundle> = Compiler::new(&[&platform, &numisona, &axonote]).unwrap();
            let without: Compiler<DataBundle> = Compiler::new(&[&platform, &numisona]).unwrap();
            let text = spec.to_string();
            match (with.compile(&text, &CancelToken::new()), without.compile(&text, &CancelToken::new())) {
                (Ok(with), Ok(without)) => {
                    prop_assert!(!with.score.header.shapers.contains(&ShaperStage::Quantize));
                    prop_assert_eq!(pitches(&with.score), pitches(&without.score));
                    prop_assert!(with.score.check().is_ok());
                }
                (Err(_), Err(_)) => {}
                (with, without) => prop_assert!(false, "AXONOTE changed the outcome: {:?} vs {:?}", with.is_ok(), without.is_ok()),
            }
        }
    }
}
