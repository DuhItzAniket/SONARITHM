// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! C05-T06: questions about a compiled Score's series, as `sonarithm query` and the app
//! core's query menu ask them (keyboard §7, FR-082; A11Y-22, A11Y-24; AGENTS rule 7).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_precision_loss,
    reason = "integration test; clippy treats its helpers as non-test code, and rows are few"
)]

use std::path::PathBuf;

use serde_json::{Value, json};
use sonarithm::query::{
    Answer, Measure, QueryError, Question, Statistic, Unavailable, XType, XValue,
};
use sonarithm::{Compiled, Sonarithm, Spec};
use sonarithm_core::nav::NavKind;

fn compile(spec: &Spec) -> Compiled {
    Sonarithm::builder()
        .with_default_engines()
        .with_navigation()
        .build()
        .unwrap()
        .compile(spec)
        .unwrap_or_else(|err| panic!("{}: {err}", spec.name()))
}

/// `values` with `fields` declared, `y` as pitch along `x`.
fn series(values: &Value, fields: &Value) -> Compiled {
    compile(&Spec::from_value(&json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "inline", "values": values }, "fields": fields },
        "substrate": { "time": { "field": "x" } },
        "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "y" } } }]
    })))
}

fn ask(compiled: &Compiled, question: &Question) -> Answer {
    let queries = compiled.queries().unwrap();
    queries.ask(queries.series()[0], question).unwrap()
}

fn rows(answer: &Answer) -> Vec<(u64, u64)> {
    answer.rows.iter().map(|r| (r.start, r.end)).collect()
}

/// The C05-T06 acceptance: over every series of the gallery, the table's extremes and range
/// are the ones the chart explorer moves to, and each answer cites its rows.
#[test]
fn the_tables_answers_are_the_explorers_for_every_gallery_series() {
    let gallery = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/specs");
    let mut specs: Vec<PathBuf> = std::fs::read_dir(gallery)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().ends_with(".spec.json"))
        .collect();
    specs.sort();
    let mut asked = 0;
    for path in specs {
        let compiled = compile(&Spec::from_file(&path).unwrap());
        let tree = compiled.nav().unwrap();
        let queries = compiled.queries().unwrap();
        for id in queries.series() {
            let NavKind::Series(node) = &tree.node(id).unwrap().kind else {
                panic!("a series");
            };
            let at = format!("{}, {}", path.display(), node.track);
            let range = node.range.unwrap();
            let points: Vec<_> = tree
                .points(id)
                .into_iter()
                .filter_map(|p| match &tree.node(p).unwrap().kind {
                    NavKind::Point(point) => Some(point),
                    _ => None,
                })
                .collect();
            for question in Question::ALL {
                let answer = queries.ask(id, &question).unwrap();
                assert!(!answer.text.is_empty(), "{at}: {question:?}");
                assert_eq!(
                    answer.rows.is_empty(),
                    answer.value.is_none(),
                    "{at}: an answer cites its rows: {answer:?}"
                );
                assert_eq!(answer.count + answer.missing, points.len() as u64, "{at}");
                let extreme = match question {
                    Question::Minimum => range.min,
                    Question::Maximum => range.max,
                    Question::Range => {
                        assert_eq!(answer.range, Some([range.min, range.max]), "{at}");
                        continue;
                    }
                    _ => continue,
                };
                assert_eq!(answer.value, Some(extreme), "{at}");
                // Every point with the value is cited, and the one the words name is one.
                let holding: Vec<u64> = {
                    let mut rows: Vec<u64> = points
                        .iter()
                        .filter(|p| p.value == Some(extreme))
                        .map(|p| p.row.row)
                        .collect();
                    rows.sort_unstable();
                    rows
                };
                let cited: Vec<u64> = answer.rows.iter().flat_map(|r| r.start..r.end).collect();
                assert_eq!(cited, holding, "{at}");
                assert!(
                    points
                        .iter()
                        .any(|p| p.x == answer.x && p.value == answer.value),
                    "{at}: {answer:?}"
                );
                asked += 1;
            }
        }
    }
    assert!(asked >= 10, "the gallery has series: {asked}");
}

