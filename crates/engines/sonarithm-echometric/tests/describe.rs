// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! C05-T05: deterministic L1 and L2 descriptions. Snapshots per template and dataset; every
//! number in a text is a number of its fact list; what rests on estimates or computed values
//! says so; every line is one catalogue message; and what the outlier detector never judges
//! is said.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::fmt::Write as _;
use std::path::PathBuf;

use proptest::prelude::*;
use serde_json::{Value, json};
use sonarithm_compiler::{Compiled, Compiler, Failure, Inputs, Platform};
use sonarithm_core::engine::CancelToken;
use sonarithm_data::DataBundle;
use sonarithm_echometric::Echometric;
use sonarithm_echometric::describe::{
    Described, Description, Fact, FactKind, FactList, Level, QuantityKind, Writer, facts,
};
use sonarithm_i18n::{Localizer, PSEUDO_LOCALE, check_pseudo};
use sonarithm_numisona::Numisona;
use sonarithm_numisona::examples;
use sonarithm_numisona::templates::TEMPLATES;

type Output = (Compiled, Inputs<DataBundle>);

fn compile_on(platform: &Platform, spec: &str) -> Output {
    let numisona = Numisona::new();
    let echometric = Echometric;
    let compiler: Compiler<DataBundle> =
        Compiler::new(&[platform, &numisona, &echometric]).unwrap();
    match compiler.compile_with_inputs(spec, &CancelToken::new()) {
        Ok(output) => output,
        Err(Failure::Invalid(diagnostics)) => {
            let lines: Vec<String> = diagnostics
                .iter()
                .filter(|d| d.is_error())
                .map(ToString::to_string)
                .collect();
            panic!("{}\n{spec}", lines.join("\n"))
        }
        Err(other) => panic!("{other:?}"),
    }
}

fn compile(spec: &Value) -> Output {
    compile_on(&Platform::new(), &spec.to_string())
}

fn list((compiled, inputs): &Output) -> FactList {
    facts(&Described {
        spec: &inputs.spec,
        title: "test",
        score: &compiled.score,
        data: Some(&inputs.data),
        annotations: &compiled.annotations,
        fields: &inputs.analyzed_fields(),
        experiments: &compiled.experiments,
    })
}

const BOTH: [Level; 2] = [Level::L1, Level::L2];

fn english() -> Localizer {
    Localizer::new("en-US").unwrap()
}

fn words(list: &FactList) -> Description {
    Writer::new(&english()).describe(list, &BOTH).unwrap()
}

/// `ys` over x = 0, 1, …, with an optional provenance class and confidence per row.
fn spec(ys: &[Option<f64>], marks: &[(&str, Option<f64>)], detect: &Value) -> Value {
    let rows: Vec<Value> = ys
        .iter()
        .enumerate()
        .map(|(i, y)| {
            let mut row = json!({ "day": i, "co2": y });
            if let Some((class, confidence)) = marks.get(i) {
                row["__snr_prov"] = json!(class);
                // Only where there is one: a column of nothing but nulls is read as text.
                if let Some(confidence) = confidence {
                    row["__snr_conf"] = json!(confidence);
                }
            }
            row
        })
        .collect();
    json!({
        "specVersion": "0.4",
        "name": "Air",
        "data": {
            "source": { "kind": "inline", "values": rows },
            "fields": { "day": { "label": "Day" }, "co2": { "unit": "°C", "label": "Reading" } }
        },
        "substrate": { "time": { "field": "day" } },
        "tracks": [{ "id": "co2", "mark": "tone", "channels": { "pitch": { "field": "co2" } } }],
        "analysis": { "detect": detect }
    })
}

/// Every template on every example dataset it can bind.
fn template_outputs() -> Vec<(&'static str, &'static str, Output)> {
    let datasets = examples::all().unwrap();
    let mut out = Vec::new();
    for template in &TEMPLATES {
        for (name, bundle) in &datasets {
            let Ok(bindings) = template.bind(bundle.primary().unwrap()) else {
                continue;
            };
            let source = json!({ "kind": "dataset", "id": "main" });
            let spec = template.apply(bundle, &bindings, &source).unwrap();
            let platform = Platform::new().with_dataset("main", bundle.clone());
            out.push((template.id, *name, compile_on(&platform, &spec.to_string())));
        }
    }
    out
}

/// The five specs of the examples gallery, by file name.
fn gallery_outputs() -> Vec<(String, Output)> {
    let specs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/specs");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&specs)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().ends_with(".spec.json"))
        .collect();
    paths.sort();
    let platform = Platform::with_base_dir(&specs);
    paths
        .iter()
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(path).unwrap();
            (name, compile_on(&platform, &text))
        })
        .collect()
}

