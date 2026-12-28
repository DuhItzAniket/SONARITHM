// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The facade end to end: specs, compiles, the quick builder, summaries and descriptions.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::path::PathBuf;

use sonarithm::{
    Datasets, Error, Format, Mark, ReadOptions, SchemaKind, Severity, Sonarithm, Spec,
};
use sonarithm_core::engine::CancelToken;
use sonarithm_core::{EarconKind, Frames, SampleRate, ScoreEvent, Seconds};
use sonarithm_render::{Command, Graph, GraphConfig, PlanConfig, RenderPlan, realtime};

const TEMPS: &str = r#"{
    "specVersion": "0.1",
    "name": "Temperatures",
    "description": "Three days of noon temperatures.",
    "data": {
        "source": { "kind": "inline", "values": [
            { "day": 1, "temp": 8.5 }, { "day": 2, "temp": 9.25 }, { "day": 3, "temp": 7.0 }
        ] },
        "fields": { "temp": { "unit": "°C", "concept": "temperature" } }
    },
    "substrate": { "time": { "field": "day" } },
    "tracks": [{ "id": "temps", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }]
}"#;

fn temps() -> Spec {
    Spec::from_json_str(TEMPS)
        .unwrap()
        .with_name("temps.spec.json")
}

fn codes(diagnostics: &sonarithm::Diagnostics) -> Vec<String> {
    diagnostics.iter().map(|d| d.code.to_string()).collect()
}

fn tmp(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("facade")
        .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// With navigation, a compile also returns AUDAXIS's navigation tree, and AUDAXIS's
/// shaping (stereo placement, A11Y-14) is recorded in the Score header; the data events
/// are the same.
#[test]
fn navigation_builds_the_tree_beside_the_score() {
    let plain = Sonarithm::builder().with_default_engines().build().unwrap();
    let navigating = Sonarithm::builder()
        .with_default_engines()
        .with_navigation()
        .build()
        .unwrap();
    let without = plain.compile(&temps()).unwrap();
    let with = navigating.compile(&temps()).unwrap();
    assert!(without.nav().is_none());
    let tree = with.nav().unwrap();
    assert!(tree.len() > 3, "dataset, series, axes and three points");
    assert_eq!(
        with.score().tracks[0].events,
        without.score().tracks[0].events
    );
    assert!(
        navigating
            .engines()
            .iter()
            .any(|engine| engine.id.as_str() == "audaxis")
    );
}

#[test]
fn a_spec_compiles_with_the_default_engines() {
    let snr = Sonarithm::builder().with_default_engines().build().unwrap();
    let compiled = snr.compile(&temps()).unwrap();
    assert_eq!(compiled.score().tracks.len(), 1);
    assert_eq!(compiled.score().tracks[0].events.len(), 3);
    assert!(!compiled.diagnostics().has_errors());
    assert!(
        compiled
            .diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Info && d.rules.iter().any(|r| r.as_str() == "SDR-08")),
        "applied defaults are reported with their rules"
    );
    let engines: Vec<String> = snr.engines().iter().map(|e| e.id.to_string()).collect();
    assert_eq!(
        engines,
        [
            "platform",
            "numisona",
            "plotsona",
            "curvasona",
            "echometric",
            "axonote"
        ]
    );
}

#[test]
fn without_engines_a_tone_track_reports_the_missing_engine() {
    let snr = Sonarithm::builder().build().unwrap();
    let Err(Error::Spec(diagnostics)) = snr.compile(&temps()) else {
        panic!("expected an error")
    };
    assert!(codes(&diagnostics).contains(&"SNR-COMP-010".to_owned()));
}

#[test]
fn the_facade_compiles_the_same_score_as_the_compiler() {
    let snr = Sonarithm::new();
    let first = snr.compile(&temps()).unwrap();
    let second = snr.compile(&temps()).unwrap();
    assert_eq!(first.score_hash().unwrap(), second.score_hash().unwrap());

    let numisona = sonarithm_numisona::Numisona::new();
    let platform = sonarithm_compiler::Platform::new();
    let direct = sonarithm_compiler::Compiler::new(&[&platform, &numisona])
        .unwrap()
        .compile(TEMPS, &CancelToken::new())
        .unwrap();
    assert_eq!(
        first.score().canonical_json().unwrap(),
        direct.score.canonical_json().unwrap(),
        "byte-identical canonical Score"
    );
    assert_eq!(first.canonical_spec(), direct.canonical_spec);
}

