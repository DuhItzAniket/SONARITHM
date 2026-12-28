// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Unit tests of the Erie importer's conversions and error cases. The gallery subset is
//! tested end to end in `tests/erie_gallery.rs`.

use serde_json::json;

use super::transforms::expression;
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
        assert_eq!(report.entries().len(), 1, "{name}: {report:?}");
        let entry = &report.entries()[0];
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
            .expect(pointer)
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

fn constructs(report: &ImportReport, outcome: Outcome) -> Vec<&str> {
    report.with(outcome).map(|e| e.construct.as_str()).collect()
}

/// The accidental stands before or after the octave ("Pitch" page: `b3#` is C4).
#[test]
fn note_names_take_eries_accidentals() {
    let hz = |name: &str| pitch_hz(&json!(name)).unwrap();
    for (name, same) in [
        ("b3#", "C4"),
        ("Cs4", "C#4"),
        ("C4S", "C#4"),
        ("Eflat3", "D#3"),
        ("E3b", "D#3"),
        ("bb2", "A#2"),
    ] {
        assert!((hz(name) - hz(same)).abs() < 1e-9, "{name}");
    }
}

#[test]
fn scale_types_are_imported_with_their_parameters() {
    let scale = |scale: Value| {
        let (spec, report) = one_spec(&stream(
            &json!({ "pitch": { "field": "y", "scale": scale } }),
        ));
        (
            spec["tracks"][0]["channels"]["pitch"]["scale"].clone(),
            report,
        )
    };
    for (erie, imported) in [
        (json!({ "type": "linear" }), Value::Null),
        (json!({ "type": "log" }), json!({ "type": "log" })),
        (json!({ "type": "sqrt" }), json!({ "type": "sqrt" })),
        (
            json!({ "type": "symlog", "constant": 1 }),
            json!({ "type": "symlog" }),
        ),
        (
            json!({ "type": "pow", "exponent": 3 }),
            json!({ "type": "pow", "exponent": 3.0 }),
        ),
    ] {
        let (spec, report) = scale(erie.clone());
        assert_eq!(spec, imported, "{erie}");
        assert!(report.is_empty(), "{erie}: {report:?}");
    }
    // What a SONARITHM scale cannot do stays linear, and is said.
    for erie in [
        json!({ "type": "pow" }),
        json!({ "type": "log", "domain": [0, 10] }),
        json!({ "type": "log", "zero": true }),
        json!({ "type": "threshold" }),
    ] {
        let (spec, report) = scale(erie.clone());
        assert!(spec.get("type").is_none(), "{erie}");
        assert_eq!(
            constructs(&report, Outcome::Unmapped),
            ["encoding.pitch.scale.type"],
            "{erie}"
        );
    }
    let (_, report) = scale(json!({ "type": "symlog", "constant": 5 }));
    assert_eq!(report.with(Outcome::Approximated).count(), 1);
    let (_, report) = scale(json!({ "exponent": 2 }));
    assert_eq!(
        constructs(&report, Outcome::Unmapped),
        ["encoding.pitch.scale.exponent"]
    );
}

/// `times`: 440 Hz for a value of 2 when `times` is 220.
#[test]
fn a_multiplied_channel_is_a_linear_scale() {
    let (spec, report) = one_spec(&stream(&json!({
        "pitch": { "field": "y", "scale": { "times": 220 } },
        "pan": { "field": "x", "scale": { "times": 0.5 } },
    })));
    let channels = &spec["tracks"][0]["channels"];
    assert_eq!(channels["pitch"]["space"], json!("linear-frequency"));
    let ends = |channel: &Value| listed(channel["scale"].get("domain")).unwrap();
    let domain = ends(&channels["pitch"]);
    let at = |v: f64| 20.0 + (v - domain[0]) / (domain[1] - domain[0]) * (20_000.0 - 20.0);
    assert!((at(2.0) - 440.0).abs() < 1e-9);
    assert_eq!(ends(&channels["pan"]), [-2.0, 2.0]);
    assert_eq!(channels["pan"]["range"], json!([-1.0, 1.0]));
    assert_eq!(report.entries().len(), 1);
    // With a range of its own the multiplication has nothing to say.
    let (_, report) = one_spec(&stream(&json!({
        "pitch": { "field": "y", "scale": { "times": 220, "range": [200, 400] } },
    })));
    assert_eq!(
        constructs(&report, Outcome::Unmapped),
        ["encoding.pitch.scale.times"]
    );
}

