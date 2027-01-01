// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! C05-T11, part 1 (ADR-0017 "Checks"): the lint's findings with their fixes, the mapping
//! suggestions and the insights in words, and a query about a named series. Nothing changes
//! before a `spec_apply`.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonarithm::{Sonarithm, Spec};
use sonarithm_app::ipc::{Event, IpcError};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

struct Harness {
    app: App,
    sink: CollectingSink,
    dir: TempDir,
}

impl Harness {
    fn new(label: &str) -> Self {
        let dir = TempDir::new(label);
        let sink = CollectingSink::new();
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let app = App::new(config, Arc::new(sink.clone())).unwrap();
        Self { app, sink, dir }
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    fn text(&mut self) -> Value {
        self.ok(&json!({ "command": "spec_get" }))["text"].clone()
    }

    /// Sets and compiles `spec`.
    fn play(&mut self, spec: &Value) {
        self.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
        self.compile();
    }

    fn compile(&mut self) {
        let report = self.ok(&json!({ "command": "compile" }));
        assert_eq!(report["ok"], true, "{report}");
    }

    fn findings(&mut self) -> Vec<Value> {
        let reply = self.ok(&json!({ "command": "lint_list" }));
        assert_eq!(reply["reply"], "lint");
        reply["findings"].as_array().unwrap().clone()
    }

    /// The finding with `code`, which must be there once.
    fn finding(&mut self, code: &str) -> Value {
        let all = self.findings();
        let mut found = all.iter().filter(|f| f["diagnostic"]["code"] == code);
        let one = found.next().unwrap_or_else(|| panic!("no {code}: {all:?}"));
        assert!(found.next().is_none(), "{code} twice");
        one.clone()
    }

    /// The fix of the finding with `code`, or null: `lint_fixes` names it by its place.
    fn fix(&mut self, code: &str) -> Value {
        let findings = self.findings();
        let place = findings
            .iter()
            .position(|f| f["diagnostic"]["code"] == code)
            .unwrap_or_else(|| panic!("no {code}: {findings:?}"));
        let reply = self.ok(&json!({ "command": "lint_fixes" }));
        assert_eq!(reply["reply"], "lint_fixes");
        let fixes = reply["fixes"].as_array().unwrap();
        for fix in fixes {
            let of = usize::try_from(fix["finding"].as_u64().unwrap()).unwrap();
            assert_eq!(findings[of]["fixable"], true, "{fix}");
        }
        fixes
            .iter()
            .find(|fix| fix["finding"] == place)
            .map_or(Value::Null, |fix| fix["edit"].clone())
    }

    /// Applies `patch` as a page sends it back: JavaScript writes 400.0 as 400.
    fn apply(&mut self, patch: &Value) {
        let patch = as_a_page_writes(patch);
        self.ok(&json!({ "command": "spec_apply", "args": { "patch": patch, "label": "Fix" } }));
    }

    /// Makes a profile with these sound preferences the active one.
    fn listen_as(&mut self, name: &str, sound: &Value) {
        let saved = self.ok(&json!({ "command": "profile_save", "args": {
            "profile": profile(name, sound) } }));
        let id = saved["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap()["id"]
            .clone();
        self.ok(&json!({ "command": "profile_activate", "args": { "id": id } }));
    }
}

fn profile(name: &str, sound: &Value) -> Value {
    json!({ "format": "sonarithm-profile", "formatVersion": "1.0", "name": name, "sound": sound })
}

/// The value after JavaScript's `JSON.parse` and `JSON.stringify`: whole numbers lose their
/// decimal point.
fn as_a_page_writes(value: &Value) -> Value {
    match value {
        Value::Number(number) => match number.as_f64() {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "small numbers in a test spec"
            )]
            Some(float) if number.is_f64() && float.fract() == 0.0 => json!(float as i64),
            _ => value.clone(),
        },
        Value::Array(items) => items.iter().map(as_a_page_writes).collect(),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| (key.clone(), as_a_page_writes(value)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
        _ => value.clone(),
    }
}

/// Twelve days with rain, one track that plays them, and `extra` channels and top-level keys.
fn spec(pitch: &Value, extra: &Value) -> Value {
    let rows: Vec<Value> = (0..12_u32)
        .map(|day| json!({ "day": day, "rain": f64::from(day) * 0.5, "price": 40 - day }))
        .collect();
    let mut channels = json!({ "pitch": { "field": "rain" } });
    for (key, value) in pitch.as_object().unwrap() {
        channels["pitch"][key] = value.clone();
    }
    let mut spec = json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "inline", "values": rows } },
        "substrate": { "time": { "field": "day" } },
        "tracks": [{ "id": "rain", "mark": "tone", "channels": channels }],
    });
    for (key, value) in extra.as_object().unwrap() {
        if key == "channels" {
            for (name, channel) in value.as_object().unwrap() {
                spec["tracks"][0]["channels"][name] = channel.clone();
            }
        } else {
            spec[key] = value.clone();
        }
    }
    spec
}

