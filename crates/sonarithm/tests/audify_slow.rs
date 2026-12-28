// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Audification of slow data (F-258, RFC-0007 amendment 4): ten years of hourly values need
//! a speed-up of 28,800,000. Rendering depends on k·fs and not on k, so they must sound
//! like the same values one second apart. The golden case `audify-slow` is made here too.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::fmt::Write as _;

use serde_json::json;
use sonarithm::score::{Audify, EngineVersion, ScoreEvent};
use sonarithm::{Compiled, RenderOptions, Sonarithm, Spec};
use sonarithm_core::SampleRate;
use sonarithm_render::{OfflineRender, PlanConfig, RenderPlan};

/// Ten years of hours: 3,653 days.
const HOURS: u32 = 3_653 * 24;

/// A made series of hourly temperatures with a yearly and a daily cycle, `gap` seconds from
/// one row to the next, audified with no k.
fn compiled(name: &str, gap: u32) -> Compiled {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("audify-slow");
    std::fs::create_dir_all(&dir).unwrap();
    let mut csv = String::from("when,level\n");
    for i in 0..HOURS {
        let seconds = u64::from(i) * u64::from(gap);
        let hour = f64::from(i);
        let level = 10.0
            + 10.0 * (std::f64::consts::TAU * hour / 8_766.0).sin()
            + 4.0 * (std::f64::consts::TAU * hour / 24.0).sin();
        writeln!(csv, "{seconds},{level:.3}").unwrap();
    }
    std::fs::write(dir.join(format!("{name}.csv")), csv).unwrap();
    let spec = json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "file", "path": format!("{name}.csv") } },
        "substrate": { "time": { "field": "when" } },
        "tracks": [{ "id": "a", "mark": "audify" }]
    });
    let path = dir.join(format!("{name}.spec.json"));
    std::fs::write(&path, spec.to_string()).unwrap();
    Sonarithm::new()
        .compile(&Spec::from_file(path).unwrap())
        .unwrap_or_else(|e| panic!("{e}\n{:#?}", e.diagnostics()))
}

fn audify(compiled: &Compiled) -> &Audify {
    let mut events = compiled.score().tracks.iter().flat_map(|t| &t.events);
    events
        .find_map(|event| match event {
            ScoreEvent::Audify(audify) => Some(audify),
            _ => None,
        })
        .unwrap()
}

/// The stereo output at 48 kHz before any loudness target.
fn output(compiled: &Compiled) -> Vec<f32> {
    let config = PlanConfig::new(SampleRate::HZ_48000);
    let plan = RenderPlan::build(compiled.score(), &config).unwrap().plan;
    OfflineRender::new(plan, 512).render_all()
}

/// `a` and `b` are the same but for the last bit of a few samples, from placing the rows on
/// the even grid. That does not grow with k.
fn assert_same(a: &[f32], b: &[f32]) {
    assert_eq!(a.len(), b.len());
    let worst = a.iter().zip(b).map(|(a, b)| (a - b).abs());
    let worst = worst.fold(0.0, f32::max);
    assert!(worst <= f32::EPSILON, "{worst}");
}

#[test]
fn f_258_ten_years_of_hours_render_like_the_same_values_a_second_apart() {
    let hours = compiled("hours", 3_600);
    let seconds = compiled("seconds", 1);
    let has = |text: &str| {
        let mut all = hours.diagnostics().iter();
        all.any(|d| d.message.starts_with(text))
    };
    assert!(has("Audification: k = 28800000, 10.959 s long"));
    assert!(!has("The audification is only"));

    // The length: 87,672 rows at 8,000 a second are 526,032 frames at 48 kHz.
    let event = audify(&hours);
    assert_eq!(event.samples.len(), 87_672);
    assert!((event.rate - 8_000.0).abs() < 1e-9, "{}", event.rate);
    assert_eq!(event.t.0.to_bits(), 0);
    let sound = output(&hours);
    let frames = sound.len() / 2;
    let last = sound.iter().rposition(|s| *s != 0.0).unwrap() / 2;
    assert_eq!(frames, 526_032);
    assert!(last + 3 >= frames, "it sounds to the end: {last}");

    // No NaN; the peak is −18 dB, and −3 dB on each side for the centre.
    assert!(sound.iter().all(|s| s.is_finite()));
    let peak = sound.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    let peak = 20.0 * peak.log10();
    assert!((peak + 21.01).abs() < 0.05, "{peak}");

    assert_same(&event.samples, &audify(&seconds).samples);
    assert_same(&sound, &output(&seconds));

    // And as a file, at the loudness target.
    let (wav, rate) = Sonarithm::new()
        .render_wav(&hours, &RenderOptions::default())
        .unwrap();
    assert_eq!(rate, 48_000);
    let header = wav.len() - 6 * frames;
    assert!((44..200).contains(&header), "24-bit stereo: {header}");
}