#[test]
fn summaries_and_descriptions_are_stable() {
    let compiled = Sonarithm::new().compile(&temps()).unwrap();
    // Engine versions, and the Score hash that covers them, change with every release.
    let mut summary = compiled.summary();
    for version in summary.engines.values_mut() {
        "[version]".clone_into(version);
    }
    summary.score_hash = Some("[score hash]".to_owned());
    insta::assert_json_snapshot!("temps_summary", summary);
    insta::assert_snapshot!("temps_description", compiled.describe().to_string());
}

#[test]
fn descriptions_name_estimates() {
    let estimated = sonarithm_numisona::examples::estimated().unwrap();
    let compiled = Sonarithm::new()
        .quick()
        .data(estimated)
        .x("x")
        .y("y")
        .compile()
        .unwrap();
    let description = compiled.describe();
    assert!(
        description
            .l2
            .iter()
            .any(|line| line.contains("3 of 10 values estimated from a chart image")),
        "{description}"
    );
    assert_eq!(compiled.summary().tracks[0].estimated, 3);
}

/// C02-T09: when confidence varies, the description says where it is lowest, relative to
/// the track (OD-07: no absolute cut-off).
#[test]
fn descriptions_name_the_lowest_confidence_stretch() {
    let values: Vec<serde_json::Value> = (0..20)
        .map(|x| {
            let confidence = if (8..11).contains(&x) { 0.3 } else { 0.9 };
            serde_json::json!({ "x": x, "y": f64::from(x), "__snr_prov": "cv_estimate", "__snr_conf": confidence })
        })
        .collect();
    let spec = serde_json::json!({
        "specVersion": "0.2",
        "data": { "source": { "kind": "inline", "values": values } },
        "substrate": { "time": { "field": "x" } },
        "tracks": [{ "id": "y", "mark": "tone", "channels": { "pitch": { "field": "y" } } }]
    });
    let spec = Spec::from_json_str(spec.to_string()).unwrap();
    let description = Sonarithm::new().compile(&spec).unwrap().describe();
    assert!(
        description
            .l2
            .iter()
            .any(|line| line == "The confidence in y is lowest around x 9, median 0.30."),
        "{description}"
    );
}