fn wide() -> Value {
    spec(&json!({ "range": { "hz": [40.0, 3000.0] } }), &json!({}))
}

fn fast(per_second: f64) -> Value {
    spec(
        &json!({}),
        &json!({ "substrate": { "time": { "field": "day",
            "pace": { "pointsPerSecond": per_second } } } }),
    )
}

fn panned() -> Value {
    spec(
        &json!({}),
        &json!({ "channels": { "pan": { "field": "rain" } } }),
    )
}

fn fixed_reference() -> Value {
    spec(
        &json!({}),
        &json!({ "context": { "reference": { "kind": "static-value", "value": 2.5 } } }),
    )
}

/// The four findings with a fix: the code, a spec that has it, and the key the fix changes.
fn defects() -> [(&'static str, Value, &'static str); 4] {
    [
        ("SNR-LINT-013", fixed_reference(), "/context/reference/kind"),
        ("SNR-LINT-012", wide(), "/tracks/0/channels/pitch/range"),
        ("SNR-LINT-005", panned(), "/tracks/0/channels/pan"),
        ("SNR-LINT-001", fast(12.0), "/substrate/time/pace"),
    ]
}

/// A finding without its message, which states numbers that an edit changes.
fn key(finding: &Value) -> [String; 3] {
    ["code", "severity", "pointer"].map(|name| finding["diagnostic"][name].to_string())
}

/// C05-T11, SDR-08, SDR-17, SDR-19, SDR-27: each fix is one undoable edit. After it the
/// finding is gone and no other has come, except the note that the default was filled in where
/// the fix removed a key.
#[test]
fn c05_t11_each_fix_settles_its_finding_and_brings_no_other() {
    for (code, spec, changed) in defects() {
        let mut h = Harness::new("checks-fix");
        h.play(&spec);
        let written = h.text();
        let before = h.findings();
        let fix = h.fix(code);
        assert_ne!(fix, Value::Null, "{code} has a fix");
        assert_eq!(h.text(), written, "{code}: listing changes nothing");

        h.apply(&fix["patch"]);
        h.compile();
        let mut left: Vec<_> = before.iter().map(key).collect();
        for finding in h.findings() {
            let now = key(&finding);
            assert_ne!(finding["diagnostic"]["code"], code, "still there");
            if let Some(same) = left.iter().position(|known| *known == now) {
                left.swap_remove(same);
                continue;
            }
            // The default takes the place of the removed key, and is reported as such.
            assert_eq!(
                (
                    &finding["diagnostic"]["code"],
                    &finding["diagnostic"]["severity"],
                    &finding["diagnostic"]["pointer"]
                ),
                (&json!("SNR-SPEC-080"), &json!("info"), &json!(changed)),
                "{code}: {finding}"
            );
        }
        h.ok(&json!({ "command": "history_undo" }));
        assert_eq!(h.text(), written, "{code}: one step back");
    }
}

