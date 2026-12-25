// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Unit tests of the Erie importer's conversions and error cases. The gallery subset is
//! tested end to end in `tests/erie_gallery.rs`.

use serde_json::json;

use super::*;

fn one_spec(erie: &Value) -> (Value, ImportReport) {
    let import = import_value(erie).unwrap();
    assert_eq!(import.specs.len(), 1);
    (import.specs[0].clone(), import.report)
}

fn stream(encoding: &Value) -> Value {
    json!({
        "data": { "values": [ { "x": 1, "y": 2 }, { "x": 3, "y": 5 } ] },
        "tone": { "type": "default" },
        "encoding": encoding,
    })
}

#[test]
fn note_names_convert_to_hertz() {
    let hz = |name: &str| pitch_hz(&json!(name)).unwrap();
    assert!((hz("A4") - 440.0).abs() < 1e-9);
    assert!((hz("C4") - 261.625_565).abs() < 1e-5);
    assert!((hz("F#3") - 184.997_211).abs() < 1e-5);
    assert!((hz("Bb2") - 116.540_940).abs() < 1e-5);
    assert_eq!(pitch_hz(&json!(523.25)), Some(523.25));
    assert_eq!(pitch_hz(&json!("H4")), None);
    assert_eq!(pitch_hz(&json!("C")), None);
}

#[test]
fn track_ids_follow_the_spec_syntax() {
    assert_eq!(track_id(Some("stream-1"), 0), "stream-1");
    assert_eq!(track_id(Some("Body Mass (g)"), 0), "Body-Mass--g");
    assert_eq!(track_id(Some("2nd"), 0), "s2nd");
    assert_eq!(track_id(None, 2), "stream3");
    assert_eq!(track_id(Some(&"a".repeat(80)), 0).len(), 64);
}

#[test]
fn javascript_expressions_are_translated_and_reported() {
    let mut report = ImportReport::default();
    let translate = |expr: &str, report: &mut ImportReport| {
        expression(expr, &Ptr::root(), "transform.filter", report)
    };
    assert_eq!(
        translate("datum.cost > 30 && datum.kind === 'a'", &mut report),
        "cost > 30 && kind == \"a\""
    );
    assert_eq!(
        translate("Math.abs(datum['net cost']) !== 0", &mut report),
        "abs(col(\"net cost\")) != 0"
    );
    assert_eq!(report.entries().len(), 2);
    assert_eq!(report.with(Outcome::Approximated).count(), 2);
}

#[test]
fn reversed_ranges_and_domains_become_polarity() {
    let (spec, _) = one_spec(&stream(&json!({
        "pitch": { "field": "y", "scale": { "range": [800, 200] } },
        "pan": { "field": "x", "scale": { "domain": [3, 1], "polarity": "negative" } },
    })));
    let channels = &spec["tracks"][0]["channels"];
    assert_eq!(channels["pitch"]["range"], json!({ "hz": [200.0, 800.0] }));
    assert_eq!(channels["pitch"]["polarity"], json!("negative"));
    // A reversed domain and an explicit negative polarity cancel out.
    assert_eq!(channels["pan"]["scale"]["domain"], json!([1.0, 3.0]));
    assert_eq!(channels["pan"]["polarity"], json!("positive"));
}

#[test]
fn gains_become_decibels_within_minus_60_and_0() {
    let (spec, report) = one_spec(&stream(&json!({
        "loudness": { "field": "y", "scale": { "range": [0, 2] } },
    })));
    assert_eq!(
        spec["tracks"][0]["channels"]["loudness"]["range"],
        json!({ "db": [-60.0, 0.0] })
    );
    assert_eq!(report.entries()[0].construct, "encoding.loudness");
    let (spec, report) = one_spec(&stream(&json!({ "loudness": { "value": 0.25 } })));
    assert_eq!(
        spec["tracks"][0]["channels"]["loudness"]["value"],
        json!({ "db": -12.04 })
    );
    assert!(report.is_empty());
}

#[test]
fn detune_without_pitch_becomes_pitch_in_cents() {
    let (spec, report) = one_spec(&stream(&json!({
        "detune": { "field": "y", "scale": { "range": [0, 1200] } },
    })));
    assert_eq!(
        spec["tracks"][0]["channels"]["pitch"]["range"],
        json!({ "cents": [0.0, 1200.0] })
    );
    assert_eq!(report.entries()[0].construct, "encoding.detune");
}