#[test]
fn a_time_domain_sets_the_pace() {
    let time = |values: Value| {
        json!({
            "data": values,
            "tone": {},
            "encoding": { "time": { "field": "x", "type": "quantitative",
                "scale": { "domain": [0, 10], "length": 5 } }, "pitch": { "field": "y" } },
        })
    };
    let pace = |spec: &Value| spec["substrate"]["time"]["pace"].clone();
    // The data fills the domain's start: exact.
    let (spec, report) = one_spec(&time(
        json!({ "values": [ { "x": 0, "y": 1 }, { "x": 4, "y": 2 } ] }),
    ));
    assert_eq!(pace(&spec), json!({ "secondsPerUnit": 0.5 }));
    assert!(report.is_empty(), "{report:?}");
    // It starts later, or in a file nobody has read: the silence before it is not imported.
    for values in [
        json!({ "values": [ { "x": 2, "y": 1 }, { "x": 4, "y": 2 } ] }),
        json!({ "url": "data.csv" }),
    ] {
        let (spec, report) = one_spec(&time(values));
        assert_eq!(pace(&spec), json!({ "secondsPerUnit": 0.5 }));
        assert_eq!(
            constructs(&report, Outcome::Approximated),
            ["encoding.time.scale.domain"]
        );
    }
}

/// Dates written in the spec have an extent too, in the days the encoder counts.
#[test]
fn dates_keep_their_distances() {
    let (spec, report) = one_spec(&json!({
        "data": { "values": [ { "day": "2026-01-01", "y": 1 }, { "day": "2026-01-03", "y": 2 }, { "day": "2026-01-11", "y": 3 } ] },
        "tone": {},
        "encoding": { "time": { "field": "day", "type": "temporal", "scale": { "length": 5 } }, "pitch": { "field": "y" } },
    }));
    assert_eq!(
        spec["substrate"]["time"]["pace"],
        json!({ "secondsPerUnit": 0.5 })
    );
    assert!(report.is_empty(), "{report:?}");
}

#[test]
fn bins_start_at_multiples_of_a_width() {
    let edges = |options: Value| {
        let mut transform = json!({ "bin": "v" });
        for (key, value) in options.as_object().unwrap() {
            transform[key] = value.clone();
        }
        let (spec, report) = one_spec(&json!({
            "data": { "values": [ { "v": 0.13 }, { "v": 0.44 }, { "v": 0.58 } ] },
            "transform": [transform],
            "tone": {},
            "encoding": { "pitch": { "field": "v__bin" } },
        }));
        (spec["transform"].clone(), report)
    };
    let (transform, report) = edges(json!({}));
    assert_eq!(transform[0]["method"], json!("edges"));
    assert_eq!(transform[0]["edges"][0], json!(0.1));
    // Decimal edges come out as written, not as sums of 0.05.
    assert_eq!(
        transform[0]["edges"],
        json!([0.1, 0.15, 0.2, 0.25, 0.3, 0.35, 0.4, 0.45, 0.5, 0.55, 0.6])
    );
    assert_eq!(report.entries().len(), 1);
    let (transform, _) = edges(json!({ "step": 0.25 }));
    assert_eq!(transform[0]["edges"], json!([0.0, 0.25, 0.5, 0.75]));
    let (transform, report) = edges(json!({ "nice": false, "maxbins": 3 }));
    assert_eq!(transform[0]["count"], json!(3));
    assert!(report.is_empty(), "{report:?}");
    // Erie's own name for the end is SONARITHM's; another name is a copy.
    let (transform, _) = edges(json!({ "end": "v__bin_end" }));
    assert_eq!(transform.as_array().unwrap().len(), 1);
    let (transform, _) = edges(json!({ "end": "stop" }));
    assert_eq!(
        transform[1],
        json!({ "op": "derive", "expr": "col(\"v__bin_end\")", "as": "stop" })
    );
    // Near the ends of what a float can hold: edges that rise and hold the data, or none.
    let steps = |low: f64, high: f64| {
        let mut report = ImportReport::default();
        let values = [json!({ "v": low }), json!({ "v": high })];
        transforms(
            Some(&json!([ { "bin": "v" } ])),
            &Ptr::root(),
            Probe::new(&values),
            &mut report,
        )
        .list
    };
    for (low, high) in [(1e17, 1e17 + 32.0), (-1e308, 1e308), (5e-324, 1e-323)] {
        let transform = &steps(low, high)[0];
        if let Some(edges) = listed(transform.get("edges")) {
            assert!(edges.windows(2).all(|w| w[0] < w[1]), "{transform}");
            assert!(
                edges[0] <= low && edges[edges.len() - 1] >= high,
                "{transform}"
            );
        }
    }
    // A width far too small for the data, and data with one value, fall back.
    let (transform, report) = edges(json!({ "step": 1e-9 }));
    assert_eq!(transform[0]["count"], json!(10));
    assert_eq!(
        constructs(&report, Outcome::Unmapped),
        ["transform.bin.step"]
    );
}