/// RFC-0006 §4, SDR-43: an experiment that is on is named in the description and listed
/// for the manifest; with no block there is no such line.
#[test]
fn sdr_43_descriptions_name_an_experiment_that_is_on() {
    let spec = |block: &str| {
        format!(
            r#"{{ "specVersion": "0.4", {block}
  "data": {{ "source": {{ "kind": "inline", "values": [
    {{ "x": 1, "y": 3.0, "__snr_prov": "exact" }}, {{ "x": 2, "y": 5.0, "__snr_prov": "cv_estimate", "__snr_conf": 0.8 }} ] }} }},
  "tracks": [{{ "id": "y", "mark": "tone", "channels": {{ "pitch": {{ "field": "y" }} }} }}] }}"#
        )
    };
    let snr = Sonarithm::new();
    let on =
        Spec::from_json_str(spec(r#""experimental": { "lowConfidenceTimbre": true },"#)).unwrap();
    let compiled = snr.compile(&on).unwrap();
    assert_eq!(compiled.experiments(), ["lowConfidenceTimbre"]);
    let description = compiled.describe();
    assert!(
        description
            .l1
            .iter()
            .any(|line| line.starts_with("Experimental: low-confidence timbre is on.")),
        "{description}"
    );
    let off = snr
        .compile(&Spec::from_json_str(spec("")).unwrap())
        .unwrap();
    assert_eq!(off.experiments(), &[] as &[String]);
    assert!(!off.describe().to_string().contains("Experimental"));
}

#[test]
fn invalid_json_is_reported_with_its_position() {
    let Err(Error::Spec(diagnostics)) = Spec::from_json_str("{ \"specVersion\": ") else {
        panic!("expected an error")
    };
    assert_eq!(codes(&diagnostics), ["SNR-SPEC-001"]);
    assert!(
        diagnostics
            .iter()
            .next()
            .unwrap()
            .message
            .contains("line 1")
    );
}

#[test]
fn validation_reports_problems_and_defaults() {
    let defaults = temps().validate();
    assert!(!defaults.has_errors());
    assert!(codes(&defaults).contains(&"SNR-SPEC-080".to_owned()));
    let unknown_key =
        Spec::from_json_str(r#"{ "specVersion": "0.1", "tracks": [], "data": {}, "colour": 1 }"#)
            .unwrap()
            .validate();
    assert!(unknown_key.has_errors());
}

#[test]
fn migration_changes_only_the_version_and_a_current_spec_not_at_all() {
    // RFC-0004 §9: 0.1 → 0.2 rewrites `specVersion` and nothing else.
    let migration = temps().migrate().unwrap();
    assert!(migration.changed);
    assert_eq!(migration.from, sonarithm::SpecVersion::V0_1);
    let migrated: serde_json::Value = serde_json::from_str(&migration.text).unwrap();
    let mut expected: serde_json::Value = serde_json::from_str(TEMPS).unwrap();
    expected["specVersion"] = serde_json::json!("0.4");
    assert_eq!(migrated, expected);
    let again = Spec::from_json_str(&migration.text)
        .unwrap()
        .migrate()
        .unwrap();
    assert!(!again.changed);
    assert_eq!(again.from, sonarithm::SPEC_VERSION);
    let Err(Error::Spec(diagnostics)) = Spec::from_json_str("{}").unwrap().migrate() else {
        panic!("expected an error")
    };
    assert_eq!(codes(&diagnostics), ["SNR-SPEC-003"]);
    let future = Spec::from_json_str(r#"{ "specVersion": "9.0" }"#).unwrap();
    let Err(Error::Spec(diagnostics)) = future.migrate() else {
        panic!("expected an error")
    };
    assert_eq!(codes(&diagnostics), ["SNR-SPEC-005"]);
}

#[test]
fn spec_files_resolve_their_data_next_to_them() {
    let dir = tmp("spec-files");
    std::fs::write(dir.join("series.csv"), "t,v\n0,1\n1,3\n2,2\n3,5\n").unwrap();
    std::fs::write(
        dir.join("series.spec.json"),
        r#"{ "specVersion": "0.1", "data": { "source": { "kind": "file", "path": "series.csv" } },
             "substrate": { "time": { "field": "t" } },
             "tracks": [{ "id": "v", "mark": "tone", "channels": { "pitch": { "field": "v" } } }] }"#,
    )
    .unwrap();
    let spec = Spec::from_file(dir.join("series.spec.json")).unwrap();
    assert_eq!(spec.name(), "series.spec.json");
    let compiled = Sonarithm::new().compile(&spec).unwrap();
    assert_eq!(compiled.score().tracks[0].events.len(), 4);

    let Err(err @ Error::Read { .. }) = Spec::from_file(dir.join("absent.spec.json")) else {
        panic!("expected a read error")
    };
    let message = err.to_string();
    assert!(message.contains("absent.spec.json"));
    assert!(
        !message.contains("facade"),
        "no directories in messages: {message}"
    );
}

#[test]
fn host_datasets_compile_by_id() {
    let bundle = sonarithm::read_bytes(
        b"x,y\n1,2\n2,4\n3,3\n",
        Format::Csv,
        "frame.csv",
        &ReadOptions::new(),
    )
    .unwrap()
    .bundle;
    let spec = Spec::from_json_str(
        r#"{ "specVersion": "0.1", "data": { "source": { "kind": "dataset", "id": "frame" } },
             "tracks": [{ "id": "y", "mark": "tone", "channels": { "pitch": { "field": "y" } } }] }"#,
    )
    .unwrap();
    let datasets = Datasets::new().with("frame", bundle);
    assert_eq!(datasets.ids().collect::<Vec<_>>(), ["frame"]);
    let compiled = Sonarithm::new().compile_with(&spec, &datasets).unwrap();
    assert_eq!(compiled.score().tracks[0].events.len(), 3);
    let Err(Error::Spec(diagnostics)) = Sonarithm::new().compile_with(
        &spec,
        &Datasets::new().with("other", datasets.get("frame").unwrap().clone()),
    ) else {
        panic!("expected an error")
    };
    assert!(codes(&diagnostics).contains(&"SNR-COMP-026".to_owned()));
}

#[test]
fn a_cancelled_compile_stops() {
    let cancel = CancelToken::new();
    cancel.cancel();
    let result = Sonarithm::new().compile_cancellable(&temps(), &Datasets::new(), &cancel);
    assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
}

#[test]
fn quick_writes_a_portable_spec_for_a_file() {
    let dir = tmp("quick-file");
    let csv = dir.join("temps.csv");
    std::fs::write(
        &csv,
        "year,anomaly,station\n2000,0.39,a\n2001,0.54,a\n2002,0.63,a\n",
    )
    .unwrap();
    let quick = Sonarithm::new()
        .quick()
        .data_file(&csv)
        .unwrap()
        .x("year")
        .y("anomaly");
    let spec = quick.spec().unwrap();
    assert_eq!(spec.name(), "temps.spec.json");
    let value: serde_json::Value = serde_json::from_str(spec.text()).unwrap();
    assert_eq!(
        value["data"]["source"],
        serde_json::json!({ "kind": "file", "path": "temps.csv" })
    );
    assert_eq!(value["name"], "temps");
    assert!(
        !spec.text().contains("quick-file"),
        "no directories in the spec (P8)"
    );
    let compiled = quick.compile().unwrap();
    assert_eq!(compiled.score().tracks[0].events.len(), 3);
    // Without x and y, the template binds by role and kind.
    let bound = Sonarithm::new()
        .quick()
        .data_file(&csv)
        .unwrap()
        .compile()
        .unwrap();
    assert_eq!(bound.score_hash().unwrap(), compiled.score_hash().unwrap());
}

#[test]
fn quick_options_shape_the_spec() {
    let temps = sonarithm_numisona::examples::temperature().unwrap();
    let quick = Sonarithm::new()
        .quick()
        .data(temps)
        .x("day")
        .y("temp")
        .mark(Mark::Glide)
        .range_hz(300.0, 900.0)
        .concept("temperature")
        .name("Noon temperatures");
    let value: serde_json::Value = serde_json::from_str(quick.spec().unwrap().text()).unwrap();
    assert_eq!(value["tracks"][0]["mark"], "glide");
    assert_eq!(
        value["tracks"][0]["channels"]["pitch"]["range"],
        serde_json::json!({ "hz": [300.0, 900.0] })
    );
    assert_eq!(value["data"]["fields"]["temp"]["concept"], "temperature");
    assert_eq!(
        value["data"]["source"],
        serde_json::json!({ "kind": "dataset", "id": "main" })
    );
    let compiled = quick.compile().unwrap();
    let range = compiled.summary().tracks[0].pitch_range_hz.unwrap();
    assert_eq!(range, [300.0, 900.0]);
    assert_eq!(compiled.summary().tracks[0].glides, 1);
}

#[test]
fn quick_explains_what_it_cannot_map() {
    let snr = Sonarithm::new();
    assert!(matches!(snr.quick().compile(), Err(Error::NoData)));
    let fruit = sonarithm_numisona::examples::fruit().unwrap();
    let same = snr.quick().data(fruit.clone()).x("sold").y("sold").spec();
    assert!(matches!(same, Err(Error::Template(_))), "{same:?}");
    let text = snr.quick().data(fruit).x("fruit").y("sold").spec();
    let Err(err) = text else {
        panic!("a text field cannot be x")
    };
    assert!(err.to_string().contains("fruit"), "{err}");
}

#[test]
fn the_schema_is_the_published_one() {
    let published = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../schemas/sonarithm-spec-0.4.schema.json"),
    )
    .unwrap();
    assert_eq!(
        sonarithm::schema(SchemaKind::Spec).trim_end(),
        published.trim_end()
    );
}