#[test]
fn continued_tones_become_glides_without_durations_or_taps() {
    let erie = json!({
        "data": { "values": [ { "x": 1, "y": 2 } ] },
        "tone": { "type": "sawtooth", "continued": true },
        "encoding": {
            "pitch": { "field": "y" },
            "duration": { "field": "y" },
            "tapCount": { "field": "y" },
        },
    });
    let (spec, report) = one_spec(&erie);
    let track = &spec["tracks"][0];
    assert_eq!(track["mark"], json!("glide"));
    assert_eq!(track["instrument"], json!("saw"));
    assert!(track["channels"].get("duration").is_none());
    let unmapped: Vec<&str> = report
        .with(Outcome::Unmapped)
        .map(|e| e.construct.as_str())
        .collect();
    assert_eq!(unmapped, ["encoding.duration", "encoding.tapCount"]);
}

#[test]
fn network_urls_are_not_downloaded() {
    let erie = json!({
        "data": { "url": "https://example.org/data/cars.json" },
        "tone": { "type": "default" },
        "encoding": { "pitch": { "field": "mpg" } },
    });
    let (spec, report) = one_spec(&erie);
    assert_eq!(
        spec["data"]["source"],
        json!({ "kind": "file", "path": "cars.json" })
    );
    assert_eq!(report.entries()[0].construct, "data.url");
}

#[test]
fn an_overlay_over_different_datasets_imports_one_spec_per_stream() {
    let erie = json!({
        "overlay": [
            { "name": "a", "data": { "values": [ { "y": 1 } ] }, "tone": {}, "encoding": { "pitch": { "field": "y" } } },
            { "name": "b", "data": { "values": [ { "y": 2 } ] }, "tone": {}, "encoding": { "pitch": { "field": "y" } } },
        ],
    });
    let import = import_value(&erie).unwrap();
    assert_eq!(
        (import.composition, import.specs.len()),
        (Composition::Overlay, 2)
    );
    assert_eq!(import.report.entries()[0].construct, "overlay");
}