/// A series with an outlier, a change of level and a period, and every detector.
fn detected() -> Output {
    let ys: Vec<Option<f64>> = (0..60)
        .map(|i| {
            let level = if i < 30 { 10.0 } else { 30.0 };
            let wave = [0.0, 1.0, 2.0, 1.0][i % 4];
            Some(if i == 12 { 60.0 } else { level + wave })
        })
        .collect();
    compile(&spec(
        &ys,
        &[],
        &json!([
            "extrema",
            "outliers",
            "changepoints",
            "periodicity",
            "trend-segments"
        ]),
    ))
}

/// C05-T05 acceptance: a snapshot per template and dataset.
#[test]
fn every_template_describes_every_dataset_it_fits() {
    for template in &TEMPLATES {
        let mut text = String::new();
        for (id, dataset, output) in template_outputs() {
            if id == template.id {
                write!(text, "# {dataset}\n{}\n", words(&list(&output))).unwrap();
            }
        }
        insta::assert_snapshot!(format!("template_{}", template.id), text);
    }
}

#[test]
fn the_gallery_is_described() {
    for (name, output) in gallery_outputs() {
        let name = name.trim_end_matches(".spec.json").to_owned();
        insta::assert_snapshot!(name, words(&list(&output)).to_string());
    }
}

#[test]
fn what_the_detectors_found_is_described() {
    let list = list(&detected());
    insta::assert_snapshot!("detectors", words(&list).to_string());
    // The method and its thresholds stand beside what rests on them (RFC-0009 §1).
    for fact in &list.facts {
        let rests_on_a_threshold = matches!(
            fact.kind,
            FactKind::Trend
                | FactKind::LargestChange
                | FactKind::Outliers
                | FactKind::Outlier
                | FactKind::OutlierEnds
                | FactKind::ChangePoints
                | FactKind::ChangePoint
                | FactKind::Period
        );
        assert_eq!(rests_on_a_threshold, !fact.method.is_empty(), "{fact:?}");
    }
}

/// The numbers written in `line`, without those in the names from the data.
fn numbers_in(line: &str, fact: &Fact) -> Vec<f64> {
    let mut line = line.to_owned();
    for name in fact.names.values() {
        line = line.replace(name.as_str(), " ");
    }
    let mut out = Vec::new();
    let mut token = String::new();
    for c in line.chars().chain([' ']) {
        if c.is_ascii_digit() || matches!(c, '-' | '.' | ',') {
            token.push(c);
            continue;
        }
        let number = token.trim_end_matches(['.', ',', '-']).replace(',', "");
        token.clear();
        if number.contains(|c: char| c.is_ascii_digit()) {
            out.push(
                number
                    .parse()
                    .unwrap_or_else(|_| panic!("{number:?} in {line:?}")),
            );
        }
    }
    out
}

/// Whether `written` is one of the fact's numbers, rounded to the digits it is written with.
fn is_a_fact(written: f64, fact: &Fact) -> bool {
    fact.quantities().any(|q| {
        let half = 0.5 / sonarithm_core::math::pow(10.0, f64::from(q.digits));
        let slack = q.value.abs() * 1e-12;
        (written - q.value).abs() <= half + slack
    })
}

fn assert_only_facts(list: &FactList) {
    let localizer = english();
    let writer = Writer::new(&localizer);
    for fact in &list.facts {
        // The author's own words are not checked: their numbers are the author's.
        if fact.kind == FactKind::Author {
            continue;
        }
        let line = writer.line(fact).unwrap();
        for written in numbers_in(&line, fact) {
            // F-207's sentence and "changes direction once" have no digits, so every digit
            // must come from the fact.
            assert!(is_a_fact(written, fact), "{written} in {line:?}: {fact:?}");
        }
        for quantity in fact.quantities() {
            assert!(quantity.value.is_finite(), "{fact:?}");
        }
    }
}

const CLASSES: [&str; 8] = [
    "exact",
    "vector",
    "user_edited",
    "derived",
    "synthetic",
    "cv_estimate",
    "ml_estimate",
    "cloud_estimate",
];

