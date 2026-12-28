// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The musical settings of the inspector (C04-T09; ADR-0017 "Musical settings"): what a scale
//! costs before it is chosen (SDR-10), the instruments a track can name, and hearing one.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::sync::Arc;

use serde_json::{Value, json};
use sonarithm_app::ipc::IpcError;
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, NullSink};

struct Harness {
    app: App,
    _dir: TempDir,
}

impl Harness {
    fn new(label: &str) -> Self {
        let dir = TempDir::new(label);
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let app = App::new(config, Arc::new(NullSink)).unwrap();
        Self { app, _dir: dir }
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    fn set(&mut self, spec: &Value) {
        self.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
    }

    fn scales(&mut self, tonic: &str) -> Value {
        self.ok(&json!({ "command": "music_scales", "args": { "track": "t", "tonic": tonic } }))
    }

    fn preview(&mut self) -> Value {
        self.ok(&json!({ "command": "instrument_preview", "args": { "track": "t" } }))
    }
}

/// A rising line over the whole of its range, so every pitch of it is heard.
fn spec() -> Value {
    let values: Vec<Value> = (0..=400).map(|i| json!({ "x": i, "y": i })).collect();
    json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "inline", "values": values } },
        "substrate": { "time": { "field": "x" } },
        "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "y" } } }]
    })
}

fn row<'a>(reply: &'a Value, name: &str) -> &'a Value {
    reply["scales"]
        .as_array()
        .unwrap()
        .iter()
        .find(|scale| scale["name"] == name)
        .unwrap()
}

/// SDR-10: what is told before a scale is chosen is what the compile then reports, and the
/// question changes nothing.
#[test]
fn sdr_10_the_cost_of_a_scale_is_told_before_it_is_chosen() {
    let mut h = Harness::new("music-cost");
    let mut spec = spec();
    h.set(&spec);
    let before = h.ok(&json!({ "command": "spec_get" }));
    let told = h.scales("C");
    assert_eq!(h.ok(&json!({ "command": "spec_get" })), before);
    assert_eq!(told["scales"].as_array().unwrap().len(), 14);
    assert_eq!(told["current"], Value::Null);
    // The default range (SDR-08).
    for (key, hz) in [("lowHz", 400.0), ("highHz", 1_400.0)] {
        assert!((told[key].as_f64().unwrap() - hz).abs() < 1e-6, "{key}");
    }
    let cost = row(&told, "major pentatonic").clone();
    // A4, C5, D5, E5, G5, A5, C6, D6 and E6; G4 is below 400 Hz, and G6 above 1,400.
    assert_eq!(cost["pitches"], 9);

    spec["mode"] = json!("presentation");
    spec["music"] = json!({ "quantize": { "scale": "C major pentatonic" } });
    h.set(&spec);
    let report = h.ok(&json!({ "command": "compile" }));
    assert_eq!(report["ok"], true, "{report}");
    let message = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "SNR-ENG-501")
        .unwrap()["message"]
        .as_str()
        .unwrap()
        .to_owned();
    let largest: f64 = message
        .split("largest shift ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|number| number.parse().ok())
        .unwrap();
    let most = cost["largestShiftCents"].as_f64().unwrap();
    // 401 values are 5.4 cents apart, so the largest of them is near the most there can be.
    assert!(
        largest <= most + 0.05 && largest > most - 6.0,
        "{largest} of {most}"
    );
    let current = &h.scales("D")["current"];
    assert_eq!(current["name"], "C major pentatonic");
    for key in ["pitches", "largestShiftCents", "sameWithin"] {
        assert_eq!(current[key], cost[key], "{key}");
    }
}

