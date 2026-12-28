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

/// ADR-0014 amendment (2026-12-26): a spec from text has no folder, so its relative
/// `SoundFont` is not read. The compile succeeds and lists it; no render plays the mallet
/// in its place: a file, its stems and the in-memory WAV all fail with `SNR-RENDER-002`,
/// naming the instrument and the path as the spec writes it, and write nothing.
#[test]
fn a_text_spec_without_a_folder_refuses_to_render_its_soundfont() {
    let dir = project("no-folder");
    let snr = Sonarithm::new();
    let compiled = snr.compile(&Spec::from_json_str(SPEC).unwrap()).unwrap();
    assert_eq!(prepare_instruments(&compiled).unwrap().unresolved, ["sine"]);
    let out = dir.join("out.wav");
    let plain = RenderOptions::default();
    let stems = RenderOptions::default().with_stems();
    let errors = [
        snr.render_to_file(&compiled, &out, &plain).err(),
        snr.render_to_file(&compiled, &out, &stems).err(),
        snr.render_wav(&compiled, &plain).err(),
    ];
    for error in errors {
        let error = error.unwrap_or_else(|| panic!("an unread SoundFont must not render"));
        let text = error.to_string();
        assert!(text.contains("`sine`"), "{text}");
        assert!(text.contains("`sounds/sine.sf2`"), "{text}");
        let diagnostics = error.diagnostics();
        assert_eq!(diagnostics.len(), 1);
        for diagnostic in &diagnostics {
            assert_eq!(diagnostic.code.as_str(), "SNR-RENDER-002");
            assert_eq!(
                diagnostic.location.as_ref().map(ToString::to_string),
                Some("/instruments/sine".to_owned())
            );
        }
    }
    let written: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .filter(|name| name.to_string_lossy().starts_with("out"))
        .collect();
    assert!(written.is_empty(), "nothing is written: {written:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The same text with a base folder plays the `SoundFont`, byte for byte as the spec file
/// does. A render folder in the options works too.
#[test]
fn a_text_spec_with_a_base_folder_renders_as_the_file_does() {
    let dir = project("base-folder");
    let snr = Sonarithm::new();
    let plain = RenderOptions::default();
    let file = snr
        .compile(&Spec::from_file(dir.join("song.spec.json")).unwrap())
        .unwrap();
    let expected = snr.render_wav(&file, &plain).unwrap();
    let text = Spec::from_json_str(SPEC).unwrap();
    let based = snr.compile(&text.clone().with_base_dir(&dir)).unwrap();
    // Compared first, so a failure does not print two whole WAV files.
    let same = snr.render_wav(&based, &plain).unwrap() == expected;
    assert!(same, "the based spec renders as the file does");
    let bare = snr.compile(&text).unwrap();
    let options = RenderOptions::default().with_instrument_dir(&dir);
    let same = snr.render_wav(&bare, &options).unwrap() == expected;
    assert!(same, "the bare spec renders as the file does");
    let _ = std::fs::remove_dir_all(dir);
}

/// P8: a path that starts at a root is not absolute to Windows, so it can be unresolved
/// there; the message then names the file alone. Where it is absolute, it is read, and its
/// error names the file alone too.
#[test]
fn a_rooted_path_is_never_shown_in_the_error() {
    let snr = Sonarithm::new();
    for path in ["/home/someone/sine.sf2", "~/someone/sine.sf2"] {
        let spec = Spec::from_json_str(SPEC.replace("sounds/sine.sf2", path)).unwrap();
        let compiled = snr.compile(&spec).unwrap();
        let Err(error) = snr.render_wav(&compiled, &RenderOptions::default()) else {
            panic!("{path} must not render");
        };
        let text = error.to_string();
        assert!(text.contains("`sine.sf2`"), "{text}");
        assert!(!text.contains("someone"), "{text}");
    }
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

/// C04-T11, SDR-29: a file, its stems and the in-memory WAV hold a `SoundFont` track's
/// glides, played by the `SoundFont` and with nothing to warn about.
#[test]
fn sdr_29_glides_on_a_soundfont_render() {
    let dir = project("glides");
    let snr = Sonarithm::new();
    let glide = SPEC.replace(r#""mark": "tone""#, r#""mark": "glide""#);
    let spec = Spec::from_json_str(&glide).unwrap().with_base_dir(&dir);
    let compiled = snr.compile(&spec).unwrap();
    assert!(
        !compiled
            .diagnostics()
            .iter()
            .any(|d| d.code.as_str().starts_with("SNR-ENG-52")),
        "{:?}",
        compiled.diagnostics()
    );
    let stems = RenderOptions::default().with_stems();
    let rendered = snr
        .render_to_file(&compiled, dir.join("out.wav"), &stems)
        .unwrap();
    assert!(
        rendered.diagnostics.is_empty(),
        "{:?}",
        rendered.diagnostics
    );
    assert_ne!(rendered.stems.len(), 0);
    assert_eq!(rendered.manifest.instruments.len(), 1);
    let (bytes, _) = snr
        .render_wav(&compiled, &RenderOptions::default())
        .unwrap();
    assert_eq!(bytes, std::fs::read(&rendered.audio).unwrap());
    // The mallet would sound different.
    let without = glide.replace(r#""instrument": "sine", "#, "");
    assert_ne!(without, glide);
    let mallet = Spec::from_json_str(without).unwrap().with_base_dir(&dir);
    let (other, _) = snr
        .render_wav(&snr.compile(&mallet).unwrap(), &RenderOptions::default())
        .unwrap();
    assert_ne!(bytes, other);
    let _ = std::fs::remove_dir_all(dir);
}

/// C04-T11: glides on a `SoundFont` that fades out by itself render, and the render says that
/// the rest of a long one can be silent (`SNR-ENG-525`). Notes on it do not warn.
#[test]
fn c04_t11_a_render_warns_when_a_glide_can_fade_out() {
    let dir = project("fading");
    std::fs::write(
        dir.join("sounds/sine.sf2"),
        sonarithm_axonote::sf2::sine_sf2_with(48_000, 440.0, 11, &[]),
    )
    .unwrap();
    let snr = Sonarithm::new();
    for (mark, warnings) in [("glide", 1), ("tone", 0)] {
        let text = SPEC.replace(r#""mark": "tone""#, &format!(r#""mark": "{mark}""#));
        let spec = Spec::from_json_str(text).unwrap().with_base_dir(&dir);
        let compiled = snr.compile(&spec).unwrap();
        let prepared = prepare_instruments(&compiled).unwrap();
        assert_eq!(prepared.diagnostics.iter().count(), warnings, "{mark}");
        let rendered = snr
            .render_to_file(&compiled, dir.join("out.wav"), &RenderOptions::default())
            .unwrap();
        let found: Vec<&sonarithm::Diagnostic> = rendered.diagnostics.iter().collect();
        assert_eq!(found.len(), warnings, "{mark}: {found:?}");
        for warning in found {
            assert_eq!(warning.code.as_str(), "SNR-ENG-525");
            assert!(!warning.is_error());
            assert!(warning.message.contains("`v`"), "{}", warning.message);
            assert!(warning.message.contains("`sine`"), "{}", warning.message);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}
