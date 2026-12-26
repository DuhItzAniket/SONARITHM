// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! C04-T03 (FR-071, SDR-29, SDR-38): the instrument library end to end. AXONOTE's catalogue
//! and the render engine's presets agree; the spec's `instruments` key round-trips; track
//! instruments reach the Score by name; the default stays the mallet.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use sonarithm::{Sonarithm, Spec};
use sonarithm_axonote::instruments::{DEFAULT, PRESETS};
use sonarithm_render::Instrument;

/// A v0.2 spec with a `SoundFont` entry in `instruments` and tracks naming built-in
/// presets, the `SoundFont` and nothing.
const SPEC: &str = r#"{
    "specVersion": "0.2",
    "mode": "presentation",
    "data": { "source": { "kind": "inline", "values": [
        { "t": 0, "v": 1.0 }, { "t": 1, "v": 2.0 }, { "t": 2, "v": 1.5 }
    ] } },
    "substrate": { "time": { "field": "t" } },
    "instruments": { "piano": { "kind": "soundfont", "path": "sounds/piano.sf2" } },
    "tracks": [
        { "id": "plain", "mark": "tone", "channels": { "pitch": { "field": "v" } } },
        { "id": "reed", "mark": "tone", "instrument": "clarinet-like", "channels": { "pitch": { "field": "v" } } },
        { "id": "pad", "mark": "tone", "instrument": "soft-pad", "channels": { "pitch": { "field": "v" } } },
        { "id": "blv", "mark": "tone", "instrument": "square", "channels": { "pitch": { "field": "v" } } },
        { "id": "font", "mark": "tone", "instrument": "piano", "channels": { "pitch": { "field": "v" } } }
    ]
}"#;

/// AXONOTE's catalogue names exactly the render engine's presets, and agrees on the
/// default (the facade is the one crate that sees both).
#[test]
fn sdr_29_the_catalogue_and_the_renderer_agree() {
    let mut catalogue: Vec<&str> = PRESETS.iter().map(|preset| preset.name).collect();
    let mut rendered: Vec<&str> = Instrument::ALL.iter().map(|i| i.name()).collect();
    catalogue.sort_unstable();
    rendered.sort_unstable();
    assert_eq!(catalogue, rendered);
    assert_eq!(Instrument::default().name(), DEFAULT);
}