#[test]
fn unusable_specs_are_errors() {
    assert!(matches!(import("{"), Err(ImportError::Json(_))));
    assert_eq!(import("[1]"), Err(ImportError::NotAnObject));
    assert_eq!(
        import(r#"{"sequence": []}"#),
        Err(ImportError::NoStreams("sequence"))
    );
    assert!(matches!(
        import(r#"{"tone": {}, "encoding": {}}"#),
        Err(ImportError::NoData { .. })
    ));
    assert!(matches!(
        import(r#"{"data": {"name": "missing"}, "encoding": {}}"#),
        Err(ImportError::NoData { .. })
    ));
    // Streaming data without test data has nothing to import yet (SONOTRACE, B06).
    assert!(matches!(
        import(r#"{"data": {"stream": true}, "encoding": {}}"#),
        Err(ImportError::NoData { .. })
    ));
}

#[test]
fn unknown_keys_are_reported_not_dropped() {
    let erie = json!({
        "data": { "values": [ { "y": 1 } ], "format": { "type": "csv" } },
        "tone": { "type": "default", "hasBaseTone": true },
        "encoding": { "pitch": { "field": "y", "condition": { "test": "d.y > 0", "value": 300 } }, "modulation": { "field": "y" } },
        "x-vendor": 1,
    });
    let (_, report) = one_spec(&erie);
    let constructs: Vec<&str> = report
        .entries()
        .iter()
        .map(|e| e.construct.as_str())
        .collect();
    for expected in [
        "x-vendor",
        "data.format",
        "tone.hasBaseTone",
        "encoding.pitch.condition",
        "encoding.modulation",
    ] {
        assert!(
            constructs.contains(&expected),
            "{expected} not in {constructs:?}"
        );
    }
}

/// ADR-0014 amendment (2026-12-26): an instrument SONARITHM lacks becomes `mallet` in the
/// spec, and the user is warned with the name asked for, because a render refuses a name
/// that does not exist. A name SONARITHM has passes through, unreported.
#[test]
fn an_instrument_sonarithm_lacks_is_replaced_and_reported() {
    let mut erie = stream(&json!({ "pitch": { "field": "y" } }));
    for name in ["piano", "electronicGuitar", "Sine", ""] {
        erie["tone"]["type"] = json!(name);
        let (spec, report) = one_spec(&erie);
        assert_eq!(spec["tracks"][0]["instrument"], json!("mallet"), "{name}");
        let [entry] = report.entries() else {
            panic!("one entry for {name}: {report:?}");
        };
        assert_eq!(entry.pointer, "/tone/type");
        assert_eq!(entry.outcome, Outcome::Unmapped);
        assert!(entry.note.contains(&format!("`{name}`")), "{}", entry.note);
        assert!(
            entry.note.contains("`mallet` replaces it"),
            "{}",
            entry.note
        );
        assert!(!entry.note.contains("samples"), "{}", entry.note);
        let diagnostics = report.diagnostics();
        assert_eq!(diagnostics[0].code.as_str(), "SNR-ENG-080");
        assert_eq!(
            diagnostics[0].severity,
            sonarithm_core::diagnostic::Severity::Warning
        );
    }
    for (name, preset) in [
        ("default", "sine"),
        ("sine", "sine"),
        ("sawtooth", "saw"),
        ("mallet", "mallet"),
        ("clarinet-like", "clarinet-like"),
    ] {
        erie["tone"]["type"] = json!(name);
        let (spec, report) = one_spec(&erie);
        assert_eq!(spec["tracks"][0]["instrument"], json!(preset));
        assert!(report.is_empty(), "{name}: {report:?}");
    }
}

/// A constant timbre names an instrument too; it was once passed through with no report.
#[test]
fn a_constant_timbre_is_replaced_and_reported_like_a_tone() {
    let (spec, report) = one_spec(&stream(&json!({ "timbre": { "value": "piano" } })));
    assert_eq!(
        spec["tracks"][0]["channels"]["timbre"]["value"],
        json!("mallet")
    );
    assert_eq!(report.entries().len(), 1);
    assert_eq!(report.entries()[0].pointer, "/encoding/timbre/value");
    assert_eq!(report.entries()[0].construct, "encoding.timbre.value");
    let (spec, report) = one_spec(&stream(&json!({ "timbre": { "value": "sawtooth" } })));
    assert_eq!(
        spec["tracks"][0]["channels"]["timbre"]["value"],
        json!("saw")
    );
    assert!(report.is_empty());
}

/// When the Erie spec defines samples for the instrument, the entry says they were not
/// imported, also for a stream of an overlay whose samples are at the root, and for a
/// sampler that shares a preset's name. Synths are reported the same way. Erie looks up its
/// own oscillators first, so a sampler named `square` never plays and needs no entry.
#[test]
fn samples_for_an_instrument_are_reported_as_not_imported() {
    let sampling = json!([ { "name": "bell", "sample": { "mono": "bell.mp3" } },
        { "name": "click", "sample": { "mono": "click.mp3" } },
        { "name": "square", "sample": { "mono": "square.mp3" } } ]);
    let note = |erie: &Value, pointer: &str| {
        let import = import_value(erie).unwrap();
        let entry = import
            .report
            .entries()
            .iter()
            .find(|entry| entry.pointer == pointer)
            .unwrap_or_else(|| panic!("no entry at {pointer}: {:?}", import.report))
            .clone();
        assert_eq!(entry.outcome, Outcome::Unmapped);
        entry.note
    };
    let mut erie = stream(&json!({ "pitch": { "field": "y" } }));
    erie["sampling"] = sampling.clone();
    erie["tone"]["type"] = json!("bell");
    let text = note(&erie, "/tone/type");
    assert!(text.contains("`mallet` replaces it"), "{text}");
    assert!(text.contains("samples"), "{text}");
    assert!(text.contains("not imported"), "{text}");
    erie["tone"]["type"] = json!("click");
    let text = note(&erie, "/tone/type");
    assert!(text.contains("SONARITHM's own `click` plays"), "{text}");
    erie["tone"]["type"] = json!("square");
    let import = import_value(&erie).unwrap();
    let entries = import.report.entries();
    assert!(
        entries.iter().all(|entry| entry.pointer != "/tone/type"),
        "{entries:?}"
    );
    erie["synth"] = json!([ { "name": "buzz", "type": "FM" } ]);
    erie["tone"]["type"] = json!("buzz");
    let text = note(&erie, "/tone/type");
    assert!(text.contains("The synth settings"), "{text}");
    let overlay = json!({
        "data": { "values": [ { "x": 1, "y": 2 } ] },
        "sampling": sampling,
        "overlay": [ { "tone": { "type": "bell" }, "encoding": { "pitch": { "field": "y" } } } ],
    });
    let text = note(&overlay, "/overlay/0/tone/type");
    assert!(text.contains("not imported"), "{text}");
}
