// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Audification of slow data (F-258, RFC-0007 amendment 4): ten years of hourly values need
//! a speed-up of 28,800,000. Rendering depends on k·fs and not on k, so they must sound
//! like the same values one second apart.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::fmt::Write as _;

use serde_json::json;
use sonarithm::score::{Audify, ScoreEvent};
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
