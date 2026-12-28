// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! C05-T09: following a mapping suggestion is one undoable spec patch, and it brings no lint
//! finding that was not there before. The IPC command for the list comes with C05-T11; the
//! patches already go through today's `spec_apply`.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};
use sonarithm::suggest::{Kind, Suggestion};
use sonarithm::{Datasets, Severity, Sonarithm, Spec};
use sonarithm_app::ipc::IpcError;
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

fn specs_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/specs")
}

/// The gallery specs, each as it is, with only its version and source, and stripped of what
/// a suggestion could add; and two tables of our own.
fn cases() -> Vec<(String, Value)> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(specs_dir())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().ends_with(".spec.json"))
        .collect();
    paths.sort();
    let mut out = Vec::new();
    for path in paths {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let full: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        out.push((
            format!("{name}, data only"),
            json!({ "specVersion": full["specVersion"], "data": { "source": full["data"]["source"] } }),
        ));
        let mut plain = full.clone();
        let field = full["tracks"][0]["channels"]["pitch"]["field"].clone();
        plain["tracks"] =
            json!([{ "id": "one", "mark": "tone", "channels": { "pitch": { "field": field } } }]);
        out.push((format!("{name}, plain"), plain));
        out.push((name, full));
    }
    let rows: Vec<Value> = (0..12_u32)
        .map(|i| json!({ "t": i / 3, "town": format!("T{}", i % 3), "rain": i, "cost": 40 - i }))
        .collect();
    out.push((
        "towns".to_owned(),
        json!({
            "specVersion": "0.4",
            "data": { "source": { "kind": "inline", "values": rows } },
            "substrate": { "time": { "field": "t" } },
            "tracks": [{ "id": "rain", "mark": "tone", "channels": { "pitch": { "field": "rain" } } }]
        }),
    ));
    out
}

fn spec_of(value: &Value) -> Spec {
    Spec::from_value(value).with_base_dir(specs_dir())
}

fn suggestions(value: &Value) -> Vec<Suggestion> {
    Sonarithm::new()
        .suggest(&spec_of(value), &Datasets::new())
        .unwrap()
        .list
}

type Finding = (String, Severity, String);

/// The findings of the rules `lint` governs, as `sonarithm lint` compiles them: code,
/// severity and message, each as often as it is reported. A spec without tracks has none.
fn findings(value: &Value) -> Vec<Finding> {
    let snr = Sonarithm::builder()
        .with_default_engines()
        .with_navigation()
        .build()
        .unwrap();
    if value.get("tracks").is_none() {
        return Vec::new();
    }
    let compiled = snr
        .compile(&spec_of(value))
        .unwrap_or_else(|err| panic!("{err}: {value}"));
    compiled
        .diagnostics()
        .iter()
        .filter(|d| {
            d.code.as_str().starts_with("SNR-LINT-")
                || d.rules
                    .iter()
                    .any(|rule| sonarithm::LINT_RULES.contains(&rule.as_str()))
        })
        .map(|d| (d.code.as_str().to_owned(), d.severity, d.message.clone()))
        .collect()
}

/// The codes a followed suggestion may bring, each only as information, and whether only a
/// spec's first track may bring it. The same code as a warning is a new finding.
const EXPECTED: [(&str, bool); 3] = [
    // SDR-21: the data themselves turn often. Any track that plays them has the note.
    ("SNR-LINT-002", false),
    // SDR-23: loudness stays constant. Every track with the default loudness has the note.
    ("SNR-ENG-004", false),
    // A default was filled in, such as the pace. A spec's first track needs these defaults.
    ("SNR-SPEC-080", true),
];

fn expected((code, severity, _): &Finding, first_track: bool) -> bool {
    *severity == Severity::Info
        && EXPECTED
            .iter()
            .any(|(known, first_only)| code == known && (first_track || !first_only))
}

/// The split makes one track into several, and each keeps the note of the track it came from.
/// So a note about a default that the spec already had, word for word, may come once more for
/// each track the split adds: three series give three, not four.
fn kept_by_split(finding: &Finding, known: &[Finding], repeated: usize, added: usize) -> bool {
    finding.0 == "SNR-SPEC-080"
        && finding.1 == Severity::Info
        && known.contains(finding)
        && repeated < added
}

fn tracks(spec: &Value) -> usize {
    spec.get("tracks")
        .map_or(0, |t| t.as_array().unwrap().len())
}

struct Harness {
    app: App,
    _dir: TempDir,
}