/// The known example: 2, 4, 4, 4, 5, 5, 7, 9 has the population standard deviation 2 and the
/// sample variance 32/7.
#[test]
fn spreads_are_computed_from_means() {
    let values: Vec<Value> = [2, 4, 4, 4, 5, 5, 7, 9]
        .into_iter()
        .map(|v| json!({ "g": "a", "v": v }))
        .chain([json!({ "g": "a", "v": null }), json!({ "g": "b", "v": 3 })])
        .collect();
    let mut report = ImportReport::default();
    let steps = transforms(
        Some(&json!([ { "groupby": ["g"], "aggregate": [
            { "op": "stdevp", "field": "v", "as": "sd" },
            { "op": "variance", "field": "v", "as": "var" },
            { "op": "valid", "field": "v", "as": "n" },
            { "op": "quantile", "field": "v", "p": 0.5, "as": "mid" },
        ] } ])),
        &Ptr::root(),
        Probe::new(&values),
        &mut report,
    );
    assert!(report.is_empty(), "{report:?}");
    let probe = steps.probe.unwrap();
    let row = |field: &str| probe.numbers(field).unwrap();
    assert!((row("sd")[0] - 2.0).abs() < 1e-12);
    assert!((row("var")[0] - 32.0 / 7.0).abs() < 1e-12);
    assert_eq!((row("n")[0], row("mid")[0]), (8.0, 4.5));
    // One value has no sample variance.
    assert_eq!(row("sd")[1], 0.0);
    assert!(row("var")[1].is_nan());
    for op in ["mode", "product", "corr", "quantile"] {
        let mut report = ImportReport::default();
        transforms(
            Some(&json!([ { "aggregate": [ { "op": op, "field": "v" } ] } ])),
            &Ptr::root(),
            None,
            &mut report,
        );
        assert_eq!(report.with(Outcome::Unmapped).count(), 1, "{op}");
    }
}

#[test]
fn a_repeat_keeps_one_scale_for_its_parts() {
    let erie = json!({
        "data": { "values": [
            { "k": "a \"b\"", "x": 0, "y": 1 }, { "k": "a \"b\"", "x": 1, "y": 2 },
            { "k": "c", "x": 1, "y": 9 }, { "k": "c", "x": 2, "y": 5 }, { "k": null, "x": 9, "y": 99 },
        ] },
        "tone": {},
        "encoding": {
            "time": { "field": "x", "type": "quantitative", "scale": { "length": 3 } },
            "pitch": { "field": "y", "type": "quantitative" },
            "repeat": { "field": "k", "by": "sequence" },
        },
    });
    let import = import_value(&erie).unwrap();
    assert_eq!(import.composition, Composition::Sequence);
    assert_eq!(import.specs.len(), 2);
    for (spec, (name, filter)) in import.specs.iter().zip([
        ("a \"b\"", "col(\"k\") == \"a \\\"b\\\"\""),
        ("c", "col(\"k\") == \"c\""),
    ]) {
        assert_eq!(spec["name"], json!(name));
        assert_eq!(
            spec["transform"],
            json!([ { "op": "filter", "expr": filter } ])
        );
        assert_eq!(
            spec["tracks"][0]["channels"]["pitch"]["scale"]["domain"],
            json!([1.0, 99.0])
        );
    }
    // The second part starts at x = 1.
    assert!(constructs(&import.report, Outcome::Approximated).contains(&"encoding.repeat.time"));
}