/// C05-T11: a fix's name states what holds afterwards, and what is lost.
#[test]
fn c05_t11_a_fix_names_its_outcome() {
    let label = |code: &str, spec: &Value| {
        let mut h = Harness::new("checks-label");
        h.play(spec);
        h.fix(code)["label"].as_str().unwrap().to_owned()
    };
    assert_eq!(
        label("SNR-LINT-013", &fixed_reference()),
        "a reference tone that follows the highest and lowest values, instead of the \
         fixed tone at 2.5"
    );
    assert_eq!(
        label("SNR-LINT-012", &wide()),
        "pitch range back to the default (400 to 1,400 hertz)"
    );
    assert_eq!(
        label("SNR-LINT-005", &panned()),
        "no pan for rain, because it repeats the pitch"
    );
    let pace = label("SNR-LINT-001", &fast(12.0));
    assert!(
        pace.starts_with("pace back to the default (")
            && pace.contains(" seconds of sound instead of "),
        "{pace}"
    );
}

/// ADR-0020 §3: a profile fills what the spec leaves unset, so removing the spec's value gives
/// the profile's, and the name says that and not "the default".
#[test]
fn c05_t11_a_fix_gives_the_profiles_value_when_there_is_one() {
    let mut h = Harness::new("checks-profile");
    h.listen_as("Low voice", &json!({ "pitchRange": { "hz": [200, 900] } }));
    h.play(&wide());
    assert_eq!(
        h.fix("SNR-LINT-012")["label"],
        "pitch range back to your profile's (200 to 900 hertz)"
    );
}

/// Where the profile itself is the cause, the spec has nothing to remove: no fix, and the
/// finding says where the value comes from.
#[test]
fn c05_t11_a_finding_from_the_profile_says_so_and_has_no_fix() {
    let mut h = Harness::new("checks-from-profile");
    h.listen_as(
        "Quick",
        &json!({ "pace": { "pointsPerSecond": 12 }, "pitchRange": { "hz": [40, 3000] } }),
    );
    h.play(&spec(&json!({}), &json!({})));
    let pace = h.finding("SNR-LINT-001");
    assert_eq!(pace["fixable"], false, "{pace}");
    assert_eq!(pace["note"], "This pace comes from your profile, Quick.");
    // It cites SDR-20 as well, but `lint` governs only this one.
    assert_eq!(pace["rule"], "SDR-19");
    let range = h.finding("SNR-LINT-012");
    assert_eq!(range["fixable"], false, "{range}");
    assert_eq!(
        range["note"],
        "This pitch range comes from your profile, Quick."
    );

    // The spec sets a pace too fast, and so does the profile: removing the first one settles
    // nothing, so nothing is offered. The value is the spec's, so nothing is said of a profile.
    h.play(&fast(20.0));
    let both = h.finding("SNR-LINT-001");
    assert_eq!(both["fixable"], true, "there is an edit to try: {both}");
    assert_eq!(h.fix("SNR-LINT-001"), Value::Null, "it settles nothing");
    assert_eq!(both["note"], Value::Null, "{both}");
}

/// The project's profile is not called the listener's.
#[test]
fn c05_t11_the_project_profile_is_named_as_such() {
    let mut h = Harness::new("checks-project-profile");
    h.ok(
        &json!({ "command": "profile_save", "args": { "id": "project",
        "profile": profile("Lab", &json!({ "pitchRange": { "hz": [300, 800] } })) } }),
    );
    h.play(&wide());
    assert_eq!(
        h.fix("SNR-LINT-012")["label"],
        "pitch range back to the project profile's (300 to 800 hertz)"
    );
}