proptest! {
    #![proptest_config(ProptestConfig { cases: 96, ..ProptestConfig::default() })]

    /// C05-T05 acceptance: every number in the text is in the fact list; a line about a
    /// value that is not stated plainly has a qualifier; and the same input gives the same
    /// text.
    #[test]
    fn a11y_02_every_number_in_the_text_is_a_fact(
        rows in prop::collection::vec(
            (prop::option::weighted(0.9, -1e4_f64..1e4), 0_usize..8, prop::option::of(0.0_f64..=1.0)),
            2..40,
        ),
        scale in prop::sample::select(vec![1e-6, 1e-3, 1.0, 1e3]),
    ) {
        prop_assume!(rows.iter().any(|(y, _, _)| y.is_some()));
        let ys: Vec<Option<f64>> = rows.iter().map(|(y, _, _)| y.map(|y| y * scale)).collect();
        let marks: Vec<(&str, Option<f64>)> = rows
            .iter()
            .map(|&(_, class, confidence)| {
                (CLASSES[class], confidence.filter(|_| CLASSES[class].ends_with("_estimate")))
            })
            .collect();
        let output = compile(&spec(&ys, &marks, &json!(["outliers", "changepoints", "periodicity"])));
        let list = list(&output);
        assert_only_facts(&list);
        prop_assert_eq!(words(&list), words(&self::list(&output)));

        // Rule 7, from the rows themselves: a fact that cites a row which is not stated
        // plainly has a qualifier, and its line says it.
        for fact in list.facts.iter().filter(|f| f.level == Level::L2) {
            if fact.kind == FactKind::LowestConfidence {
                continue; // It is about confidence itself.
            }
            let cites = fact.rows.iter().flat_map(|r| r.start..r.end).any(|row| {
                usize::try_from(row).is_ok_and(|row| rows[row].1 > 2)
            });
            prop_assert!(!cites || fact.qualifier.is_some(), "{:?}", fact);
            if fact.qualifier.is_some() {
                let line = Writer::new(&english()).line(fact).unwrap();
                prop_assert!(
                    ["estimated", "derived", "synthetic"].iter().any(|word| line.contains(word)),
                    "{}", line
                );
            }
        }
    }
}

#[test]
fn a11y_02_the_shipped_designs_state_only_facts() {
    for (_, _, output) in template_outputs() {
        assert_only_facts(&list(&output));
    }
    for (_, output) in gallery_outputs() {
        assert_only_facts(&list(&output));
    }
    assert_only_facts(&list(&detected()));
}

/// The text of a series whose third value has `class`.
fn with_class(class: &str, confidence: Option<f64>) -> Description {
    let ys = [4.0, 6.0, 9.0, 5.0].map(Some);
    let marks = [
        ("exact", None),
        ("exact", None),
        (class, confidence),
        ("exact", None),
    ];
    words(&list(&compile(&spec(&ys, &marks, &json!([])))))
}

/// 03 §4 rule 3, AGENTS rule 7: plain numbers for `exact`, `vector` and `user_edited`
/// values only; every other class is named, also at confidence 1.
#[test]
fn only_exact_vector_and_user_edited_values_are_stated_plainly() {
    let plain = with_class("exact", None);
    assert_eq!(with_class("vector", None), plain);
    assert_eq!(with_class("user_edited", None), plain);
    for (class, confidence, one, some) in [
        (
            "derived",
            None,
            "derived from other values",
            "1 of 4 values derived from other values",
        ),
        ("synthetic", None, "synthetic", "1 of 4 values synthetic"),
        (
            "cv_estimate",
            Some(0.8),
            "estimated from a chart image, confidence 0.80",
            "1 of 4 values estimated from a chart image, median confidence 0.80",
        ),
        (
            "ml_estimate",
            Some(1.0),
            "estimated by a machine-learning model, confidence 1.00",
            "1 of 4 values estimated by a machine-learning model, median confidence 1.00",
        ),
        (
            "cloud_estimate",
            None,
            "estimated by a cloud model",
            "1 of 4 values estimated by a cloud model",
        ),
    ] {
        let text = with_class(class, confidence);
        let line = |start: &str| {
            text.l2
                .iter()
                .find(|line| line.starts_with(start))
                .unwrap_or_else(|| panic!("no {start:?} in {text}"))
                .clone()
        };
        assert!(line("Maximum").ends_with(&format!(", {one}.")), "{text}");
        assert!(line("Mean").ends_with(&format!("; {some}.")), "{text}");
        assert!(line("co2: ").ends_with(&format!("; {some}.")), "{text}");
        // The smallest value is exact, and says so by saying nothing.
        assert_eq!(line("Minimum"), plain.l2[1], "{class}");
    }
}

