// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! C05-T09, FR-132: the mapping suggester over the example datasets. Every suggestion cites
//! rules that exist, its words never call it the best, and the same input gives the same
//! list. That each patch applies, is undone and brings no lint finding is tested through the
//! app core (`sonarithm-app/tests/suggest.rs`).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

use serde_json::{Value, json};
use sonarithm::suggest::{Kind, Localizer, MAX_SERIES, Suggestions};
use sonarithm::{Datasets, PolarityProfile, Sonarithm, Spec};
use sonarithm_core::ids::RuleId;
use sonarithm_i18n::{PSEUDO_LOCALE, check_pseudo};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The gallery specs, each as it is and with only its version and data source.
fn gallery() -> Vec<(String, Spec)> {
    let dir = repo().join("examples/specs");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().ends_with(".spec.json"))
        .collect();
    paths.sort();
    let mut out = Vec::new();
    for path in paths {
        let spec = Spec::from_file(&path).unwrap();
        let name = spec.name().trim_end_matches(".spec.json").to_owned();
        let full: Value = serde_json::from_str(spec.text()).unwrap();
        let bare = json!({
            "specVersion": full["specVersion"],
            "data": { "source": full["data"]["source"] }
        });
        let bare = Spec::from_value(&bare).with_base_dir(&dir);
        out.push((format!("{name}, data only"), bare));
        out.push((name, spec));
    }
    out
}

fn suggest(spec: &Spec) -> Suggestions {
    Sonarithm::new().suggest(spec, &Datasets::new()).unwrap()
}

/// `rows` as inline data with nothing else but `more`.
fn over(rows: &Value, more: &Value) -> Suggestions {
    let mut spec = json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "inline", "values": rows } }
    });
    for (key, value) in more.as_object().unwrap() {
        spec[key] = value.clone();
    }
    suggest(&Spec::from_value(&spec))
}

fn played(found: &Suggestions) -> Vec<&str> {
    found
        .list
        .iter()
        .filter_map(|s| match &s.what {
            Kind::PlayAsPitch { field, .. } => Some(field.as_str()),
            _ => None,
        })
        .collect()
}

fn in_words(found: &Suggestions) -> String {
    let localizer = Localizer::new("en-US").unwrap();
    let mut text = String::new();
    for suggestion in &found.list {
        let words = suggestion.words(&localizer).unwrap();
        let _ = writeln!(text, "{}", words.title);
        for reason in words.reasons {
            let _ = writeln!(text, "  {reason}");
        }
        for (label, option) in words.options.iter().zip(&suggestion.options) {
            let _ = writeln!(text, "  - {label}: {}", option.patch);
        }
    }
    for note in found.notes(&localizer).unwrap() {
        let _ = writeln!(text, "{note}");
    }
    text
}

#[test]
fn fr_132_suggestions_for_the_example_datasets() {
    let mut text = String::new();
    for (name, spec) in gallery() {
        let _ = writeln!(text, "== {name}\n{}", in_words(&suggest(&spec)));
    }
    insta::assert_snapshot!(text);
}

/// Every suggestion cites at least one rule, each one a rule of the catalogue, and is marked
/// experimental when one of them is `INFER`; no text calls a suggestion the best one.
#[test]
fn fr_132_every_suggestion_cites_rules_that_exist() {
    let rules = std::fs::read_to_string(repo().join("docs/research/design-rules.md")).unwrap();
    let strength = |id: &str| -> String {
        rules
            .lines()
            .find(|line| line.starts_with(&format!("| {id} |")))
            .unwrap_or_else(|| panic!("{id} is in design-rules.md"))
            .split('|')
            .nth(2)
            .unwrap()
            .trim()
            .to_owned()
    };
    let mut seen = 0;
    for (name, spec) in gallery() {
        let found = suggest(&spec);
        for suggestion in &found.list {
            assert!(!suggestion.rules.is_empty(), "{name}");
            assert!(!suggestion.options.is_empty(), "{name}");
            let infer = suggestion
                .rules
                .iter()
                .any(|rule| strength(rule.as_str()) == "INFER");
            assert_eq!(suggestion.experimental, infer, "{name}: {suggestion:?}");
            seen += 1;
        }
        // The sentences cite the suggestion's rules, all of them and no others.
        let localizer = Localizer::new("en-US").unwrap();
        for suggestion in &found.list {
            let reasons = suggestion.words(&localizer).unwrap().reasons;
            let mut cited = BTreeSet::new();
            for reason in &reasons {
                let ids: Vec<&str> = reason
                    .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                    .filter(|word| word.starts_with("SDR-") || word.starts_with("A11Y-"))
                    .collect();
                let once: BTreeSet<&str> = ids.iter().copied().collect();
                assert_eq!(once.len(), ids.len(), "{name}: a rule twice in {reason}");
                cited.extend(once);
            }
            let rules: BTreeSet<&str> = suggestion.rules.iter().map(RuleId::as_str).collect();
            assert_eq!(cited, rules, "{name}: {reasons:?}");
        }
        let text = in_words(&found).to_lowercase();
        for word in ["best", "recommend", "should use", "ideal", "optimal"] {
            assert!(!text.contains(word), "{name}: `{word}` in {text}");
        }
        assert_eq!(found, suggest(&spec), "{name}: the same list again");
    }
    assert!(seen >= 5, "{seen}");
}