/// C05-T11: the list is what `sonarithm lint` reports, which reads the same function.
#[test]
fn c05_t11_the_list_is_what_sonarithm_lint_reports() {
    let snr = Sonarithm::builder()
        .with_default_engines()
        .with_navigation()
        .build()
        .unwrap();
    for (_, mut spec, _) in defects() {
        spec["lint"] = json!({ "experimental": true });
        let mut h = Harness::new("checks-same");
        h.play(&spec);
        let reply = h.ok(&json!({ "command": "lint_list" }));
        assert_eq!(reply["experimental"], true);
        let listed: Vec<_> = reply["findings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["diagnostic"]["message"].as_str().unwrap().to_owned())
            .collect();
        let compiled = snr.compile(&Spec::from_value(&spec)).unwrap();
        let expected: Vec<_> = sonarithm::lint::findings(compiled.diagnostics())
            .iter()
            .map(|d| d.message.clone())
            .collect();
        assert_eq!(listed, expected);
        assert_ne!(listed, Vec::<String>::new());
    }
}

/// A fix that comes too late is refused, and an edited spec is judged as it is now.
#[test]
fn c05_t11_a_late_fix_is_refused() {
    let mut h = Harness::new("checks-late");
    h.play(&wide());
    let fix = h.fix("SNR-LINT-012")["patch"].clone();
    h.apply(
        &json!([{ "op": "replace", "path": "/tracks/0/channels/pitch/range",
        "value": { "hz": [50, 3000] } }]),
    );
    let edited = h.text();
    let refused = h
        .send(&json!({ "command": "spec_apply", "args": { "patch": fix, "label": "Fix" } }))
        .unwrap_err();
    assert_eq!(refused.code, "SNR-APP-040");
    assert_eq!(h.text(), edited);
    // The findings are the last compile's, but a fix is for the spec that is there.
    let now = h.fix("SNR-LINT-012")["patch"].clone();
    h.apply(&now);
}

/// A fix is for one spec and one compile of it. The app core refuses it afterwards, also when
/// what it changes is still the same.
#[test]
fn c05_t11_a_fix_of_an_older_generation_is_refused() {
    let mut h = Harness::new("checks-generation");
    h.play(&wide());
    let apply = |h: &mut Harness, fixes: &Value| {
        h.send(&json!({ "command": "spec_apply", "args": {
            "patch": fixes["fixes"][0]["edit"]["patch"], "label": "Fix",
            "generation": fixes["generation"] } }))
    };
    let old = h.ok(&json!({ "command": "lint_fixes" }));
    // The list says which generation it is, so that the two can be put together.
    let list = h.ok(&json!({ "command": "lint_list" }));
    assert_eq!(list["generation"], old["generation"]);

    // An edit somewhere else: the patch alone would still apply.
    h.apply(&json!([{ "op": "add", "path": "/name", "value": "Rain" }]));
    let edited = h.text();
    let refused = apply(&mut h, &old).unwrap_err();
    assert_eq!(refused.code, "SNR-APP-040");
    assert_eq!(h.text(), edited, "nothing changed");

    // A compile, which can read other data or another profile.
    let before = h.ok(&json!({ "command": "lint_fixes" }));
    h.compile();
    assert_eq!(apply(&mut h, &before).unwrap_err().code, "SNR-APP-040");

    let now = h.ok(&json!({ "command": "lint_fixes" }));
    apply(&mut h, &now).unwrap();
    // Undo is a change too.
    h.ok(&json!({ "command": "history_undo" }));
    assert_eq!(apply(&mut h, &now).unwrap_err().code, "SNR-APP-040");
}

/// ADR-0017 "Checks": the work on the fixes runs without the app. A newer call, an edit and a
/// compile end it, and it then gives no fixes at all.
#[test]
fn c05_t11_a_newer_call_an_edit_and_a_compile_end_the_work_on_fixes() {
    let mut h = Harness::new("checks-ended");
    h.play(&wide());
    let started = h.app.lint_fixes().unwrap();
    // The app takes other commands meanwhile.
    h.ok(&json!({ "command": "transport_state" }));
    assert!(started.run().is_ok());

    let started = h.app.lint_fixes().unwrap();
    let newer = h.app.lint_fixes().unwrap();
    assert_eq!(started.run().unwrap_err().code, "SNR-APP-109");
    h.apply(&json!([{ "op": "add", "path": "/name", "value": "Rain" }]));
    assert_eq!(newer.run().unwrap_err().code, "SNR-APP-109");

    let started = h.app.lint_fixes().unwrap();
    h.compile();
    assert_eq!(started.run().unwrap_err().code, "SNR-APP-109");
}

/// RFC-0004 §8 and §9: `lint` came with spec version 0.2, so the Checks tab raises a spec of
/// 0.1 in the same edit. It is one step to undo, and the spec is valid.
#[test]
fn c05_t11_a_rule_turned_off_in_a_first_version_spec_is_one_edit() {
    let mut h = Harness::new("checks-version");
    let mut old = panned();
    old["specVersion"] = json!("0.1");
    h.play(&old);
    let written = h.text();
    let rule = h.finding("SNR-LINT-005")["rule"].clone();
    h.apply(&json!([
        { "op": "test", "path": "/specVersion", "value": "0.1" },
        { "op": "replace", "path": "/specVersion", "value": "0.2" },
        { "op": "add", "path": "/lint", "value": { "suppress": [
            { "rule": rule, "track": "rain", "reason": "Wanted." }] } },
    ]));
    h.compile();
    let codes: Vec<_> = h
        .findings()
        .iter()
        .map(|f| f["diagnostic"]["code"].clone())
        .collect();
    assert!(codes.contains(&json!("SNR-LINT-007")), "{codes:?}");
    assert!(!codes.contains(&json!("SNR-LINT-005")), "{codes:?}");
    h.ok(&json!({ "command": "history_undo" }));
    assert_eq!(h.text(), written);
}

#[test]
fn c05_t11_nothing_is_listed_before_a_compile() {
    let mut h = Harness::new("checks-nothing");
    for (command, code) in [
        ("lint_list", "SNR-APP-004"),
        ("lint_fixes", "SNR-APP-004"),
        ("suggest_mappings", "SNR-APP-003"),
        ("insight_list", "SNR-APP-090"),
    ] {
        let err = h.send(&json!({ "command": command })).unwrap_err();
        assert_eq!(err.code, code, "{command}");
    }
}

/// FR-132, SDR-14: a direction listeners disagree on is two options, neither the default, and
/// each is a patch. A listener whose profile decides it is not asked (SDR-15).
#[test]
fn sdr_14_the_app_offers_both_directions_unless_the_profile_decides() {
    let mut spec = spec(&json!({ "field": "price" }), &json!({}));
    spec["tracks"][0]["id"] = json!("price");
    spec["data"]["fields"] = json!({ "price": { "type": "quantitative", "concept": "money" } });
    let direction = |h: &mut Harness| {
        let reply = h.ok(&json!({ "command": "suggest_mappings" }));
        assert_eq!(reply["reply"], "suggestions");
        reply["list"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["title"] == "Choose the direction of price")
            .cloned()
    };
    let mut h = Harness::new("checks-suggest");
    h.play(&spec);
    let written = h.text();
    let offered = direction(&mut h).unwrap();
    assert_eq!(h.text(), written, "listing changes nothing");
    let options = offered["options"].as_array().unwrap();
    assert_eq!(options.len(), 2, "{offered}");
    assert!(
        offered["rules"]
            .as_array()
            .unwrap()
            .contains(&json!("SDR-14"))
    );
    assert_ne!(offered["reasons"], json!([]));
    h.apply(&options[1]["patch"]);
    assert_eq!(direction(&mut h), None, "it is chosen");

    let mut h = Harness::new("checks-suggest-profile");
    h.listen_as(
        "Saver",
        &json!({ "polarity": { "concepts": { "money": "negative" } } }),
    );
    h.play(&spec);
    assert_eq!(direction(&mut h), None, "the profile has chosen");
}

/// A11Y-24, A11Y-23: the insights in words are at the rows the next-insight key goes to, in
/// its order, and the rows are those `cursor_set` takes.
#[test]
fn a11y_24_the_insight_list_follows_the_next_insight_key() {
    let mut h = Harness::new("checks-insights");
    let csv = h.dir.path().join("w.csv");
    std::fs::write(
        &csv,
        "day,temp\n1,5\n2,9\n3,14\n4,8\n5,2\n6,7\n7,12\n8,6\n9,5\n",
    )
    .unwrap();
    h.ok(&json!({ "command": "dataset_open", "args": { "path": csv } }));
    h.play(&json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "dataset", "id": "d1" } },
        "substrate": { "time": { "field": "day" } },
        "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }],
        "analysis": { "detect": ["extrema"] }
    }));
    let reply = h.ok(&json!({ "command": "insight_list" }));
    let list = reply["list"].as_array().unwrap();
    let mut listed: Vec<u64> = Vec::new();
    for insight in list {
        assert_eq!(insight["kind"], "extrema", "{insight}");
        assert_eq!(insight["dataset"], "d1", "{insight}");
        assert_eq!(insight["series"], "temp", "{insight}");
        assert_eq!(insight["qualifier"], Value::Null, "{insight}");
        assert_ne!(insight["text"], "");
        listed.push(insight["row"].as_u64().unwrap());
    }
    listed.dedup();
    assert!(listed.len() > 1, "{reply}");

    h.ok(
        &json!({ "command": "cursor_set", "args": { "dataset": "d1", "row": 0,
        "origin": "table" } }),
    );
    let mut visited = Vec::new();
    loop {
        let step = h.ok(&json!({ "command": "nav_move",
            "args": { "verb": { "verb": "nextInsight" } } }));
        if step["outcome"] != "moved" {
            break;
        }
        visited.push(step["cursor"]["row"].as_u64().unwrap());
    }
    assert_eq!(listed, visited);
}