const LIVE: &str = r#"{
    "specVersion": "0.1",
    "data": { "source": { "kind": "stream", "transport": "websocket", "url": "ws://localhost:9000" } },
    "substrate": { "time": { "field": "t" } },
    "tracks": [{ "id": "live", "mark": "tone", "channels": { "pitch": { "field": "v" } } }]
}"#;

/// A stream spec compiles against the window it is given (B06-T07): the newest rows the
/// stream holds, not the rows it has seen.
#[test]
fn a_stream_spec_compiles_against_the_window_it_is_given() {
    let csv = "t,v\n0,1\n1,2\n2,3\n3,4\n";
    let loaded = sonarithm::read_bytes(
        csv.as_bytes(),
        Format::Csv,
        "live.csv",
        &ReadOptions::default(),
    )
    .unwrap();
    let table = loaded.bundle.primary().unwrap();
    let mut stream = sonarithm::StreamTable::new(
        sonarithm_core::TableId(1),
        "live",
        table.schema().clone(),
        sonarithm::Capacity::rows(3),
    )
    .unwrap();
    for batch in table.batches() {
        stream.append(batch.clone()).unwrap();
    }
    let spec = Spec::from_json_str(LIVE).unwrap();
    let snr = Sonarithm::new();
    let window = stream.snapshot();
    let compiled = snr
        .compile_stream(&spec, &Datasets::new(), &window)
        .unwrap();
    assert_eq!(compiled.score().tracks[0].events.len(), 3);
    let recent = snr
        .compile_stream(&spec, &Datasets::new(), &window.within("t", 1.0))
        .unwrap();
    assert_eq!(recent.score().tracks[0].events.len(), 2);

    let Err(Error::Spec(diagnostics)) = snr.compile_with(&spec, &Datasets::new()) else {
        panic!("a stream spec needs a window")
    };
    assert!(!diagnostics.is_empty());
}