/// Every message is in the catalogue: the pseudo-locale marks all of them.
#[test]
fn suggestions_come_from_the_catalogue() {
    let pseudo = Localizer::new(PSEUDO_LOCALE).unwrap();
    for (name, spec) in gallery() {
        let found = suggest(&spec);
        for suggestion in &found.list {
            let words = suggestion.words(&pseudo).unwrap();
            for text in std::iter::once(&words.title)
                .chain(&words.reasons)
                .chain(&words.options)
            {
                assert!(check_pseudo(text).is_ok(), "{name}: {text}");
            }
        }
        for note in found.notes(&pseudo).unwrap() {
            assert!(check_pseudo(&note).is_ok(), "{name}: {note}");
        }
    }
}

/// SDR-26 (INFER): a table with 40 columns of numbers gets at most four suggestions, and the
/// notes say how many fields are left out. Beside two tracks there is room for two, and
/// those are further series: experimental.
#[test]
fn sdr_26_a_wide_table_gets_at_most_four_fields() {
    let rows: Vec<Value> = (0..6_u32)
        .map(|i| {
            let mut row = serde_json::Map::new();
            row.insert("t".to_owned(), json!(i));
            for k in 0..40_u32 {
                row.insert(format!("c{k:02}"), json!((i * i * (k + 3)) % 43));
            }
            Value::Object(row)
        })
        .collect();
    let time = json!({ "time": { "field": "t" } });
    let wide = over(&json!(rows), &json!({ "substrate": time }));
    assert_eq!(played(&wide).len(), MAX_SERIES);
    assert_eq!(wide.left_out, 40 - MAX_SERIES);
    let notes = wide.notes(&Localizer::new("en-US").unwrap()).unwrap();
    assert!(
        notes.iter().any(|n| n.contains("36 more fields")),
        "{notes:?}"
    );
    assert!(
        notes.iter().any(|n| n.contains("order of the table")),
        "{notes:?}"
    );

    let track = |field: &str| json!({ "id": field, "mark": "tone", "channels": { "pitch": { "field": field } } });
    let beside = over(
        &json!(rows),
        &json!({ "substrate": time, "tracks": [track("c00"), track("c01")] }),
    );
    assert_eq!(played(&beside), ["c02", "c03"]);
    assert!(beside.list.iter().all(|s| s.experimental));
    let full: Vec<Value> = ["c00", "c01", "c02", "c03"].map(track).to_vec();
    let none = over(&json!(rows), &json!({ "substrate": time, "tracks": full }));
    assert_eq!(played(&none), [""; 0]);
    assert_eq!(none.left_out, 36);
}

/// What the data layer or the spec says is no measured value is not offered as pitch: the x
/// axis, a year, an identifier, an error bound, and a column that never changes. The table is
/// a file, because whole numbers written in a spec are read as decimals (F-360) and are then
/// not taken for years or identifiers.
#[test]
fn sdr_07_only_measured_values_are_offered_as_pitch() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let csv = "year,station_id,height,height_lower,same,line\n\
               2020,7000,3,2,4,11\n2021,7003,5,4,4,14\n2022,7001,7,6,4,12\n\
               2023,7004,4,3,4,15\n2024,7002,6,5,4,13\n";
    std::fs::write(dir.join("c05-t09-stations.csv"), csv).unwrap();
    let mut spec = json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "file", "path": "c05-t09-stations.csv" } }
    });
    let offered = |spec: &Value| -> Vec<String> {
        let found = suggest(&Spec::from_value(spec).with_base_dir(&dir));
        played(&found).into_iter().map(str::to_owned).collect()
    };
    // Nothing in the data tells that `line`, the number of a bus line, is no measurement;
    // the spec can.
    assert_eq!(offered(&spec), ["height", "line"]);
    spec["data"]["fields"] = json!({ "line": { "type": "nominal" } });
    assert_eq!(offered(&spec), ["height"]);
}