/// SDR-10: one share of the range is told only where it holds for the whole range.
#[test]
fn sdr_10_the_share_of_the_range_is_told_for_an_even_mapping_only() {
    let mut h = Harness::new("music-even");
    let mut spec = spec();
    h.set(&spec);
    let told = h.scales("C");
    let same = row(&told, "chromatic")["sameWithin"].as_f64().unwrap();
    assert!((0.046..0.08).contains(&same), "{same}");
    for (key, value) in [
        ("space", json!("mel")),
        ("scale", json!({ "type": "sqrt" })),
    ] {
        let mut other = spec.clone();
        other["tracks"][0]["channels"]["pitch"][key] = value;
        h.set(&other);
        let told = h.scales("C");
        assert_eq!(row(&told, "chromatic")["sameWithin"], Value::Null, "{key}");
        assert_eq!(row(&told, "chromatic")["pitches"], 22, "{key}");
    }
    // A range between two of its pitches: nothing moves.
    spec["tracks"][0]["channels"]["pitch"]["range"] = json!({ "hz": [530, 580] });
    h.set(&spec);
    let told = h.scales("C");
    assert_eq!(row(&told, "major pentatonic")["pitches"], 0);
}

#[test]
fn a_tonic_or_a_track_that_does_not_exist_is_refused() {
    let mut h = Harness::new("music-refused");
    let none =
        h.send(&json!({ "command": "music_scales", "args": { "track": "t", "tonic": "C" } }));
    assert_eq!(none.unwrap_err().code, "SNR-APP-003");
    h.set(&spec());
    for args in [
        json!({ "track": "t", "tonic": "H" }),
        json!({ "track": "u", "tonic": "C" }),
    ] {
        let refused = h.send(&json!({ "command": "music_scales", "args": args }));
        assert_eq!(refused.unwrap_err().code, "SNR-APP-009");
    }
}

/// SDR-29: the inspector gets the instruments from AXONOTE's catalogue, with what backs each,
/// and the ones that the spec defines.
#[test]
fn sdr_29_the_effective_spec_lists_the_instruments() {
    let mut h = Harness::new("music-instruments");
    let mut spec = spec();
    spec["instruments"] = json!({
        "flute": { "kind": "soundfont", "path": "flute.sf2" },
        "sine": { "kind": "soundfont", "path": "sine.sf2" }
    });
    h.set(&spec);
    let effective = h.ok(&json!({ "command": "spec_effective" }));
    let listed: Vec<(&str, &str, bool, bool)> = effective["instruments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|each| {
            (
                each["name"].as_str().unwrap(),
                each["kind"].as_str().unwrap(),
                each["proposal"].as_bool().unwrap(),
                each["default"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("mallet", "library", false, true),
            ("clarinet-like", "library", true, false),
            ("square", "library", false, false),
            ("soft-pad", "library", true, false),
            ("flute", "soundfont", false, false),
            ("sine", "soundfont", false, false),
        ]
    );
    assert_eq!(effective["instruments"][0]["rules"], json!(["SDR-29"]));
}

/// C04-T09: the instrument is heard without a compile, says what it could not do, and does not
/// sound over playback or with sonification off.
#[test]
fn a_track_s_instrument_is_heard_on_request() {
    let mut h = Harness::new("music-preview");
    let mut spec = spec();
    h.set(&spec);
    let heard = h.preview();
    assert_eq!(
        (&heard["played"], &heard["reason"]),
        (&json!(true), &Value::Null)
    );
    assert_eq!(heard["diagnostics"], json!([]));

    // The file is not read in a session without a folder; the mallet plays, and that is said.
    spec["instruments"] = json!({ "flute": { "kind": "soundfont", "path": "flute.sf2" } });
    spec["tracks"][0]["instrument"] = json!("flute");
    h.set(&spec);
    let heard = h.preview();
    assert_eq!(heard["played"], true);
    assert_eq!(heard["diagnostics"][0]["code"], "SNR-APP-099");

    h.ok(&json!({ "command": "compile" }));
    h.ok(&json!({ "command": "transport_play" }));
    let refused = h.preview();
    assert_eq!(
        (&refused["played"], &refused["reason"]),
        (&json!(false), &json!("playing"))
    );
    let state = h.ok(&json!({ "command": "transport_state" }));
    assert_eq!(state["status"], "playing");
    h.ok(&json!({ "command": "stop_all" }));

    h.ok(&json!({ "command": "modality_toggle", "args": { "modality": "sonification" } }));
    assert_eq!(h.preview()["reason"], "sonification_off");
}