/// #507, F-207: what the `outliers` detector never looks at is said with its result, also
/// when it found nothing, and never when the spec did not ask for it.
#[test]
fn f_207_descriptions_say_that_the_ends_are_not_judged_for_outliers() {
    const ENDS: &str = "The first and last values of a series are never judged as outliers.";
    let line: Vec<Option<f64>> = (0..20).map(|i| Some(f64::from(i))).collect();
    let mut spike = line.clone();
    spike[9] = Some(90.0);
    // An end value that is far off is not found, and the text says why.
    let mut end = line.clone();
    end[19] = Some(90.0);
    for (ys, found) in [
        (&spike, "1 outlier found in co2."),
        (&line, "No outliers found in co2."),
        (&end, "No outliers found in co2."),
    ] {
        let text = words(&list(&compile(&spec(ys, &[], &json!(["outliers"])))));
        assert!(text.l2.iter().any(|l| l == found), "{text}");
        assert_eq!(text.l2.iter().filter(|l| *l == ENDS).count(), 1, "{text}");
    }
    let unasked = words(&list(&compile(&spec(&spike, &[], &json!(["extrema"])))));
    assert!(!unasked.to_string().contains("utlier"), "{unasked}");
    // Too few values to judge is not "none found".
    let few = [1.0, 9.0, 2.0].map(Some);
    let few = words(&list(&compile(&spec(&few, &[], &json!(["outliers"])))));
    assert!(!few.to_string().contains("No outliers"), "{few}");
    assert!(
        few.to_string()
            .contains("too few values to look for outliers"),
        "{few}"
    );
}

/// NFR-09: every line is exactly one catalogue message, with no text from the code.
#[test]
fn nfr_09_every_line_passes_the_pseudo_locale_check() {
    let localizer = Localizer::new(PSEUDO_LOCALE).unwrap();
    let mut outputs: Vec<Output> = template_outputs().into_iter().map(|(_, _, o)| o).collect();
    outputs.extend(gallery_outputs().into_iter().map(|(_, o)| o));
    outputs.push(detected());
    let ys = [Some(4.0), None, Some(9.0), Some(5.0), Some(6.0)];
    let marks = [("cv_estimate", Some(0.8)); 5];
    let mut estimated = spec(
        &ys,
        &marks,
        &json!(["outliers", "changepoints", "periodicity"]),
    );
    estimated["experimental"] = json!({ "lowConfidenceTimbre": true });
    outputs.push(compile(&estimated));
    let mut seen = std::collections::BTreeSet::new();
    for output in &outputs {
        let list = list(output);
        for fact in &list.facts {
            seen.insert(fact.kind);
            let line = Writer::new(&localizer).line(fact).unwrap();
            check_pseudo(&line).unwrap_or_else(|issue| panic!("{:?}: {issue}", fact.kind));
        }
    }
    for kind in [
        FactKind::Experiment,
        FactKind::Values,
        FactKind::Average,
        FactKind::Trend,
        FactKind::LargestChange,
        FactKind::Outlier,
        FactKind::OutlierEnds,
        FactKind::ChangePoint,
        FactKind::Period,
    ] {
        assert!(seen.contains(&kind), "{kind:?} is never checked");
    }
}

/// `analysis.describe.levels` chooses the levels; L3 gives no text before D04 (A11Y-02).
#[test]
fn a11y_02_the_spec_chooses_the_levels_and_l3_is_never_made_up() {
    let levels = |asked: Value| {
        let mut spec = spec(&[Some(1.0), Some(2.0)], &[], &json!([]));
        if !asked.is_null() {
            spec["analysis"]["describe"] = json!({ "levels": asked });
        }
        let (compiled, inputs) = compile(&spec);
        Described {
            spec: &inputs.spec,
            title: "test",
            score: &compiled.score,
            data: Some(&inputs.data),
            annotations: &[],
            fields: &[],
            experiments: &[],
        }
        .levels()
    };
    assert_eq!(levels(Value::Null), BOTH);
    assert_eq!(levels(json!(["L2"])), [Level::L2]);
    assert_eq!(levels(json!(["L1", "L3"])), [Level::L1]);
}

/// The trend says its direction and its turns; where the largest change is, only when the
/// spec asks for `trend-segments`, as the explorer's insights do.
#[test]
fn the_place_of_a_rise_is_said_only_when_the_spec_asks() {
    let ys = [1.0, 9.0, 2.0, 8.0].map(Some);
    let of = |detect: Value| words(&list(&compile(&spec(&ys, &[], &detect)))).to_string();
    let plain = of(json!(["extrema"]));
    assert!(
        plain.contains("co2 changes direction 2 times and rises overall"),
        "{plain}"
    );
    assert!(!plain.contains("Largest"), "{plain}");
    let asked = of(json!(["trend-segments"]));
    assert!(
        asked.contains("Largest rise of co2: from 1 degree Celsius at Day 0"),
        "{asked}"
    );
}