/// SDR-35, F-262: a Monitoring stream compiled through the whole pipeline has a bed as long
/// as its data and one earcon for its outlier, SONOTRACE's (RFC-0009 §3 amendment
/// 2026-12-26). The soundscape's own tests hand it a duration, so they cannot see this.
#[test]
fn sdr_35_a_monitoring_stream_sounds_its_bed_and_its_events() {
    // 40 rows, level but for a spike at row 20.
    let rows: Vec<String> = (0..40)
        .map(|t| format!("{t},{}", if t == 20 { 1_000 } else { t % 3 }))
        .collect();
    let csv = format!("t,v\n{}\n", rows.join("\n"));
    let loaded = sonarithm::read_bytes(
        csv.as_bytes(),
        Format::Csv,
        "live.csv",
        &ReadOptions::default(),
    )
    .unwrap();
    let table = loaded.bundle.primary().unwrap();
    let mut stream = sonarithm::StreamTable::new(
        sonarithm_core::TableId(1),
        "live",
        table.schema().clone(),
        sonarithm::Capacity::rows(100),
    )
    .unwrap();
    for batch in table.batches() {
        stream.append(batch.clone()).unwrap();
    }
    let monitoring = LIVE.replacen(
        r#""specVersion": "0.1","#,
        r#""specVersion": "0.1", "mode": "monitoring", "analysis": { "detect": ["outliers"] },"#,
        1,
    );
    let compiled = Sonarithm::new()
        .compile_stream(
            &Spec::from_json_str(monitoring).unwrap(),
            &Datasets::new(),
            &stream.snapshot(),
        )
        .unwrap();
    let score = compiled.score();
    let events = |id: &str| {
        score
            .tracks
            .iter()
            .find(|track| track.id.as_str() == id)
            .map(|track| track.events.as_slice())
            .unwrap_or_default()
    };

    let [ScoreEvent::Glide(bed)] = events("monitor-bed") else {
        panic!("one bed glide: {:?}", events("monitor-bed"))
    };
    let Some(ScoreEvent::Note(last)) = events("live").last() else {
        panic!("the data plays as notes")
    };
    assert!(bed.t0.0.abs() < 1e-9, "from the start: {}", bed.t0.0);
    assert!(
        (bed.t1.0 - (last.t.0 + last.dur.0)).abs() < 1e-9,
        "to the end of the data: {}",
        bed.t1.0
    );

    let earcons: Vec<_> = score
        .tracks
        .iter()
        .flat_map(|track| &track.events)
        .filter_map(|event| match event {
            ScoreEvent::Earcon(earcon) => Some((earcon.kind, earcon.src.map(|src| src.row))),
            _ => None,
        })
        .collect();
    assert_eq!(earcons, [(EarconKind::Stream, Some(20))]);
}