/// AGENTS rule 7: an answer over estimates says so, in its words and in its numbers, and one
/// over exact values does not.
#[test]
fn answers_over_estimates_are_qualified() {
    let data = json!([
        { "x": 0, "y": 1.0, "__snr_prov": "exact" },
        { "x": 1, "y": 2.5, "__snr_prov": "cv_estimate", "__snr_conf": 0.75 },
        { "x": 2, "y": 1.5, "__snr_prov": "exact" }
    ]);
    let compiled = series(&data, &json!({}));
    for question in Question::ALL {
        let answer = ask(&compiled, &question);
        assert_eq!(answer.estimated, 1, "{question:?}");
        // The minimum is an exact value and is stated plainly; the mode has no value.
        let plain = answer.value.is_none() || question == Question::Minimum;
        assert_eq!(!answer.text.contains("estimated"), plain, "{}", answer.text);
    }
    let at = |x: &str| ask(&compiled, &Question::ValueAt(x.to_owned()));
    assert_eq!(at("1").estimated, 1);
    assert!(at("1").text.contains("estimated"), "{}", at("1").text);
    assert_eq!(at("2").estimated, 0);
    assert!(!at("2").text.contains("estimated"), "{}", at("2").text);
}

/// A11Y-24: the rows are the table's, whatever order the points play in.
#[test]
fn a11y_24_answers_cite_the_tables_rows() {
    let data = json!([
        { "x": 3, "y": 5.0 }, { "x": 1, "y": 2.0 }, { "x": 2, "y": null },
        { "x": 5, "y": 5.0 }, { "x": 4, "y": 9.0 }
    ]);
    let compiled = series(&data, &json!({}));
    let maximum = ask(&compiled, &Question::Maximum);
    assert_eq!((maximum.value, rows(&maximum)), (Some(9.0), vec![(4, 5)]));
    assert_eq!(maximum.x, Some(XValue::Number(4.0)));
    let median = ask(&compiled, &Question::Statistic(Statistic::Median));
    assert_eq!(median.value, Some(5.0));
    assert_eq!(rows(&median), [(0, 1), (3, 4)]);
    let mean = ask(&compiled, &Question::Statistic(Statistic::Mean));
    assert_eq!((mean.value, mean.missing), (Some(5.25), 1));
    assert_eq!(rows(&mean), [(0, 2), (3, 5)], "not the row without a value");
    let range = ask(&compiled, &Question::Range);
    assert_eq!(range.range, Some([2.0, 9.0]));
    assert_eq!(rows(&range), [(1, 2), (4, 5)]);
    let nearest = ask(&compiled, &Question::ValueAt("4.4".to_owned()));
    assert_eq!((nearest.value, rows(&nearest)), (Some(9.0), vec![(4, 5)]));
    let gap = ask(&compiled, &Question::ValueAt("2".to_owned()));
    assert_eq!(gap.unavailable, Some(Unavailable::NoValues));
    assert_eq!((gap.missing, rows(&gap)), (1, vec![(2, 3)]));
}

/// The spec's own `type` for a field wins over what the data suggests (03 §3), so a declared
/// ordinal field has a mode, and temperatures in °C have no sum (keyboard §7).
#[test]
fn keyboard_7_the_specs_field_type_and_unit_decide_the_mode_and_the_sum() {
    let data = json!([
        { "x": 1, "y": 3 }, { "x": 2, "y": 4 }, { "x": 3, "y": 3 }, { "x": 4, "y": 5 }
    ]);
    let mode = Question::Statistic(Statistic::Mode);
    let sum = Question::Statistic(Statistic::Sum);
    let plain = series(&data, &json!({ "y": { "type": "quantitative" } }));
    assert_eq!(
        ask(&plain, &mode).unavailable,
        Some(Unavailable::NotMeaningful)
    );
    assert_eq!(ask(&plain, &sum).value, Some(15.0));
    let ordinal = series(&data, &json!({ "y": { "type": "ordinal" } }));
    let answer = ask(&ordinal, &mode);
    assert_eq!(
        (answer.value, rows(&answer)),
        (Some(3.0), vec![(0, 1), (2, 3)])
    );
    let celsius = series(&data, &json!({ "y": { "unit": "°C" } }));
    let answer = ask(&celsius, &sum);
    assert_eq!(answer.unavailable, Some(Unavailable::NotAdditive));
    assert_eq!(answer.measure, Measure::Interval);
}

