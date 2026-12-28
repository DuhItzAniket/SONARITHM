// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! C04-T11 end to end (SDR-10, SDR-29): a `SoundFont` track plays its glides itself. The
//! pitch is measured in the rendered audio, against the curve and a bound that follows from
//! how often rustysynth reads it.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_precision_loss,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::collections::BTreeMap;

use sonarithm_axonote::SoundFontProvider;
use sonarithm_axonote::sf2::sine_sf2;
use sonarithm_core::engine::{InstrumentInfo, VoiceProvider};
use sonarithm_core::score::{
    Breakpoint, Glide, InstrumentRef, Note, Score, ScoreEvent, ScoreHeader, ScoreTrack, TrackRole,
};
use sonarithm_core::{
    Cents, Db, EngineId, Mode, Pan, SampleRate, Seconds, SpecVersion, TrackId, math,
};
use sonarithm_render::{Graph, GraphConfig, OfflineRender, PlanConfig, RenderPlan, graph::Command};

const RATE: f64 = 48_000.0;

/// rustysynth's block, in frames: it reads the pitch once for each.
const SYNTH_BLOCK: f64 = 64.0;

/// A curve as (seconds, cents relative to A4).
type Curve = [(f64, f64)];

/// The curve's cents at `t`.
fn cents_at(curve: &Curve, t: f64) -> f64 {
    for pair in curve.windows(2) {
        let ((t0, a), (t1, b)) = (pair[0], pair[1]);
        if t <= t1 {
            return a + (b - a) * ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
        }
    }
    curve[curve.len() - 1].1
}

/// The steepest slope, in cents per second.
fn steepest(curve: &Curve) -> f64 {
    curve
        .windows(2)
        .map(|pair| ((pair[1].1 - pair[0].1) / (pair[1].0 - pair[0].0)).abs())
        .fold(0.0, f64::max)
}

/// The plan of one track with `event` on the `SoundFont` `font`.
fn plan(font: &[u8], event: ScoreEvent, duration: f64) -> RenderPlan {
    let info = InstrumentInfo::new("sine", "soundfont", "sine.sf2");
    let instrument = SoundFontProvider::new().prepare(&info, font).unwrap();
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 1);
    header.duration = Seconds(duration);
    let mut score = Score::new(header);
    let mut track = ScoreTrack::new(
        TrackId::new("line"),
        TrackRole::Data,
        EngineId::from_static("numisona"),
        InstrumentRef("sine".to_owned()),
    );
    track.events.push(event);
    score.tracks.push(track);
    let config = PlanConfig::new(SampleRate::HZ_48000)
        .without_compensation()
        .with_instruments(BTreeMap::from([("sine".to_owned(), instrument)]));
    RenderPlan::build(&score, &config).unwrap().plan
}

/// The left channel of `event` on `font`.
fn sound(font: &[u8], event: ScoreEvent, duration: f64) -> Vec<f32> {
    let samples = OfflineRender::new(plan(font, event, duration), 256).render_all();
    let (frames, _) = samples.as_chunks::<2>();
    frames.iter().map(|frame| frame[0]).collect()
}

fn glide(curve: &Curve) -> ScoreEvent {
    let points = curve
        .iter()
        .map(|&(t, cents)| {
            let mut point = Breakpoint::new(Seconds(t), Cents(cents));
            point.gain = Db(-6.0);
            point
        })
        .collect();
    let (start, end) = (curve[0].0, curve[curve.len() - 1].0);
    ScoreEvent::Glide(Glide::new(Seconds(start), Seconds(end), points))
}

/// The times of the rising zero crossings, in seconds, interpolated linearly.
fn crossings(samples: &[f32]) -> Vec<f64> {
    samples
        .windows(2)
        .enumerate()
        .filter_map(|(i, pair)| {
            let (a, b) = (f64::from(pair[0]), f64::from(pair[1]));
            (a < 0.0 && b >= 0.0).then(|| (i as f64 + a / (a - b)) / RATE)
        })
        .collect()
}