/// The bed of a Monitoring stream with the rows before `end`, of which it holds the newest
/// 30 (ten seconds), placed on the stream's timeline as live playback does (B06-T07).
fn live_bed(end: usize) -> sonarithm_core::Score {
    let rows: Vec<String> = (0..end).map(|t| format!("{t},{}", t % 3)).collect();
    let csv = format!("t,v\n{}\n", rows.join("\n"));
    let options = ReadOptions::default();
    let loaded = sonarithm::read_bytes(csv.as_bytes(), Format::Csv, "live.csv", &options).unwrap();
    let table = loaded.bundle.primary().unwrap();
    let mut stream = sonarithm::StreamTable::new(
        sonarithm_core::TableId(1),
        "live",
        table.schema().clone(),
        sonarithm::Capacity::rows(30),
    )
    .unwrap();
    for batch in table.batches() {
        for row in 0..batch.num_rows() {
            stream.append(batch.slice(row, 1)).unwrap();
        }
    }
    let monitoring = LIVE.replacen(
        r#""specVersion": "0.1","#,
        r#""specVersion": "0.1", "mode": "monitoring","#,
        1,
    );
    let window = stream.snapshot();
    let mut score = Sonarithm::new()
        .compile_stream(
            &Spec::from_json_str(monitoring).unwrap(),
            &Datasets::new(),
            &window,
        )
        .unwrap()
        .into_score();
    score.tracks.retain(|t| t.id.as_str() == "monitor-bed");
    // The default pace, 3 points per second (SDR-19).
    let first = u32::try_from(window.first_seq()).unwrap();
    score.offset(Seconds(f64::from(first) / 3.0));
    score
}

/// F-262, F-263: the bed of real live windows, a new one each second, is one unbroken sound:
/// the same as that of the first window for as long as it lasts, and as loud after it.
#[test]
fn sdr_35_the_bed_plays_on_through_real_live_windows() {
    let graph = |end| {
        let config = PlanConfig::new(SampleRate::HZ_48000);
        let plan = RenderPlan::build(&live_bed(end), &config).unwrap().plan;
        Graph::new(plan, GraphConfig::new(480))
    };
    // From 4 s; the first window ends at 10 s, and window `k` starts at `k` seconds.
    let heard = |windows: usize| {
        let (mut control, mut audio) = realtime(graph(30));
        control.send(Command::Seek(Frames(4 * 48_000)));
        control.send(Command::Play);
        let mut out = vec![0.0; 2 * 480];
        let mut heard = Vec::new();
        for second in 0..8 {
            if (1..=windows).contains(&second) {
                control
                    .swap(graph(30 + 3 * second))
                    .map_err(|_| "ring full")
                    .unwrap();
            }
            for _ in 0..100 {
                audio.process(&mut out, None);
                heard.extend(out.iter().step_by(2));
            }
        }
        heard
    };
    let (alone, live) = (heard(0), heard(3));
    let peak = |samples: &[f32]| samples.iter().fold(0.0_f32, |most, s| most.max(s.abs()));
    let loud = peak(&alone);
    assert!(loud > 1e-3, "the bed is audible: {loud}");
    // Up to the release of the first window's bed.
    let apart = alone
        .iter()
        .zip(&live)
        .take(5 * 48_000)
        .fold(0.0_f32, |most, (a, b)| most.max((a - b).abs()));
    assert!(
        apart < 0.01 * loud,
        "the windows changed the bed by {apart}, against a peak of {loud}"
    );
    // The last window's bed goes on when the first one's has ended, at 6 s.
    let after = peak(&live[6 * 48_000 + 4_800..7 * 48_000]);
    assert!((0.9..1.1).contains(&(after / loud)), "{after} after {loud}");
}

/// SDR-10 through the facade: AXONOTE joins a Presentation compile with `music.quantize`
/// and reports the resolution lost (C04-T02); the same spec without `music` has no AXONOTE.
#[test]
fn sdr_10_presentation_quantizes_through_the_facade() {
    let quantized = TEMPS.replacen(
        r#""specVersion": "0.1","#,
        r#""specVersion": "0.2", "mode": "presentation", "music": { "quantize": { "scale": "C major" } },"#,
        1,
    );
    let compiled = Sonarithm::new()
        .compile(&Spec::from_json_str(&quantized).unwrap())
        .unwrap();
    assert!(compiled.summary().engines.contains_key("axonote"));
    assert!(codes(compiled.diagnostics()).contains(&"SNR-ENG-501".to_owned()));
    let plain = Sonarithm::new().compile(&temps()).unwrap();
    assert!(!plain.summary().engines.contains_key("axonote"));
}