/// Hours in the golden case: 20 weeks. That is 0.42 s of sound, just enough for the harness
/// to measure a loudness (a gating block is 0.4 s).
const GOLDEN_HOURS: i32 = 20 * 7 * 24;

/// A triangle wave of integers with `period` hours: 0 at hour 0, `period / 4` at its top.
fn triangle(hour: i32, period: i32) -> i32 {
    let quarter = period / 4;
    let x = (hour + quarter) % period;
    x.min(period - x) - quarter
}

/// The made series of the golden case, from this formula alone: a weekly, a daily and a
/// 3-hour cycle of whole numbers. Its largest value is 8, so every sample is a number of
/// eighths and the Score holds no rounding. The 3-hour cycle sounds at 2,667 Hz; a wrong
/// interpolation puts a clear image of it at 5,333 Hz.
fn golden_level(hour: i32) -> i32 {
    let fast = [3, 0, -3];
    let fast = fast[usize::try_from(hour % 3).unwrap()];
    triangle(hour, 168) / 14 + triangle(hour, 24) / 2 + fast
}

/// Its spec: hours from 2025-01-01, audified with no k.
fn golden_spec() -> Spec {
    let months = [31, 28, 31, 30, 31];
    let stamp = |hour: i32| {
        let (mut month, mut day) = (1, hour / 24);
        for days in months {
            if day < days {
                break;
            }
            day -= days;
            month += 1;
        }
        format!("2025-{month:02}-{:02}T{:02}:00:00Z", day + 1, hour % 24)
    };
    let rows: Vec<_> = (0..GOLDEN_HOURS)
        .map(|hour| json!({ "when": stamp(hour), "level": golden_level(hour) }))
        .collect();
    Spec::from_value(&json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "inline", "values": rows } },
        "substrate": { "time": { "field": "when" } },
        "tracks": [{ "id": "a", "mark": "audify" }]
    }))
}

/// The Score as the golden file holds it: engine versions as `*`, and the samples a day to a
/// line instead of one to a line.
fn golden_text(score: &sonarithm::Score) -> String {
    let mut score = score.clone();
    for version in score.header.engines.values_mut() {
        *version = EngineVersion("*".to_owned());
    }
    let mut samples = Vec::new();
    for event in score.tracks.iter_mut().flat_map(|t| &mut t.events) {
        if let ScoreEvent::Audify(audify) = event {
            samples.append(&mut audify.samples);
        }
    }
    let days: Vec<String> = samples
        .chunks(24)
        .map(|day| {
            let day = serde_json::to_string(day).unwrap();
            day.trim_matches(['[', ']']).to_owned()
        })
        .collect();
    let text = serde_json::to_string_pretty(&score).unwrap() + "\n";
    assert_eq!(text.matches("\"samples\": []").count(), 1);
    text.replace(
        "\"samples\": []",
        &format!("\"samples\": [\n{}\n]", days.join(",\n")),
    )
}

/// The `audify-slow` golden case (`cargo xtask golden`) renders this Score. It is there for
/// RFC-0007 amendment 4: the k of hourly data is 28,800,000, which was refused before (F-258),
/// and no other case holds an audification. Set `UPDATE_GOLDEN_SCORE=1` to rewrite it, then
/// update the reference.
#[test]
fn rfc_0007_amendment_4_the_golden_score_of_hourly_data_is_current() {
    let largest = (0..GOLDEN_HOURS).map(|hour| golden_level(hour).abs()).max();
    assert_eq!(largest, Some(8), "every sample is a number of eighths");
    let compiled = Sonarithm::new()
        .compile(&golden_spec())
        .unwrap_or_else(|e| panic!("{e}\n{:#?}", e.diagnostics()));
    let mut all = compiled.diagnostics().iter();
    assert!(
        all.any(|d| d
            .message
            .starts_with("Audification: k = 28800000, 0.420 s long")),
        "{:#?}",
        compiled.diagnostics()
    );
    let text = golden_text(compiled.score());
    // What is written is the Score itself, apart from the engine versions.
    let read: sonarithm::Score = serde_json::from_str(&text).unwrap();
    assert_eq!(read.tracks, compiled.score().tracks);

    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/audify-slow");
    let path = dir.join("score.json");
    if std::env::var_os("UPDATE_GOLDEN_SCORE").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, &text).unwrap();
    }
    let stored = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert!(
        stored == text,
        "tests/golden/audify-slow/score.json is stale; run with UPDATE_GOLDEN_SCORE=1, then `cargo xtask golden --update`"
    );
}