/// SDR-14: where listeners disagree on a concept, both directions are offered with the
/// study's counts; a listener whose profile decides is not asked (SDR-15).
#[test]
fn sdr_14_a_flagged_concept_gives_both_directions() {
    let spec = Spec::from_value(&json!({
        "specVersion": "0.4",
        "data": {
            "source": { "kind": "inline", "values": [
                { "t": 1, "cost": 5 }, { "t": 2, "cost": 9 }, { "t": 3, "cost": 4 }, { "t": 4, "cost": 6 } ] },
            "fields": { "cost": { "concept": "money" } }
        },
        "substrate": { "time": { "field": "t" } },
        "tracks": [{ "id": "cost", "mark": "tone", "channels": { "pitch": { "field": "cost" } } }]
    }));
    let found = suggest(&spec);
    let asked = &found.list[0];
    assert!(matches!(asked.what, Kind::ChooseDirection { .. }));
    assert_eq!(asked.rules[0].as_str(), "SDR-14");
    assert_eq!(asked.options.len(), 2);
    let text = in_words(&found);
    assert!(text.contains("higher to 9 listeners, lower to 8"), "{text}");

    let mut profile = PolarityProfile::default();
    profile
        .concepts
        .insert("money".to_owned(), sonarithm::suggest::Polarity::Negative);
    let decided = Sonarithm::builder()
        .with_default_engines()
        .with_polarity_profile(profile)
        .build()
        .unwrap()
        .suggest(&spec, &Datasets::new())
        .unwrap();
    assert!(decided.list.is_empty(), "{decided:?}");
}

/// SDR-25, A11Y-14: categories along time become one series each, never timbre alone, on
/// one shared pitch scale; too many categories, or single rows, give no such suggestion.
#[test]
fn a11y_14_categories_are_split_into_series_not_marked_by_timbre_alone() {
    let rows = |kinds: usize| -> Value {
        (0..12_usize)
            .map(|i| json!({ "t": i / kinds, "town": format!("T{}", i % kinds), "rain": (i * 5) % 11 }))
            .collect()
    };
    let more = json!({
        "substrate": { "time": { "field": "t" } },
        "tracks": [{ "id": "rain", "mark": "tone", "channels": { "pitch": { "field": "rain" } } }]
    });
    let split = |found: &Suggestions| {
        found
            .list
            .iter()
            .find(|s| matches!(s.what, Kind::SplitCategories { .. }))
            .cloned()
    };
    let suggestion = split(&over(&rows(3), &more)).unwrap();
    assert!(suggestion.experimental, "SDR-26 is INFER");
    let tracks = &suggestion.options[0].patch[1]["value"];
    assert_eq!(tracks.as_array().unwrap().len(), 3);
    let of = |k: usize, at: &str| tracks[k].pointer(at).unwrap().clone();
    assert_eq!(of(0, "/filter/expr"), json!("town == \"T0\""));
    assert_eq!(of(0, "/channels/pan/value"), json!(-0.6));
    assert_eq!(of(2, "/channels/pan/value"), json!(0.6));
    assert_ne!(of(0, "/instrument"), of(1, "/instrument"));
    let scale = "/channels/pitch/scale/domain";
    assert_eq!(of(0, scale), json!([0.0, 10.0]));
    assert_eq!(of(0, scale), of(2, scale), "one scale for all");
    assert!(of(0, "/channels").get("timbre").is_none());
    assert!(split(&over(&rows(6), &more)).is_none(), "six is too many");
}

/// A spec with a template gets none: its design is the template's. What cannot be read is
/// an error with diagnostics.
#[test]
fn a_template_keeps_its_design_and_a_broken_spec_is_an_error() {
    let rows = json!([{ "t": 1, "y": 5 }, { "t": 2, "y": 9 }]);
    let found = over(&rows, &json!({ "template": { "id": "line-overview" } }));
    assert_eq!(found, Suggestions::default());
    let missing = Spec::from_value(&json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "file", "path": "nowhere.csv" } }
    }))
    .with_base_dir(repo());
    let err = Sonarithm::new()
        .suggest(&missing, &Datasets::new())
        .unwrap_err();
    assert!(!err.diagnostics().is_empty(), "{err}");
}