/// A spec that holds its own data has no dataset to open, but its insights keep their rows.
#[test]
fn a11y_24_an_insight_without_a_dataset_keeps_its_row() {
    let mut h = Harness::new("checks-insights-inline");
    h.play(&spec(
        &json!({}),
        &json!({ "analysis": { "detect": ["extrema"] } }),
    ));
    let reply = h.ok(&json!({ "command": "insight_list" }));
    let first = &reply["list"][0];
    assert_eq!(first["dataset"], Value::Null, "{reply}");
    assert!(first["row"].is_u64(), "{reply}");
}

/// Keyboard §7, C05-T11: a query can name its series. The cursor stays, and a series that is
/// not there or was taken out is refused, never answered with another one.
#[test]
fn keyboard_7_a_query_can_name_its_series() {
    let mut h = Harness::new("checks-query");
    let mut two = spec(&json!({}), &json!({}));
    two["tracks"] = json!([
        { "id": "a", "mark": "tone", "channels": { "pitch": { "field": "rain" } } },
        { "id": "b", "mark": "tone", "channels": { "pitch": { "field": "price" } } }
    ]);
    h.play(&two);
    let cursor = h.ok(&json!({ "command": "cursor_get" }));
    let ask = |series: &str| {
        json!({ "command": "nav_query", "args": {
            "query": { "query": "maximum" }, "series": series } })
    };
    h.ok(&ask("b"));
    let start = Instant::now();
    let answer = loop {
        let said = h.sink.events().into_iter().find_map(|event| match event {
            Event::Announcement(info) if info.speech.starts_with("Maximum of ") => {
                Some(info.speech)
            }
            _ => None,
        });
        if let Some(answer) = said {
            break answer;
        }
        assert!(start.elapsed() < Duration::from_secs(5), "no answer");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(
        answer.contains("price") && answer.contains("40"),
        "{answer}"
    );
    assert_eq!(h.ok(&json!({ "command": "cursor_get" })), cursor);
    let unknown = h.send(&ask("c")).unwrap_err();
    assert_eq!(unknown.code, "SNR-APP-108");
    assert!(unknown.message.contains("`c`"), "{}", unknown.message);

    // The first filter takes out the first series.
    for verb in [
        json!({ "verb": "landmark", "landmark": "filters" }),
        json!({ "verb": "into" }),
        json!({ "verb": "activate" }),
    ] {
        h.ok(&json!({ "command": "nav_move", "args": { "verb": verb } }));
    }
    let taken_out = h.send(&ask("a")).unwrap_err();
    assert_eq!(taken_out.code, "SNR-APP-108");
    assert!(
        taken_out
            .message
            .starts_with("A filter took the series `rain` out"),
        "{}",
        taken_out.message
    );
    h.ok(&ask("b"));
}