/// The compiler's pass order (05 §2, ADR-0032): the shapers, the `instruments` check, then
/// the lint pass on the finished Score. A quantized Presentation compile with loudness
/// carrying data gets both reports, quantization first, and the lint pass leaves no trace
/// in the Score.
#[test]
fn quantization_and_the_lint_pass_both_report_and_lint_comes_last() {
    let spec = TEMPS
        .replacen(
            r#""specVersion": "0.1","#,
            r#""specVersion": "0.2", "mode": "presentation", "music": { "quantize": { "scale": "C major" } },"#,
            1,
        )
        .replacen(
            r#""pitch": { "field": "temp" }"#,
            r#""pitch": { "field": "temp" }, "loudness": { "field": "temp" }"#,
            1,
        );
    let compiled = Sonarithm::new()
        .compile(&Spec::from_json_str(&spec).unwrap())
        .unwrap();
    let codes = codes(compiled.diagnostics());
    let at = |code: &str| codes.iter().position(|c| c == code);
    let quantized = at("SNR-ENG-501").unwrap();
    let linted = at("SNR-LINT-003").unwrap();
    assert!(quantized < linted, "{codes:?}");
    let engines = compiled.summary().engines;
    assert!(engines.contains_key("axonote") && !engines.contains_key("echometric"));
}

/// A quick start on a CSV whose columns are named as people name them: the track's ID is made
/// valid, and what is said and shown keeps the column's own name.
#[test]
fn quick_plays_a_column_of_any_name() {
    for (y, id) in [
        ("Temp (°C)", "Temp-C"),
        ("co2 ppm", "co2-ppm"),
        ("2nd", "track-2nd"),
        ("123", "track-123"),
        ("温度", "track-3732e264"),
    ] {
        let csv = format!("Day no.,{y}\n1,2\n2,3\n3,5\n");
        let options = ReadOptions::default();
        let loaded = sonarithm::read_bytes(csv.as_bytes(), Format::Csv, "t.csv", &options).unwrap();
        let compiled = Sonarithm::builder()
            .with_default_engines()
            .with_navigation()
            .build()
            .unwrap()
            .quick()
            .data(loaded.bundle)
            .x("Day no.")
            .y(y)
            .compile()
            .unwrap_or_else(|err| panic!("{y}: {err}"));
        assert_eq!(compiled.score().tracks[0].id.as_str(), id);
        let tree = compiled.nav().unwrap();
        let series = tree.series().next().unwrap();
        assert_eq!(tree.node(series).unwrap().label.as_deref(), Some(y));
        // What is read out has the column's name, never the ID made from it.
        assert_eq!(compiled.track_name(id), y);
        let text = compiled.describe().to_string();
        assert!(text.contains(&format!("{y}: 3 tones")), "{text}");
        assert!(text.contains(&format!("Maximum of {y}:")), "{text}");
        assert!(!text.contains(id) || y.contains(id), "{text}");
    }
}

/// C05-T05, PB-10: a build for a host that only plays keeps no data after a compile, and
/// says so; its Score is the same, and what it can still describe is L1.
#[test]
fn pb_10_a_build_without_data_keeps_none_of_it() {
    let keeping = Sonarithm::new().compile(&temps()).unwrap();
    let dropping = Sonarithm::builder()
        .with_default_engines()
        .without_data()
        .build()
        .unwrap()
        .compile(&temps())
        .unwrap();
    assert!(keeping.keeps_data() && !dropping.keeps_data());
    assert_eq!(
        keeping.score_hash().unwrap(),
        dropping.score_hash().unwrap()
    );
    let description = dropping.describe();
    assert_eq!(description.l1[0], keeping.describe().l1[0]);
    assert_eq!(description.l2, [] as [String; 0]);
}