/// Without the data the values have to be listed, and the parts cannot share an unwritten
/// domain.
#[test]
fn a_repeat_over_a_file_needs_its_values() {
    let mut erie = json!({
        "data": { "url": "cars.csv" },
        "tone": {},
        "encoding": {
            "pitch": { "field": "mpg", "type": "quantitative" },
            "repeat": { "field": "cylinders", "by": "overlay" },
        },
    });
    let import = import_value(&erie).unwrap();
    assert_eq!(
        (import.composition, import.specs.len()),
        (Composition::Single, 1)
    );
    assert_eq!(
        constructs(&import.report, Outcome::Unmapped),
        ["encoding.repeat"]
    );
    erie["encoding"]["repeat"]["scale"] = json!({ "order": [4, 6, 8] });
    let import = import_value(&erie).unwrap();
    assert_eq!(import.composition, Composition::Overlay);
    let tracks = import.specs[0]["tracks"].as_array().unwrap();
    assert_eq!(tracks.len(), 3);
    assert_eq!(tracks[1]["id"], json!("cylinders-6"));
    assert_eq!(
        tracks[1]["filter"],
        json!({ "expr": "col(\"cylinders\") == 6" })
    );
    assert_eq!(
        constructs(&import.report, Outcome::Approximated),
        ["encoding.repeat", "encoding.repeat.pitch"]
    );
}

#[test]
fn a_repeat_that_cannot_be_expanded_is_reported() {
    let import = |repeat: Value, values: Vec<Value>| {
        import_value(&json!({
            "data": { "values": values },
            "tone": {},
            "encoding": { "pitch": { "field": "y" }, "repeat": repeat },
        }))
        .unwrap()
    };
    let many: Vec<Value> = (0..65).map(|i| json!({ "k": i, "y": i })).collect();
    for (repeat, values) in [
        (json!({ "field": "k" }), many.clone()),
        (json!({ "field": "missing" }), many),
        (json!({}), vec![json!({ "y": 1 })]),
        (
            json!({ "field": "day" }),
            vec![json!({ "day": "2026-01-01", "y": 1 })],
        ),
    ] {
        let import = import(repeat.clone(), values);
        assert_eq!(import.specs.len(), 1, "{repeat}");
        assert_eq!(
            constructs(&import.report, Outcome::Unmapped),
            ["encoding.repeat"],
            "{repeat}"
        );
    }
    // Erie does not repeat inside an overlay.
    let import = import_value(&json!({
        "data": { "values": [ { "k": "a", "y": 1 } ] },
        "overlay": [ { "tone": {}, "encoding": { "pitch": { "field": "y" }, "repeat": { "field": "k" } } } ],
    }))
    .unwrap();
    assert_eq!(
        import.report.entries()[0].pointer,
        "/overlay/0/encoding/repeat"
    );
}

/// A stream of a sequence can repeat; the specs play in order.
#[test]
fn a_repeat_inside_a_sequence_adds_its_specs_in_place() {
    let import = import_value(&json!({
        "data": { "values": [ { "k": "a", "y": 1 }, { "k": "b", "y": 2 } ] },
        "sequence": [
            { "title": "All", "tone": {}, "encoding": { "pitch": { "field": "y" } } },
            { "title": "Each", "tone": {}, "encoding": { "pitch": { "field": "y" }, "repeat": { "field": "k" } } },
        ],
    }))
    .unwrap();
    let names: Vec<&Value> = import.specs.iter().map(|s| &s["name"]).collect();
    assert_eq!(names, ["All", "Each: a", "Each: b"]);
}

/// A transform that was left out leaves its fields out too: the report names the channel.
#[test]
fn a_channel_without_its_field_is_reported() {
    let (_, report) = one_spec(&json!({
        "data": { "values": [ { "v": 1 }, { "v": 2 } ] },
        "transform": [ { "quantile": "v", "n": 4, "as": ["p", "q"] } ],
        "tone": {},
        "encoding": { "pitch": { "field": "q" } },
    }));
    assert!(
        report
            .entries()
            .iter()
            .any(|e| e.pointer == "/encoding/pitch/field" && e.outcome == Outcome::Unmapped)
    );
}