/// The largest distance, in cents, between each period's pitch and the curve at its middle,
/// between `from` and `to` seconds, leaving out the periods that touch a span of `without`.
fn furthest(samples: &[f32], curve: &Curve, (from, to): (f64, f64), without: &[(f64, f64)]) -> f64 {
    let mut most = 0.0_f64;
    let mut periods = 0;
    for pair in crossings(samples).windows(2) {
        let (t0, t1) = (pair[0], pair[1]);
        if t0 < from || t1 > to || without.iter().any(|&(a, b)| t1 > a && t0 < b) {
            continue;
        }
        let measured = 1200.0 * math::log2(1.0 / (t1 - t0) / 440.0);
        most = most.max((measured - cents_at(curve, f64::midpoint(t0, t1))).abs());
        periods += 1;
    }
    assert!(periods > 50, "{periods} periods");
    most
}

/// What the method itself gets wrong on `font` between two pitches: the largest distance for
/// notes that are held still. It holds the sampling, the file's 16 bits and its tuning.
fn method_error(font: &[u8], low: f64, high: f64) -> f64 {
    let steps = 12;
    (0..=steps)
        .map(|step| {
            let cents = low + (high - low) * f64::from(step) / f64::from(steps);
            let mut note = Note::new(Seconds(0.0), Seconds(1.0), Cents(cents));
            note.gain = Db(-6.0);
            let samples = sound(font, ScoreEvent::Note(note), 1.0);
            furthest(&samples, &[(0.0, cents), (1.0, cents)], (0.05, 0.99), &[])
        })
        .fold(0.0, f64::max)
}

/// SDR-10, C04-T11: the pitch of a glide is at most one rustysynth block (64 frames) away
/// from its curve in time, plus half a bend step:
///
/// `slope × 64 / rate + range / 16 384 × 100` cents,
///
/// where `range` is the channel's bend range in semitones. The same holds inside ±2
/// semitones, past them, and at the widest range.
#[test]
fn sdr_10_a_soundfont_glide_follows_its_curve() {
    let font = sine_sf2(48_000, 440.0, 11);
    let cases: [(&str, &Curve, f64); 5] = [
        (
            "inside 2 semitones, 1 200 cents/s",
            &[
                (0.0, 0.0),
                (0.2, 0.0),
                (0.35, 180.0),
                (0.5, 0.0),
                (0.7, 0.0),
            ],
            2.0,
        ),
        (
            "2 octaves, 1 200 cents/s",
            &[(0.0, -1200.0), (2.0, 1200.0)],
            24.0,
        ),
        (
            "4 octaves, 1 200 cents/s",
            &[(0.0, -2400.0), (4.0, 2400.0)],
            48.0,
        ),
        (
            "4 octaves, 2 400 cents/s",
            &[(0.0, -2400.0), (2.0, 2400.0)],
            48.0,
        ),
        (
            "4 octaves down, 2 400 cents/s",
            &[(0.0, 2400.0), (2.0, -2400.0)],
            48.0,
        ),
    ];
    for (name, curve, range) in cases {
        let end = curve[curve.len() - 1].0;
        let (low, high) = curve.iter().fold((f64::MAX, f64::MIN), |(low, high), p| {
            (low.min(p.1), high.max(p.1))
        });
        let measured = furthest(
            &sound(&font, glide(curve), end),
            curve,
            (0.05, end - 0.01),
            &[],
        );
        let bound = steepest(curve) * SYNTH_BLOCK / RATE + range / 16_384.0 * 100.0;
        let method = method_error(&font, low, high);
        println!("{name}: {measured:.3} cents; bound {bound:.3}, method {method:.3}");
        assert!(
            measured <= bound + method,
            "{name}: {measured} cents, bound {bound} and method {method}"
        );
    }
}