/// A mean of the rows a filter keeps is not taken for the mean of the file: L1 says what was
/// done to the data, in the spec's `transform` and in a track's own `filter`.
#[test]
fn descriptions_say_what_was_done_to_the_data() {
    let spec = |transform: serde_json::Value, filter: serde_json::Value| {
        let mut spec: serde_json::Value = serde_json::from_str(TEMPS).unwrap();
        spec["transform"] = transform;
        if !filter.is_null() {
            spec["tracks"][0]["filter"] = filter;
        }
        let spec = Spec::from_json_str(spec.to_string()).unwrap();
        Sonarithm::new().compile(&spec).unwrap().describe()
    };
    let plain = spec(serde_json::json!([]), serde_json::Value::Null);
    assert!(
        !plain.to_string().contains("those of the source"),
        "{plain}"
    );

    let filtered = spec(
        serde_json::json!([{ "op": "filter", "expr": "temp > 8" }]),
        serde_json::Value::Null,
    );
    let has = |description: &sonarithm::Description, line: &str| {
        assert!(
            description.l1.iter().any(|l| l == line),
            "{line}\n{description}"
        );
    };
    has(
        &filtered,
        "The values described are those after 1 data step, not those of the source.",
    );
    has(
        &filtered,
        "Step 1: only the rows where temp > 8 are kept, 2 of 3.",
    );
    assert!(
        filtered.to_string().contains("temps: 2 values."),
        "{filtered}"
    );

    let own = spec(
        serde_json::json!([]),
        serde_json::json!({ "expr": "temp > 8" }),
    );
    has(
        &own,
        "temps: only the rows where temp > 8 are played and described.",
    );
    assert!(own.to_string().contains("temps: 2 values."), "{own}");
}

/// Without an x axis a value is placed by its row as the app's table numbers it, from 1; the
/// fact's own rows count from 0.
#[test]
fn rows_in_the_text_count_from_one_and_in_the_facts_from_zero() {
    let spec = r#"{ "specVersion": "0.4",
      "data": { "source": { "kind": "inline", "values": [ { "y": 2 }, { "y": 9 }, { "y": 4 } ] } },
      "tracks": [{ "id": "y", "mark": "tone", "channels": { "pitch": { "field": "y" } } }] }"#;
    let compiled = Sonarithm::new()
        .compile(&Spec::from_json_str(spec).unwrap())
        .unwrap();
    let text = compiled.describe().to_string();
    assert!(text.contains("Maximum of y: 9 at row 2"), "{text}");
    let facts = compiled.facts();
    let maximum = facts
        .facts
        .iter()
        .find(|fact| fact.kind == sonarithm::FactKind::Maximum)
        .unwrap();
    assert_eq!((maximum.rows[0].start, maximum.rows[0].end), (1, 2));
}

/// AGENTS rule 9: neither the text nor the facts hold a path.
#[test]
fn descriptions_and_facts_never_hold_a_path() {
    let dir = tmp("describe-paths");
    std::fs::write(dir.join("t.csv"), "x,y\n1,2\n2,4\n").unwrap();
    let path = dir.join("unnamed.spec.json");
    let spec = r#"{ "specVersion": "0.4",
      "data": { "source": { "kind": "file", "path": "t.csv" } },
      "substrate": { "time": { "field": "x" } },
      "tracks": [{ "id": "y", "mark": "tone", "channels": { "pitch": { "field": "y" } } }] }"#;
    std::fs::write(&path, spec).unwrap();
    let compiled = Sonarithm::new()
        .compile(&Spec::from_file(&path).unwrap())
        .unwrap();
    let text = compiled.describe().to_string();
    assert!(text.starts_with("unnamed.spec.json: 1 series"), "{text}");
    let facts = serde_json::to_string(&compiled.facts()).unwrap();
    for told in [&text, &facts] {
        assert!(!told.contains("describe-paths"), "{told}");
        assert!(!told.contains('\\'), "{told}");
    }
}

/// RFC-0001 §7: the spec chooses the levels; without L1 and L2 there is no text, and the
/// facts are still there.
#[test]
fn a11y_02_the_description_has_the_levels_the_spec_asks_for() {
    let with = |levels: serde_json::Value| {
        let mut spec: serde_json::Value = serde_json::from_str(TEMPS).unwrap();
        spec["analysis"] = serde_json::json!({ "describe": { "levels": levels } });
        Sonarithm::new()
            .compile(&Spec::from_json_str(spec.to_string()).unwrap())
            .unwrap()
    };
    let l2 = with(serde_json::json!(["L2"])).describe();
    assert!(l2.l1.is_empty() && !l2.l2.is_empty(), "{l2}");
    let none = with(serde_json::json!(["L3"]));
    assert_eq!(none.describe(), sonarithm::Description::default());
    assert_ne!(none.facts().facts, []);
}