/// An x is asked for as the x field writes it: a date, a category, or the point's position.
#[test]
fn a_value_is_found_at_a_date_a_category_and_a_position() {
    let dates = series(
        &json!([{ "x": "2026-01-01", "y": 1.5 }, { "x": "2026-01-08", "y": 2.5 }]),
        &json!({}),
    );
    let answer = ask(&dates, &Question::ValueAt("2026-01-07".to_owned()));
    assert_eq!(
        (answer.value, answer.x_type),
        (Some(2.5), Some(XType::Date))
    );
    let queries = dates.queries().unwrap();
    assert!(matches!(
        queries.ask(queries.series()[0], &Question::ValueAt("soon".to_owned())),
        Err(QueryError::UnreadableX { .. })
    ));

    let bars = compile(&Spec::from_value(&json!({
        "specVersion": "0.1",
        "data": {
            "source": { "kind": "inline", "values": [
                { "town": "Ayr", "y": 4 }, { "town": "Wick", "y": 6 } ] },
            "fields": { "town": { "role": "category" } }
        },
        "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "y" } } }]
    })));
    let answer = ask(&bars, &Question::ValueAt("wick".to_owned()));
    assert_eq!(answer.value, Some(6.0));
    let nowhere = ask(&bars, &Question::ValueAt("Rome".to_owned()));
    assert_eq!(nowhere.unavailable, Some(Unavailable::NotFound));
    assert!(nowhere.rows.is_empty() && !nowhere.text.is_empty());
}

/// Without an x field a point is named by its position among all the points: it was "3 of 1".
#[test]
fn a_point_without_an_x_is_named_by_its_position() {
    let compiled = compile(&Spec::from_value(&json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "inline", "values": [
            { "y": 1.5 }, { "y": 0.5 }, { "y": 7.5 }, { "y": 2.5 } ] } },
        "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "y" } } }]
    })));
    let maximum = ask(&compiled, &Question::Maximum);
    assert_eq!(maximum.text, "Maximum of y: 7.5 at 3 of 4");
    let third = ask(&compiled, &Question::ValueAt("3".to_owned()));
    assert_eq!(third.value, Some(7.5));
}

/// A series is found by its track, its field or its label; an unknown name lists what there
/// is, and a compile without navigation says what it lacks.
#[test]
fn series_are_found_by_name() {
    let spec = Spec::from_value(&json!({
        "specVersion": "0.1",
        "data": {
            "source": { "kind": "inline", "values": [
                { "x": 1, "a": 1, "b": 5 }, { "x": 2, "a": 2, "b": 4 } ] },
            "fields": { "b": { "label": "Rainfall" } }
        },
        "substrate": { "time": { "field": "x" } },
        "tracks": [
            { "id": "one", "mark": "tone", "channels": { "pitch": { "field": "a" } } },
            { "id": "two", "mark": "tone", "channels": { "pitch": { "field": "b" } } },
            { "id": "three", "mark": "glide", "channels": { "pitch": { "field": "b" } } }
        ]
    }));
    let compiled = compile(&spec);
    let queries = compiled.queries().unwrap();
    let all = queries.series();
    assert_eq!(queries.named("two").unwrap(), [all[1]]);
    assert_eq!(queries.named("b").unwrap(), all[1..]);
    assert_eq!(queries.named("Rainfall").unwrap(), all[1..]);
    let unknown = queries.named("c").unwrap_err().to_string();
    assert_eq!(
        unknown,
        "no series is called `c`; the spec has `one`, `two`, `three`"
    );
    let without = Sonarithm::new().compile(&spec).unwrap();
    assert_eq!(without.queries().unwrap_err(), QueryError::NoNavigation);
}