/// F-284, C04-T11: on a font whose loop is too short for a wide bend, the note starts again
/// where the safe range ends. Its pitch follows the curve on both sides of each new start;
/// only the periods in which the old note rings out over the new one are left out.
#[test]
fn f_284_past_the_safe_range_the_pitch_still_follows_the_curve() {
    // One period in the loop: safe to ±9 semitones.
    let font = sine_sf2(48_000, 440.0, 1);
    let curve = [(0.0, -1200.0), (2.0, 1200.0)];
    let samples = sound(&font, glide(&curve), 2.0);
    // From key 57: at 9 semitones key 66 starts, and at 9 more key 75.
    let restart = |cents: f64| {
        let t = (cents + 1200.0) / 1200.0;
        (t - 0.005, t + 0.030)
    };
    let restarts = [restart(-300.0), restart(600.0)];
    let measured = furthest(&samples, &curve, (0.05, 1.99), &restarts);
    let bound = 1200.0 * SYNTH_BLOCK / RATE + 9.0 / 16_384.0 * 100.0;
    let method = method_error(&font, -1200.0, 1200.0);
    println!("past the safe range: {measured:.3} cents; bound {bound:.3}, method {method:.3}");
    assert!(
        measured <= bound + method,
        "{measured} cents, bound {bound} and method {method}"
    );
}

/// C04-T11, F-287: at another speed the pitch is where the transport is, within the bound at
/// that speed.
#[test]
fn f_287_a_soundfont_glide_follows_its_curve_at_another_speed() {
    let font = sine_sf2(48_000, 440.0, 11);
    let curve = [(0.0, -1200.0), (2.0, 1200.0)];
    for speed in [0.5, 2.0] {
        let mut graph = Graph::new(plan(&font, glide(&curve), 2.0), GraphConfig::offline(256));
        let latency = graph.latency();
        graph.apply(Command::SetSpeed(speed));
        graph.apply(Command::Play);
        let mut out = vec![0.0_f32; 2 * 200_000];
        graph.process(&mut out);
        let (frames, _) = out.as_chunks::<2>();
        let samples: Vec<f32> = frames.iter().skip(latency).map(|f| f[0]).collect();
        let heard: Vec<(f64, f64)> = curve.iter().map(|&(t, c)| (t / speed, c)).collect();
        let measured = furthest(&samples, &heard, (0.05, 2.0 / speed - 0.01), &[]);
        let bound = steepest(&heard) * SYNTH_BLOCK / RATE + 24.0 / 16_384.0 * 100.0;
        let method = method_error(&font, -1200.0, 1200.0);
        println!("speed {speed}: {measured:.3} cents; bound {bound:.3}, method {method:.3}");
        assert!(
            measured <= bound + method,
            "speed {speed}: {measured}, {bound}, {method}"
        );
    }
}

/// C04-T11: a glide's gain and pan move along its curve too.
#[test]
fn c04_t11_gain_and_pan_follow_the_curve() {
    let font = sine_sf2(48_000, 440.0, 11);
    let mut first = Breakpoint::new(Seconds(0.0), Cents(0.0));
    let mut last = Breakpoint::new(Seconds(1.0), Cents(700.0));
    (first.gain, first.pan) = (Db(-30.0), Pan(-1.0));
    (last.gain, last.pan) = (Db(-6.0), Pan(1.0));
    let event = ScoreEvent::Glide(Glide::new(Seconds(0.0), Seconds(1.0), vec![first, last]));
    let samples = OfflineRender::new(plan(&font, event, 1.0), 256).render_all();
    // The levels in 20 ms around `t`, as left and right in dB.
    let levels = |t: f64| -> [f64; 2] {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a small positive frame count"
        )]
        let from = ((t - 0.01) * RATE) as usize;
        [0, 1].map(|channel| {
            let power: f64 = samples[2 * from..2 * (from + 960)]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|frame| f64::from(frame[channel]).powi(2))
                .sum();
            10.0 * math::log10(power / 960.0)
        })
    };
    // At the middle both channels are 3 dB below the level, which is half-way in dB.
    let [left, right] = levels(0.5);
    assert!((left - right).abs() < 0.5, "{left} and {right}");
    // From a quarter to three quarters the level rises by 12 dB and the sides change over.
    let ([left_a, right_a], [left_b, right_b]) = (levels(0.25), levels(0.75));
    assert!(
        ((right_b - left_a) - 12.0).abs() < 0.5,
        "{right_b}, {left_a}"
    );
    assert!(left_a > right_a + 6.0 && right_b > left_b + 6.0);
}