impl Harness {
    fn new() -> Self {
        let dir = TempDir::new("suggest");
        let app = App::new(
            AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null()),
            Arc::new(CollectingSink::new()),
        )
        .unwrap();
        Self { app, _dir: dir }
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn text(&mut self) -> String {
        self.send(&json!({ "command": "spec_get" })).unwrap()["text"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn follow(&mut self, patch: &Value) -> Result<Value, IpcError> {
        self.send(&json!({ "command": "spec_apply", "args": {
            "patch": patch, "label": "Follow a suggestion" } }))
    }
}

/// The acceptance of C05-T09: each option of each suggestion applies through `spec_apply`,
/// compiles, is then no longer suggested, brings no lint finding, and `history_undo` gives
/// back the spec byte for byte.
#[test]
fn c05_t09_following_a_suggestion_is_one_undoable_edit_without_new_findings() {
    let mut kinds = BTreeSet::new();
    let mut new = Vec::new();
    for (name, spec) in cases() {
        let mut h = Harness::new();
        h.send(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }))
            .unwrap();
        let before = h.text();
        let known = findings(&spec);
        let first_track = spec.get("tracks").is_none();
        for suggestion in suggestions(&spec) {
            kinds.insert(serde_json::to_value(&suggestion.what).unwrap()["kind"].to_string());
            for option in &suggestion.options {
                let at = format!("{name}: {:?}", suggestion.what);
                h.follow(&option.patch)
                    .unwrap_or_else(|err| panic!("{at}: {err}"));
                let after: Value = serde_json::from_str(&h.text()).unwrap();
                assert!(
                    suggestions(&after)
                        .iter()
                        .all(|s| s.what != suggestion.what),
                    "{at}: suggested again"
                );
                // Each finding from before accounts for one now, so a second one counts as new.
                let mut left = known.clone();
                let mut repeated = Vec::new();
                let added = match suggestion.what {
                    Kind::SplitCategories { .. } => tracks(&after) - tracks(&spec),
                    _ => 0,
                };
                for finding in findings(&after) {
                    if let Some(same) = left.iter().position(|f| *f == finding) {
                        left.swap_remove(same);
                        continue;
                    }
                    let times = repeated.iter().filter(|f| **f == finding).count();
                    if kept_by_split(&finding, &known, times, added) {
                        repeated.push(finding);
                    } else if !expected(&finding, first_track) {
                        new.push(format!("{at}: {finding:?}"));
                    }
                }
                h.send(&json!({ "command": "history_undo" })).unwrap();
                assert_eq!(h.text(), before, "{at}: undone");
            }
        }
    }
    assert_eq!(new, Vec::<String>::new(), "new lint findings");
    assert_eq!(kinds.len(), 4, "every kind of suggestion was followed");
}

/// The bounds of the exemptions: a warning, a new default, one note too many, and a default
/// after any suggestion but the first track's or a split are all new findings.
#[test]
fn c05_t09_the_expected_notes_have_bounds() {
    let note =
        |code: &str, severity, message: &str| (code.to_owned(), severity, message.to_owned());
    let polarity = note("SNR-SPEC-080", Severity::Info, "Assumed polarity.");
    let known = [polarity.clone()];
    assert!(kept_by_split(&polarity, &known, 0, 2));
    assert!(kept_by_split(&polarity, &known, 1, 2));
    assert!(
        !kept_by_split(&polarity, &known, 2, 2),
        "a fourth for three"
    );
    assert!(!kept_by_split(&polarity, &known, 0, 0), "not a split");
    let pace = note("SNR-SPEC-080", Severity::Info, "Assumed a pace.");
    assert!(!kept_by_split(&pace, &known, 0, 2), "a new default");
    assert!(expected(&pace, true));
    assert!(!expected(&pace, false));
    for (code, _) in EXPECTED {
        assert!(expected(&note(code, Severity::Info, ""), true));
        assert!(
            !expected(&note(code, Severity::Warning, ""), true),
            "{code}"
        );
    }
}

/// A suggestion that comes too late is refused, not applied over someone's work: its patch
/// tests the part of the spec it changes.
#[test]
fn c05_t09_a_late_suggestion_is_refused() {
    let (_, spec) = cases().pop().unwrap();
    let mut h = Harness::new();
    h.send(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }))
        .unwrap();
    let late = suggestions(&spec)
        .into_iter()
        .find(|s| matches!(s.what, Kind::SplitCategories { .. }))
        .unwrap();
    h.follow(&json!([
        { "op": "replace", "path": "/tracks/0/mark", "value": "glide" }
    ]))
    .unwrap();
    let edited = h.text();
    let refused = h.follow(&late.options[0].patch).unwrap_err();
    assert_eq!(refused.code, "SNR-APP-040", "{refused}");
    assert_eq!(h.text(), edited, "nothing changed");
}
