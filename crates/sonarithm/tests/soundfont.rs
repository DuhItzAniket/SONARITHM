// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! C04-T04 end to end (FR-071, SDR-10, ADR-0013): a spec's `SoundFont` instrument, read
//! relative to the spec and prepared by the host, plays through the render graph; render
//! block sizes 256, 64 and 1024 give identical audio; the manifest lists the file with its
//! hash (version 5). The `SoundFont` is a looped sine written by the test (OD-22).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::path::PathBuf;

use sonarithm::{RenderOptions, Sonarithm, Spec, prepare_instruments};
use sonarithm_render::{OfflineRender, PlanConfig, RenderPlan};

const SPEC: &str = r#"{
    "specVersion": "0.2",
    "mode": "presentation",
    "data": { "source": { "kind": "inline", "values": [
        { "t": 0, "v": 1.0 }, { "t": 1, "v": 2.0 }, { "t": 2, "v": 1.5 }, { "t": 3, "v": 3.0 }
    ] } },
    "substrate": { "time": { "field": "t" } },
    "instruments": { "sine": { "kind": "soundfont", "path": "sounds/sine.sf2" } },
    "tracks": [
        { "id": "v", "mark": "tone", "instrument": "sine", "channels": { "pitch": { "field": "v" } } }
    ]
}"#;

/// A directory with the spec and its `SoundFont`.
fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sonarithm-sf2-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sounds")).unwrap();
    std::fs::write(
        dir.join("sounds/sine.sf2"),
        sonarithm_axonote::sf2::sine_sf2(48_000, 440.0, 11),
    )
    .unwrap();
    std::fs::write(dir.join("song.spec.json"), SPEC).unwrap();
    dir
}

/// The coordinator's block-size condition: the same audio at render blocks 256, 64 and
/// 1024, through a real rustysynth voice in the graph; and it sounds.
#[test]
fn c04_t04_soundfont_audio_is_the_same_at_every_block_size() {
    let dir = project("blocks");
    let spec = Spec::from_file(dir.join("song.spec.json")).unwrap();
    let compiled = Sonarithm::new().compile(&spec).unwrap();
    assert_eq!(compiled.instruments().len(), 1);
    assert!(compiled.summary().engines.contains_key("axonote"));
    let prepared = prepare_instruments(&compiled).unwrap();
    let config =
        PlanConfig::new(sonarithm_core::SampleRate::HZ_48000).with_instruments(prepared.table);
    let plan = RenderPlan::build(compiled.score(), &config).unwrap();
    assert!(plan.diagnostics.is_empty(), "{:?}", plan.diagnostics);
    let reference = OfflineRender::new(plan.plan.clone(), 256).render_all();
    assert!(
        reference.iter().any(|s| s.abs() > 0.01),
        "the SoundFont sounds"
    );
    for block in [64, 1_024] {
        assert!(
            OfflineRender::new(plan.plan.clone(), block).render_all() == reference,
            "block {block}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// ADR-0013 amendment (2026-12-07): the manifest lists the instrument file with its
/// relative path and SHA-256 (version 5); the Score does not depend on the synth.
#[test]
fn c04_t04_the_manifest_lists_the_soundfont() {
    let dir = project("manifest");
    let spec = Spec::from_file(dir.join("song.spec.json")).unwrap();
    let snr = Sonarithm::new();
    let compiled = snr.compile(&spec).unwrap();
    let rendered = snr
        .render_to_file(&compiled, dir.join("song.wav"), &RenderOptions::default())
        .unwrap();
    let manifest = &rendered.manifest;
    assert_eq!(manifest.manifest_version, 5);
    assert_eq!(manifest.instruments.len(), 1);
    assert_eq!(manifest.instruments[0].name, "sine");
    assert_eq!(manifest.instruments[0].file, "sounds/sine.sf2");
    let bytes = std::fs::read(dir.join("sounds/sine.sf2")).unwrap();
    assert_eq!(
        manifest.instruments[0].sha256,
        format!("sha256:{}", sonarithm_core::Sha256Digest::of(&bytes))
    );
    // The Score hash is the same as the compile's: rendering never feeds back.
    assert_eq!(
        manifest.score.hash,
        format!("sha256:{}", compiled.score().canonical_hash().unwrap())
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A missing file is a render error naming the instrument, before any audio.
#[test]
fn a_missing_soundfont_is_an_error_before_audio() {
    let dir = project("missing");
    std::fs::remove_file(dir.join("sounds/sine.sf2")).unwrap();
    let spec = Spec::from_file(dir.join("song.spec.json")).unwrap();
    let compiled = Sonarithm::new().compile(&spec).unwrap();
    let Err(error) = prepare_instruments(&compiled) else {
        panic!("a missing file must fail");
    };
    assert!(error.to_string().contains("`sine`"), "{error}");
    let _ = std::fs::remove_dir_all(dir);
}