/// RFC-0004 (`instruments`): the key round-trips. The canonical form with defaults reads
/// back to the same canonical form and hash, and the `SoundFont` entry gains its default
/// bank and program.
#[test]
fn the_instruments_key_round_trips() {
    let first = sonarithm_spec::prepare(SPEC, None).unwrap();
    let second = sonarithm_spec::prepare(&first.canonical, None).unwrap();
    assert_eq!(first.canonical, second.canonical);
    assert_eq!(first.hash, second.hash);
    let canonical: serde_json::Value = serde_json::from_str(&first.canonical).unwrap();
    let piano = &canonical["instruments"]["piano"];
    assert_eq!(piano["kind"], "soundfont");
    assert_eq!(piano["path"], "sounds/piano.sf2");
    assert_eq!(piano["bank"], 0);
    assert_eq!(piano["program"], 0);
    let instruments: Vec<Option<&str>> = canonical["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|track| track["instrument"].as_str())
        .collect();
    assert_eq!(
        instruments,
        [
            None,
            Some("clarinet-like"),
            Some("soft-pad"),
            Some("square"),
            Some("piano")
        ]
    );
}

/// SDR-29, SDR-38: each track's instrument reaches the Score by name, and a track without
/// one plays the mallet even when the spec defines instruments.
#[test]
fn sdr_29_default_instrument_unchanged_with_instruments() {
    let compiled = Sonarithm::new()
        .compile(&Spec::from_json_str(SPEC).unwrap())
        .unwrap();
    let names: Vec<(&str, &str)> = compiled
        .score()
        .tracks
        .iter()
        .map(|track| (track.id.as_str(), track.instrument.0.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("plain", "mallet"),
            ("reed", "clarinet-like"),
            ("pad", "soft-pad"),
            ("blv", "square"),
            ("font", "piano")
        ]
    );
}

/// The library presets plan without the unknown-instrument warning. A `SoundFont` named
/// in `instruments` must be read before rendering (C04-T04): in a folder where its file
/// does not exist, preparing and rendering refuse with its name. A spec with no folder
/// reads nothing relative, never from the working directory (2026-12-10): the instrument
/// is unresolved, and a render refuses it (2026-12-26). A plan made without the prepared table plays the mallet with
/// `SNR-RENDER-001` (OD-22: nothing is bundled).
#[test]
fn library_presets_plan_and_an_unread_soundfont_is_refused_by_name() {
    let snr = Sonarithm::new();
    let compiled = snr.compile(&Spec::from_json_str(SPEC).unwrap()).unwrap();
    let folder = std::env::temp_dir();
    let Err(error) = sonarithm::prepare_instruments_in(&compiled, Some(&folder)) else {
        panic!("sounds/piano.sf2 does not exist there");
    };
    assert!(error.to_string().contains("`piano`"), "{error}");
    assert!(
        !error.to_string().contains(&*folder.to_string_lossy()),
        "the file alone, no folder: {error}"
    );
    assert!(
        snr.render_wav(
            &compiled,
            &sonarithm::RenderOptions::default().with_instrument_dir(&folder)
        )
        .is_err()
    );
    // No folder: nothing relative is read. Preparing lists the instrument, for a host that
    // tells the listener; a render refuses it.
    let unread = sonarithm::prepare_instruments(&compiled).unwrap();
    assert_eq!(unread.unresolved, ["piano"]);
    assert!(unread.table.is_empty());
    assert!(matches!(
        snr.render_wav(&compiled, &sonarithm::RenderOptions::default()),
        Err(sonarithm::Error::Instruments(_))
    ));
    let plan = sonarithm_render::RenderPlan::build(
        compiled.score(),
        &sonarithm_render::PlanConfig::new(sonarithm_core::SampleRate::HZ_48000),
    )
    .unwrap();
    let warned: Vec<String> = plan.diagnostics.iter().map(|d| d.message.clone()).collect();
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(warned[0].contains("`piano`"), "{warned:?}");
    let instruments: Vec<Instrument> = plan.plan.tracks.iter().map(|t| t.instrument).collect();
    assert_eq!(
        instruments,
        [
            Instrument::Mallet,
            Instrument::ClarinetLike,
            Instrument::SoftPad,
            Instrument::Square,
            Instrument::Mallet
        ]
    );
}

/// ADR-0014 amendment (2026-12-26), SNR-RENDER-001: a misspelled preset compiles, but no
/// render plays the mallet for it. Every place a spec can name an instrument is checked:
/// a track, a `timbre` value and the reference tone.
#[test]
fn a_name_that_does_not_exist_is_refused_with_the_closest_ones() {
    // With navigation, AUDAXIS builds the reference tone.
    let snr = Sonarithm::builder()
        .with_default_engines()
        .with_navigation()
        .build()
        .unwrap();
    let spec = |change: &dyn Fn(&mut serde_json::Value)| {
        let mut value = serde_json::json!({
            "specVersion": "0.1",
            "data": { "source": { "kind": "inline", "values": [
                { "t": 0, "v": 1.0 }, { "t": 1, "v": 2.0 }, { "t": 2, "v": 1.5 }
            ] } },
            "substrate": { "time": { "field": "t" } },
            "tracks": [ { "id": "v", "mark": "tone",
                "channels": { "pitch": { "field": "v" } } } ]
        });
        change(&mut value);
        snr.compile(&Spec::from_value(&value)).unwrap()
    };
    let options = sonarithm::RenderOptions::default();
    let dir = std::env::temp_dir().join(format!("sonarithm-unknown-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let track = spec(&|value| value["tracks"][0]["instrument"] = "sqaure".into());
    let timbre = spec(&|value| {
        value["tracks"][0]["channels"]["timbre"] = serde_json::json!({ "value": "sqaure" });
    });
    let reference = spec(&|value| {
        value["context"] =
            serde_json::json!({ "reference": { "kind": "dynamic-extreme", "timbre": "sqaure" } });
    });
    for (what, compiled) in [
        ("track", &track),
        ("timbre", &timbre),
        ("reference", &reference),
    ] {
        for error in [
            snr.render_wav(compiled, &options).err(),
            snr.render_to_file(compiled, dir.join("out.wav"), &options)
                .err(),
            snr.render_to_file(compiled, dir.join("out.wav"), &options.clone().with_stems())
                .err(),
        ] {
            let error = error.unwrap_or_else(|| panic!("{what}: the mallet must not play"));
            assert!(
                matches!(error, sonarithm::Error::UnknownInstruments(_)),
                "{what}: {error}"
            );
            let text = error.to_string();
            assert!(text.contains("`sqaure`"), "{what}: {text}");
            assert!(
                text.contains("The closest name is `square`."),
                "{what}: {text}"
            );
            let codes: Vec<(String, bool)> = error
                .diagnostics()
                .iter()
                .map(|d| (d.code.as_str().to_owned(), d.is_error()))
                .collect();
            assert_eq!(codes, [("SNR-RENDER-001".to_owned(), true)], "{what}");
        }
    }
    assert_eq!(
        std::fs::read_dir(&dir).unwrap().count(),
        0,
        "nothing is written"
    );
    let _ = std::fs::remove_dir_all(dir);
}