#[test]
fn beats_become_seconds() {
    let erie = |rounding: &str| {
        json!({
            "data": { "values": [ { "x": 0, "y": 1 }, { "x": 4, "y": 2 } ] },
            "tone": {},
            "encoding": {
                "time": { "field": "x", "type": "quantitative", "scale": { "length": 4 }, "tick": { "interval": 1 } },
                "duration": { "value": 1 },
                "pitch": { "field": "y" },
            },
            "config": { "timeUnit": { "unit": "beat", "tempo": 120, "rounding": rounding } },
        })
    };
    let (spec, report) = one_spec(&erie("never"));
    assert_eq!(
        spec["substrate"]["time"]["pace"],
        json!({ "secondsPerUnit": 0.5 })
    );
    assert_eq!(
        spec["tracks"][0]["channels"]["duration"]["value"],
        json!({ "s": 0.5 })
    );
    assert_eq!(
        spec["context"]["ticks"],
        json!({ "every": 1.0, "enabled": true })
    );
    assert_eq!(
        constructs(&report, Outcome::Approximated),
        ["encoding.time.tick"]
    );
    let (_, report) = one_spec(&erie("always"));
    assert!(constructs(&report, Outcome::Approximated).contains(&"config.timeUnit.rounding"));
}

#[test]
fn intervals_need_a_pace_and_discrete_tones() {
    let erie = |tone: Value, scale: Value, more: Value| {
        let mut encoding = json!({
            "time": { "field": "a", "type": "quantitative", "scale": scale },
            "time2": { "field": "b" }, "pitch": { "field": "a" },
        });
        for (key, value) in more.as_object().unwrap() {
            encoding[key] = value.clone();
        }
        json!({ "data": { "values": [ { "a": 0, "b": 1 }, { "a": 1, "b": 5 } ] }, "tone": tone, "encoding": encoding })
    };
    let length = json!({ "length": 10 });
    let (spec, _) = one_spec(&erie(json!({}), length.clone(), json!({})));
    // 5 units in 10 s: the intervals last 2 and 8 s.
    assert_eq!(
        spec["tracks"][0]["channels"]["duration"]["range"],
        json!({ "s": [2.0, 8.0] })
    );
    for erie in [
        erie(json!({ "continued": true }), length.clone(), json!({})),
        erie(
            json!({}),
            json!({ "timing": "relative", "band": 1 }),
            json!({}),
        ),
        erie(json!({}), length, json!({ "duration": { "value": 1 } })),
    ] {
        let (_, report) = one_spec(&erie);
        assert_eq!(
            constructs(&report, Outcome::Unmapped),
            ["encoding.time2"],
            "{erie}"
        );
    }
}

/// No Erie document, however odd, makes the importer panic or hang: each value of each fixture
/// is replaced by values of other kinds.
#[test]
fn odd_values_do_not_stop_the_importer() {
    fn pointers(value: &Value, at: &str, out: &mut Vec<String>) {
        out.push(at.to_owned());
        match value {
            Value::Object(map) => map
                .iter()
                .for_each(|(k, v)| pointers(v, &format!("{at}/{k}"), out)),
            Value::Array(list) => list
                .iter()
                .enumerate()
                .take(3)
                .for_each(|(i, v)| pointers(v, &format!("{at}/{i}"), out)),
            _ => {}
        }
    }
    let odd = [
        json!(null),
        json!(true),
        json!(0),
        json!(-1),
        json!(1e300),
        json!(1e-300),
        json!(""),
        json!("\"é\\"),
        json!([]),
        json!({}),
        json!([1, 1]),
        json!(["a", "a"]),
    ];
    let mut tried = 0;
    for text in [
        include_str!("../../../tests/erie/audio-sampling.json"),
        include_str!("../../../tests/erie/binned-time.json"),
        include_str!("../../../tests/erie/confidence-envelope.json"),
        include_str!("../../../tests/erie/light-spectrum.json"),
        include_str!("../../../tests/erie/sparsity-density.json"),
        include_str!("../../../tests/erie/two-repeats.json"),
    ] {
        let erie: Value = serde_json::from_str(text).unwrap();
        let mut all = Vec::new();
        pointers(&erie, "", &mut all);
        for pointer in all {
            for value in &odd {
                let mut erie = erie.clone();
                *erie.pointer_mut(&pointer).unwrap() = value.clone();
                if let Ok(import) = import_value(&erie) {
                    assert!(!import.specs.is_empty(), "{pointer}: {value}");
                }
                tried += 1;
            }
        }
    }
    assert!(tried > 1000, "{tried}");
}