/// A trend is told only for values that follow one another along x, and a place that several
/// values share comes with the number of the row.
#[test]
fn repeated_places_have_no_trend_and_name_the_row() {
    let rows: Vec<Value> = [(1, 5.0), (1, 9.0), (2, 6.0), (2, 1.0)]
        .iter()
        .map(|(x, y)| json!({ "month": x, "y": y }))
        .collect();
    let of = |rows: &[Value]| {
        words(&list(&compile(&json!({
            "specVersion": "0.4",
            "data": { "source": { "kind": "inline", "values": rows } },
            "substrate": { "time": { "field": "month" } },
            "tracks": [{ "id": "y", "mark": "tone", "channels": { "pitch": { "field": "y" } } }]
        }))))
        .to_string()
    };
    let both = of(&rows);
    assert!(
        both.contains("Maximum of y: 9 at month 1, row 2, heard"),
        "{both}"
    );
    assert!(
        !both.contains("overall") && !both.contains("clear rise"),
        "{both}"
    );
    let one = of(&[rows[0].clone(), rows[2].clone()]);
    assert!(one.contains("Maximum of y: 6 at month 2, heard"), "{one}");
    assert!(
        one.contains("y rises from 5 at month 1 to 6 at month 2."),
        "{one}"
    );
}

/// Sorting changes no value, so it does not come with the warning that the values are not
/// the source's; a period that is there is told.
#[test]
fn a_sort_is_no_change_of_the_data_and_a_period_is_told() {
    let ys: Vec<Option<f64>> = (0..48).map(|i| Some([0.0, 3.0, 5.0, 3.0][i % 4])).collect();
    let mut spec = spec(&ys, &[], &json!(["periodicity"]));
    spec["transform"] = json!([{ "op": "sort", "field": "day" }]);
    let text = words(&list(&compile(&spec))).to_string();
    assert!(
        text.contains("Step 1: the rows are sorted by day."),
        "{text}"
    );
    assert!(!text.contains("those of the source"), "{text}");
    assert!(text.contains("co2 repeats about every 4 values."), "{text}");
}

/// Data in millionths are not all "0": a number gets the digits its series needs.
#[test]
fn small_values_keep_their_digits() {
    let ys = [0.000_001_2, 0.000_004_7, 0.000_002_5].map(Some);
    let list = list(&compile(&spec(&ys, &[], &json!([]))));
    let text = words(&list).to_string();
    assert!(text.contains("0.0000047 degrees Celsius"), "{text}");
}

/// Dates are said as dates, their spread as a duration, and a lower pitch for a higher
/// value is said.
#[test]
fn dates_and_polarity_are_worded() {
    let rows: Vec<Value> = [
        ("2026-01-05", 3.0),
        ("2026-01-06", 8.0),
        ("2026-01-07", 5.0),
    ]
    .iter()
    .map(|(date, y)| json!({ "date": date, "y": y }))
    .collect();
    let list = list(&compile(&json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "inline", "values": rows } },
        "substrate": { "time": { "field": "date" } },
        "tracks": [{ "id": "y", "mark": "tone",
            "channels": { "pitch": { "field": "y", "polarity": "negative" } } }]
    })));
    let text = words(&list).to_string();
    assert!(
        list.facts
            .iter()
            .any(|f| f.numbers.values().any(|q| q.kind == QuantityKind::Date)),
        "{list:?}"
    );
    assert!(
        text.contains("from January 5, 2026 to January 7, 2026"),
        "{text}"
    );
    assert!(
        text.contains("Maximum of y: 8 at January 6, 2026"),
        "{text}"
    );
    assert!(text.contains("higher values sound lower"), "{text}");
}

/// F-330: a line that cannot be worded says so in its place, and takes no other with it.
#[test]
fn f_330_one_line_that_cannot_be_worded_leaves_the_others() {
    let ys = [3.0, 8.0, 5.0].map(Some);
    let mut list = list(&compile(&spec(&ys, &[], &json!([]))));
    let whole = words(&list);
    let (at, fact) = list
        .facts
        .iter_mut()
        .filter(|fact| fact.level == Level::L2)
        .enumerate()
        .find(|(_, fact)| fact.kind == FactKind::Maximum)
        .unwrap();
    for number in fact.numbers.values_mut() {
        number.value = f64::NAN;
    }
    let broken = words(&list);
    assert_eq!(broken.l1, whole.l1);
    assert_eq!(broken.l2.len(), whole.l2.len());
    assert_eq!(
        broken.l2[at],
        "One line of this description could not be put into words."
    );
    for (i, line) in whole.l2.iter().enumerate().filter(|(i, _)| *i != at) {
        assert_eq!(&broken.l2[i], line);
    }
}
