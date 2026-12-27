// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "test frame counts are small and non-negative"
)]

use sonarithm_core::{
    Breakpoint, Cents, Db, Earcon, EarconKind, EngineId, Frames, Glide, Hz, InstrumentRef, Mode,
    Note, Pan, SampleRate, Score, ScoreEvent, ScoreHeader, ScoreTrack, Seconds, SpecVersion,
    TrackId, TrackRole,
};

use super::*;
use crate::plan::PlanConfig;

pub(super) const RATE: SampleRate = SampleRate::HZ_48000;

pub(super) fn track(instrument: &str, role: TrackRole, events: Vec<ScoreEvent>) -> ScoreTrack {
    let mut track = ScoreTrack::new(
        TrackId::new(instrument),
        role,
        EngineId::from_static("numisona"),
        InstrumentRef(instrument.to_owned()),
    );
    track.events = events;
    track
}

pub(super) fn score(duration: f64, tracks: Vec<ScoreTrack>) -> Score {
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 1729);
    header.duration = Seconds(duration);
    let mut score = Score::new(header);
    score.tracks = tracks;
    score
}

pub(super) fn note(t: f64, dur: f64, cents: f64) -> ScoreEvent {
    ScoreEvent::Note(Note::new(Seconds(t), Seconds(dur), Cents(cents)))
}

/// Every event kind and instrument, with onsets that fall inside blocks.
pub(super) fn busy_score() -> Score {
    let mut tapped = Note::new(Seconds(0.3), Seconds(0.3), Cents(300.0));
    tapped.taps = 3;
    let glide = Glide::new(
        Seconds(0.1),
        Seconds(1.1),
        vec![
            Breakpoint::new(Seconds(0.1), Cents(-700.0)),
            Breakpoint::new(Seconds(0.6), Cents(500.0)),
            Breakpoint::new(Seconds(1.1), Cents(0.0)),
        ],
    );
    score(
        1.5,
        vec![
            track(
                "mallet",
                TrackRole::Data,
                vec![
                    note(0.0, 0.25, 0.0),
                    note(0.000_21, 0.2, 700.0),
                    ScoreEvent::Note(tapped),
                    note(0.9, 0.4, -300.0),
                ],
            ),
            track(
                "square",
                TrackRole::Data,
                vec![note(0.123_456, 0.5, 1_200.0)],
            ),
            track("saw", TrackRole::Data, vec![ScoreEvent::Glide(glide)]),
            track(
                "sine",
                TrackRole::Earcon,
                [
                    EarconKind::Boundary,
                    EarconKind::Landmark,
                    EarconKind::Threshold,
                    EarconKind::Alarm,
                ]
                .into_iter()
                .enumerate()
                .map(|(i, kind)| {
                    ScoreEvent::Earcon(Earcon::new(Seconds(0.2 * i as f64 + 0.05), kind))
                })
                .collect(),
            ),
        ],
    )
}

pub(super) fn graph(score: &Score, block: usize) -> Graph {
    let plan = RenderPlan::build(score, &PlanConfig::new(RATE))
        .unwrap()
        .plan;
    Graph::new(plan, GraphConfig::offline(block))
}

/// The master limiter's look-ahead delay in frames.
pub(super) fn latency() -> usize {
    graph(&drone(), 256).latency()
}

/// Plays the whole plan in blocks of `block` frames; returns interleaved stereo.
fn render(score: &Score, block: usize) -> Vec<f32> {
    let mut graph = graph(score, block);
    let frames = graph.plan().length.0 as usize + graph.latency();
    graph.apply(Command::Play);
    let mut out = vec![0.0; frames.div_ceil(block) * block * 2];
    for chunk in out.chunks_mut(block * 2) {
        graph.process(chunk);
    }
    out.truncate(frames * 2);
    out
}

pub(super) fn left(out: &[f32]) -> Vec<f32> {
    out.iter().step_by(2).copied().collect()
}

/// The largest change between neighbouring samples of one channel.
pub(super) fn worst_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max)
}

/// A05-T04 acceptance: an event starts at its exact sample, whatever the block size.
/// Every oscillator starts at phase 0, where its value is 0 (the band-limited square's
/// step is centred on its midpoint), so the first non-zero sample is the one after the
/// onset, plus the limiter's look-ahead delay.
#[test]
fn events_land_at_exact_sample_offsets() {
    for onset in [0_u64, 1, 255, 256, 1_000, 4_097] {
        let t = onset as f64 / 48_000.0;
        let score = score(
            0.2,
            vec![track("square", TrackRole::Data, vec![note(t, 0.05, 0.0)])],
        );
        for block in [1, 64, 256, 1_000] {
            let out = left(&render(&score, block));
            let first = out.iter().position(|s| *s != 0.0);
            assert_eq!(
                first,
                Some(onset as usize + 1 + latency()),
                "onset {onset}, block {block}"
            );
        }
    }
}

/// Sample-accurate scheduling makes the output bit-identical for any block size
/// (testing-strategy §5.2, block-size invariance).
#[test]
fn output_is_independent_of_block_size() {
    let score = busy_score();
    let reference = render(&score, 256);
    assert!(
        reference.iter().any(|s| s.abs() > 0.05),
        "the Score is audible"
    );
    for block in [1, 63, 64, 1_000, 4_096] {
        assert!(render(&score, block) == reference, "block {block}");
    }
}

#[test]
fn every_event_is_dispatched_once() {
    let score = busy_score();
    let mut graph = graph(&score, 256);
    let events = graph.plan().event_count() as u64;
    graph.apply(Command::Play);
    let mut out = vec![0.0; 512];
    while graph.stats().playing || graph.stats().rendered == 0 {
        graph.process(&mut out);
    }
    assert_eq!(graph.stats().dispatched, events);
    assert_eq!(graph.stats().stolen, 0);
}

/// A sustained 440 Hz sine at the track level.
fn drone() -> Score {
    score(
        4.0,
        vec![track("sine", TrackRole::Data, vec![note(0.0, 4.0, 0.0)])],
    )
}

/// The steepest step of a 440 Hz sine of amplitude `a` is 2π·440/48000·a per sample.
fn natural_step(peak: f32) -> f32 {
    core::f32::consts::TAU * 440.0 / 48_000.0 * peak
}

/// 06 §5: a seek crossfades instead of cutting, so the output never steps.
#[test]
fn a_seek_crossfades_without_a_step() {
    let mut graph = graph(&drone(), 256);
    graph.apply(Command::Play);
    let mut out = vec![0.0; 2 * 48_000];
    graph.process(&mut out[..48_000]);
    graph.apply(Command::Seek(Frames(96_000 + 123)));
    graph.process(&mut out[48_000..]);
    let samples = left(&out);
    let peak = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!(
        worst_step(&samples) <= 2.0 * natural_step(peak),
        "step {}",
        worst_step(&samples)
    );
    assert_eq!(graph.stats().position, Frames(96_000 + 123 + 24_000));
}

/// 06 §5: loop wraps are seamless crossfades, and playback stays inside the loop.
#[test]
fn a_loop_wraps_with_a_crossfade() {
    let mut graph = graph(&drone(), 256);
    graph.apply(Command::SetLoop(Some(LoopRange {
        start: Frames(10_000),
        end: Frames(20_000),
    })));
    graph.apply(Command::Seek(Frames(10_000)));
    graph.apply(Command::Play);
    let mut out = vec![0.0; 2 * 48_000];
    graph.process(&mut out);
    let samples = left(&out);
    let peak = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!(worst_step(&samples) <= 2.0 * natural_step(peak));
    let position = graph.stats().position.0;
    assert!((10_000..20_000).contains(&position), "{position}");
    assert!(graph.stats().playing);
}

/// Pause fades out within 20 ms (sound-design §5), freezes the position, and play resumes
/// the note that was sounding.
#[test]
fn pause_fades_out_and_play_resumes() {
    let mut graph = graph(&drone(), 128);
    graph.apply(Command::Play);
    let mut out = vec![0.0; 2 * 4_800];
    graph.process(&mut out);
    graph.apply(Command::Pause);
    graph.process(&mut out);
    let samples = left(&out);
    assert!(
        samples[961 + latency()..].iter().all(|s| *s == 0.0),
        "silent after 20 ms"
    );
    assert!(worst_step(&samples) <= 2.0 * natural_step(1.0));
    let paused = graph.stats().position;
    assert_eq!(paused, Frames(4_800));
    graph.process(&mut out);
    assert_eq!(graph.stats().position, paused);
    graph.apply(Command::Play);
    graph.process(&mut out);
    assert!(
        left(&out).iter().any(|s| s.abs() > 0.1),
        "the drone resumes"
    );
}

/// 06 §5: speed changes the time mapping, never the pitch.
#[test]
fn speed_scales_timing_but_not_pitch() {
    let score = score(
        2.0,
        vec![track("sine", TrackRole::Data, vec![note(1.0, 0.5, 0.0)])],
    );
    let mut graph = graph(&score, 256);
    graph.apply(Command::SetSpeed(2.0));
    graph.apply(Command::Play);
    let mut out = vec![0.0; 2 * 48_000];
    graph.process(&mut out);
    let samples = left(&out);
    let onset = samples.iter().position(|s| *s != 0.0).unwrap();
    let onset = onset - latency();
    assert!((24_000..24_002).contains(&onset), "onset {onset}");
    // 0.5 s at double speed lasts 0.25 s; count upward zero crossings in its middle.
    let middle = &samples[onset + 2_400..onset + 9_600];
    let crossings = middle
        .windows(2)
        .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
        .count();
    assert!(
        (65..=67).contains(&crossings),
        "{crossings} cycles in 150 ms at 440 Hz"
    );
}

/// A cue sounds in the next block, even while the transport is stopped.
#[test]
fn a_cue_plays_in_the_next_block() {
    let mut graph = graph(&drone(), 256);
    graph.apply(Command::Cue(Cue {
        frequency: Hz(880.0),
        gain: Db(-6.0),
        pan: Pan::CENTRE,
        instrument: Instrument::Square,
        duration: Seconds(0.12),
    }));
    let mut out = vec![0.0; 512];
    graph.process(&mut out);
    let first = left(&out).iter().position(|s| *s != 0.0);
    assert_eq!(
        first,
        Some(1 + latency()),
        "sounding from the frame after the onset"
    );
    assert!(!graph.stats().playing);
}

/// A cue of `seconds` at 440 Hz, a sine so its own steepest step is known.
fn sine_cue(seconds: f64) -> Cue {
    Cue {
        frequency: Hz(440.0),
        gain: Db(-12.0),
        pan: Pan::CENTRE,
        instrument: Instrument::Sine,
        duration: Seconds(seconds),
    }
}

/// F-211, B03-T09: a fifth overlapping cue fades the oldest out over the ramp instead of
/// replacing it, so the output steps no more than the tones themselves do (a replaced voice
/// drops to 0 in one sample: a click).
#[test]
fn f_211_a_fifth_cue_fades_the_oldest_without_a_click() {
    // Stopped transport: only the cues sound.
    let mut graph = graph(&drone(), 256);
    let mut out = vec![0.0; 2 * 256 * 40];
    for (block, chunk) in out.chunks_mut(2 * 256).enumerate() {
        if block < CUE_SOUNDING + 1 {
            graph.apply(Command::Cue(sine_cue(0.5)));
        }
        graph.process(chunk);
    }
    assert_eq!(graph.stats().cue_fades, 1, "the oldest of five faded");
    assert_eq!(graph.stats().stolen, 0, "a free slot took the fifth");
    let samples = left(&out);
    let peak = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!(peak > 0.0);
    assert!(
        worst_step(&samples) <= 2.0 * natural_step(peak),
        "step {} against {}",
        worst_step(&samples),
        natural_step(peak)
    );
}

/// F-211: with every slot busy (cues faster than one ramp), the new cue takes the oldest
/// slot, one already fading, and the steal is counted.
#[test]
fn f_211_a_full_cue_pool_steals_a_fading_voice() {
    let mut graph = graph(&drone(), 256);
    for _ in 0..=CUE_SLOTS {
        graph.apply(Command::Cue(sine_cue(0.5)));
    }
    let mut out = vec![0.0; 2 * 256];
    graph.process(&mut out);
    let stats = graph.stats();
    assert_eq!(stats.stolen, 1, "{stats:?}");
    assert_eq!(stats.cue_fades, (CUE_SLOTS + 1 - CUE_SOUNDING) as u64);
}

/// Bus and master levels move smoothly to their targets (coding-standards §11.3).
#[test]
fn gain_changes_are_smoothed() {
    let mut graph = graph(&drone(), 256);
    graph.apply(Command::Play);
    let mut out = vec![0.0; 2 * 4_800];
    graph.process(&mut out);
    graph.apply(Command::SetGain(GainTarget::Master, Db(-60.0)));
    graph.process(&mut out);
    let samples = left(&out);
    assert!(worst_step(&samples) <= 2.0 * natural_step(1.0));
    assert!(
        samples[480 + latency()..].iter().all(|s| s.abs() < 0.002),
        "at −60 dB after 10 ms"
    );
}

/// The RMS level of `samples` in dB.
fn rms_db(samples: &[f32]) -> f64 {
    let power = samples
        .iter()
        .map(|s| f64::from(*s) * f64::from(*s))
        .sum::<f64>()
        / samples.len() as f64;
    10.0 * sonarithm_core::math::log10(power)
}

/// A11Y-20: while self-voicing speaks over sonification, the ducker holds it about 20 dB
/// below its level, and releasing the duck restores the level. Measured on a steady sine
/// well below the limiter, within 0.05 dB.
#[test]
fn a11y_20_the_ducker_holds_sonification_20_db_down() {
    let mut graph = graph(&drone(), 480);
    graph.apply(Command::SetGain(GainTarget::Master, Db(-12.0)));
    graph.apply(Command::Play);
    let mut out = vec![0.0; 2 * 24_000];
    graph.process(&mut out);
    let before = rms_db(&left(&out)[4_800..]);
    graph.apply(Command::SetGain(GainTarget::Duck, DUCK_LEVEL));
    graph.process(&mut out);
    let ducked = rms_db(&left(&out)[4_800..]);
    graph.apply(Command::SetGain(GainTarget::Duck, Db(0.0)));
    graph.process(&mut out);
    let after = rms_db(&left(&out)[4_800..]);
    assert!(
        (ducked - before - DUCK_LEVEL.0).abs() < 0.05,
        "ducked by {:.3} dB",
        ducked - before
    );
    assert!(
        (after - before).abs() < 0.05,
        "restored to {:.3} dB",
        after - before
    );
}

#[test]
fn playback_stops_at_the_end_of_the_plan() {
    let score = score(
        0.1,
        vec![track("sine", TrackRole::Data, vec![note(0.0, 0.1, 0.0)])],
    );
    let mut graph = graph(&score, 256);
    graph.apply(Command::Play);
    let mut out = vec![0.0; 2 * 9_600];
    graph.process(&mut out);
    let stats = graph.stats();
    assert!(!stats.playing);
    assert_eq!(stats.active_voices, 0);
    assert!(left(&out)[4_800 + latency()..].iter().all(|s| *s == 0.0));
}

/// SDR-16: the click instrument is a short broadband burst, the same on every render, and
/// it ignores pitch (sound-design §7.1).
#[test]
fn sdr_16_the_click_is_short_broadband_noise() {
    let clicks = |cents: f64| {
        score(
            0.2,
            vec![track(
                "click",
                TrackRole::Context,
                vec![note(0.05, 0.010, cents)],
            )],
        )
    };
    let samples = left(&render(&clicks(0.0), 256));
    assert_eq!(
        samples,
        left(&render(&clicks(1_200.0), 256)),
        "pitch is ignored"
    );
    assert_eq!(samples, left(&render(&clicks(0.0), 64)), "deterministic");
    let sounding: Vec<usize> = (0..samples.len())
        .filter(|&i| samples[i].abs() > 1e-4)
        .collect();
    let (first, last) = (sounding[0], sounding[sounding.len() - 1]);
    let length = (last - first) as f64 / 48_000.0;
    assert!((0.008..=0.012).contains(&length), "about 10 ms: {length} s");
    // Noise crosses zero far more often than any data tone in the SDR-08 range would.
    let crossings = samples[first..=last]
        .windows(2)
        .filter(|w| (w[0] >= 0.0) != (w[1] >= 0.0))
        .count();
    let per_second = crossings as f64 / length;
    assert!(per_second > 4_000.0, "{per_second} crossings per second");
}

/// Renders one live earcon from a silent graph and returns the left channel.
fn live_earcon(sound: crate::EarconSound) -> Vec<f32> {
    let silent = score(1.0, vec![track("sine", TrackRole::Data, Vec::new())]);
    let mut graph = graph(&silent, 256);
    graph.apply(Command::Earcon(sound));
    let mut out = vec![0.0; 2 * 48_000];
    graph.process(&mut out);
    left(&out)
}

/// The spectral flatness (geometric over arithmetic mean of the power spectrum) of the
/// first 2048 sounding samples, between 117 Hz and 600 Hz (E-BOUNDARY's band): near 1 for
/// noise, near 0 for a tone with a few partials.
fn flatness(samples: &[f32]) -> f64 {
    let start = samples.iter().position(|s| s.abs() > 1e-4).unwrap_or(0);
    let window: Vec<f64> = samples[start..]
        .iter()
        .take(2048)
        .enumerate()
        // A Hann window, so a tone's energy stays in its bins.
        .map(|(i, s)| {
            let w = sonarithm_core::math::sin(core::f64::consts::PI * i as f64 / 2047.0);
            f64::from(*s) * w * w
        })
        .collect();
    let n = window.len() as f64;
    let mut log_sum = 0.0;
    let mut sum = 0.0;
    let mut bins = 0.0;
    for k in 5..=25_u32 {
        // 23.4 Hz per bin at 48 kHz over 2048 samples: 117 Hz to 586 Hz.
        let (mut re, mut im) = (0.0, 0.0);
        for (i, x) in window.iter().enumerate() {
            let angle = core::f64::consts::TAU * f64::from(k) * i as f64 / n;
            re += x * sonarithm_core::math::cos(angle);
            im -= x * sonarithm_core::math::sin(angle);
        }
        let power = re * re + im * im + 1e-20;
        log_sum += sonarithm_core::math::ln(power);
        sum += power;
        bins += 1.0;
    }
    sonarithm_core::math::exp(log_sum / bins) / (sum / bins)
}

/// B03-T06: every earcon plays live on the earcon bus, audibly and briefly (ED-02: at most
/// about 150 ms, except the alarm), and never louder than full scale.
#[test]
fn every_earcon_plays_live_on_the_earcon_bus() {
    for sound in crate::EarconSound::ALL {
        let samples = live_earcon(sound);
        let sounding: Vec<usize> = (0..samples.len())
            .filter(|&i| samples[i].abs() > 1e-4)
            .collect();
        assert!(!sounding.is_empty(), "{sound:?} is silent");
        let length = (sounding[sounding.len() - 1] - sounding[0]) as f64 / 48_000.0;
        let limit = if sound == crate::EarconSound::Alarm {
            0.6
        } else {
            0.15
        };
        assert!(length <= limit + 0.01, "{sound:?} lasts {length} s");
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }
}

/// An audified sine: `cycles_per_sample` cycles per sample, played at `rate` samples per
/// second, for `count` samples.
fn audified(cycles_per_sample: f64, rate: f64, count: usize) -> Score {
    let samples: Vec<f32> = (0..count)
        .map(|i| {
            let s = 0.8
                * sonarithm_core::math::sin(core::f64::consts::TAU * cycles_per_sample * i as f64);
            s as f32
        })
        .collect();
    let event = sonarithm_core::Audify::new(Seconds(0.1), rate, samples);
    let duration = 0.1 + event.duration().0 + 0.1;
    score(
        duration,
        vec![track(
            "sine",
            TrackRole::Data,
            vec![ScoreEvent::Audify(event)],
        )],
    )
}

/// Rising zero crossings per second over the middle of a signal.
fn tone_frequency(samples: &[f32]) -> f64 {
    let start = samples.iter().position(|s| s.abs() > 1e-3).unwrap_or(0) + 4_800;
    let end = samples
        .iter()
        .rposition(|s| s.abs() > 1e-3)
        .unwrap_or(0)
        .saturating_sub(4_800);
    let middle = &samples[start..end.max(start + 1)];
    let rising = middle
        .windows(2)
        .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
        .count();
    rising as f64 / (middle.len() as f64 / 48_000.0)
}

/// SDR-31, C03-T05: a sine in gives the expected tone out. A series with 1/100 cycle per
/// sample, played at 44 000 samples per second (k = 2200 on a 20 Hz series), sounds at
/// 440 Hz, whatever the output rate (resampling, not pitch shifting).
#[test]
fn sdr_31_an_audified_sine_plays_the_expected_tone() {
    let score = audified(0.01, 44_000.0, 44_000);
    let out = left(&render(&score, 256));
    let f = tone_frequency(&out);
    assert!((f - 440.0).abs() < 3.0, "{f} Hz");
    let plan = RenderPlan::build(&score, &PlanConfig::new(RATE))
        .unwrap()
        .plan;
    let track = &plan.tracks[0];
    assert_eq!(track.buffers.len(), 1);
    // One second of samples at 44 kHz is one second at 48 kHz.
    assert!(track.buffers[0].len().abs_diff(48_000) <= 1);
}

/// SDR-22: audified output fades in and out over the minimum ramp, with no step.
#[test]
fn sdr_22_audification_has_ramps() {
    let out = left(&render(&audified(0.01, 44_000.0, 44_000), 256));
    let first = out.iter().position(|s| s.abs() > 1e-6).unwrap();
    assert!(out[first].abs() < 0.05, "starts at {}", out[first]);
    let last = out.iter().rposition(|s| s.abs() > 1e-6).unwrap();
    assert!(out[last].abs() < 0.05, "ends at {}", out[last]);
    assert!(worst_step(&out) < 0.1, "{}", worst_step(&out));
}

/// A seek into an audification resumes the series where the seek lands.
#[test]
fn audification_resumes_after_a_seek() {
    let score = audified(0.01, 44_000.0, 44_000);
    let mut graph = graph(&score, 256);
    graph.apply(Command::Seek(Frames(24_000)));
    graph.apply(Command::Play);
    let mut out = vec![0.0; 2 * 24_000];
    for chunk in out.chunks_mut(512) {
        graph.process(chunk);
    }
    let f = tone_frequency(&left(&out));
    assert!((f - 440.0).abs() < 5.0, "{f} Hz after a seek");
}

/// RFC-0007's function-cue earcons (C03-T04, proposals until HP-21).
const FUNCTION_CUES: [crate::EarconSound; 4] = [
    crate::EarconSound::Zero,
    crate::EarconSound::Asymptote,
    crate::EarconSound::Undefined,
    crate::EarconSound::Offscreen,
];

/// SDR-22: the function-cue earcons fade in and out (no step at either end): the first and
/// last 2 ms are far quieter than the loudest 2 ms.
#[test]
fn sdr_22_function_cue_earcons_have_ramps() {
    let rms = |part: &[f32]| {
        let sum: f64 = part.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
        (sum / part.len().max(1) as f64).sqrt()
    };
    for sound in FUNCTION_CUES {
        let samples = live_earcon(sound);
        let first = samples.iter().position(|s| s.abs() > 1e-6).unwrap();
        let last = samples.iter().rposition(|s| s.abs() > 1e-6).unwrap();
        let body = &samples[first..=last];
        let edge = 96; // 2 ms at 48 kHz
        let loudest = body.windows(edge).map(rms).fold(0.0, f64::max);
        let start = rms(&body[..edge]);
        let end = rms(&body[body.len() - edge..]);
        assert!(
            start < 0.5 * loudest,
            "{sound:?} starts at {start} of {loudest}"
        );
        assert!(end < 0.5 * loudest, "{sound:?} ends at {end} of {loudest}");
    }
}

/// ED-06 (RFC-0007 amendment 2): the function-cue earcons keep most of their energy below
/// 4 kHz, so they survive high-frequency hearing loss.
#[test]
fn ed_06_function_cue_earcons_keep_their_energy_below_4_khz() {
    for sound in FUNCTION_CUES {
        let samples = live_earcon(sound);
        let n = samples.len().min(4096);
        let window = &samples[..n];
        let (mut low, mut high) = (0.0_f64, 0.0_f64);
        for k in 1..n / 2 {
            let (mut re, mut im) = (0.0, 0.0);
            for (i, &x) in window.iter().enumerate() {
                let angle = core::f64::consts::TAU * k as f64 * i as f64 / n as f64;
                re += f64::from(x) * sonarithm_core::math::cos(angle);
                im -= f64::from(x) * sonarithm_core::math::sin(angle);
            }
            let hz = k as f64 * 48_000.0 / n as f64;
            if hz < 4_000.0 {
                low += re * re + im * im;
            } else {
                high += re * re + im * im;
            }
        }
        let share = high / (low + high).max(1e-30);
        assert!(
            share < 0.2,
            "{sound:?}: {share:.3} of its energy above 4 kHz"
        );
    }
}

/// B03-T06 acceptance: E-BOUNDARY is noise-based and distinct from data tones; its
/// spectrum is far flatter than a mallet note's (ED-01, A11Y-08).
#[test]
fn e_boundary_is_noise_based_and_distinct_from_data_tones() {
    let boundary = flatness(&live_earcon(crate::EarconSound::Boundary));
    let mallet = score(
        0.5,
        vec![track("mallet", TrackRole::Data, vec![note(0.0, 0.25, 0.0)])],
    );
    let tone = flatness(&left(&render(&mallet, 256)));
    assert!(boundary > 5.0 * tone, "boundary {boundary}, mallet {tone}");
}

/// Two-note earcons rise for on and fall for off (ED-03): the zero-crossing rate of the
/// second note is above the first's for E-MODE on, below for off.
#[test]
fn mode_earcons_rise_for_on_and_fall_for_off() {
    let rate = |samples: &[f32], from: f64, to: f64| {
        let start = samples.iter().position(|s| s.abs() > 1e-4).unwrap_or(0);
        let a = start + (from * 48_000.0) as usize;
        let b = start + (to * 48_000.0) as usize;
        samples[a..b]
            .windows(2)
            .filter(|w| (w[0] >= 0.0) != (w[1] >= 0.0))
            .count()
    };
    let on = live_earcon(crate::EarconSound::ModeOn);
    assert!(rate(&on, 0.065, 0.110) > rate(&on, 0.005, 0.050));
    let off = live_earcon(crate::EarconSound::ModeOff);
    assert!(rate(&off, 0.065, 0.110) < rate(&off, 0.005, 0.050));
}

/// #443, path 1 (F-211): a voice lasts at least two ramps (2 × 5 ms). The plan stretches
/// each 2 ms note to that length, but at 4× speed a note plays four times shorter while
/// its ramps do not, so notes 3 ms apart overlap deeper than a pool counted at 1×.
#[test]
fn issue_443_short_notes_are_not_stolen() {
    let notes = (0..20)
        .map(|k| note(0.1 + f64::from(k) * 0.003, 0.002, 0.0))
        .collect();
    let mut graph = graph(
        &score(0.5, vec![track("sine", TrackRole::Data, notes)]),
        256,
    );
    graph.apply(Command::SetSpeed(4.0));
    graph.apply(Command::Play);
    let mut out = vec![0.0; 2 * 24_000];
    graph.process(&mut out);
    assert_eq!(graph.stats().stolen, 0);
}

/// #443, path 2 (F-211): a second seek inside the 10 ms seek crossfade needs the fading
/// voices of both seeks plus the new ones, three times the overlap against a pool of two.
/// Any voice it takes must fade, not cut: the output never steps.
#[test]
fn issue_443_a_seek_inside_a_crossfade_does_not_click() {
    let mut graph = graph(&drone(), 256);
    graph.apply(Command::Play);
    let mut out = vec![0.0; 2 * 4_800];
    graph.process(&mut out);
    graph.apply(Command::Seek(Frames(96_000)));
    graph.process(&mut out[..2 * 48]);
    graph.apply(Command::Seek(Frames(120_000)));
    graph.process(&mut out[2 * 48..]);
    let samples = left(&out);
    let peak = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!(
        worst_step(&samples) <= 2.0 * natural_step(peak),
        "step {} (stolen {})",
        worst_step(&samples),
        graph.stats().stolen
    );
}

/// #443: a stolen voice fades from its last output instead of dropping to zero. Two long
/// overlapping notes share a pool forced to one voice: the second steals the first, and
/// the output still never steps.
#[test]
fn issue_443_a_stolen_voice_fades_instead_of_clicking() {
    let score = score(
        1.0,
        vec![track(
            "sine",
            TrackRole::Data,
            vec![note(0.0, 0.8, 0.0), note(0.3001, 0.5, 0.0)],
        )],
    );
    let mut plan = RenderPlan::build(&score, &PlanConfig::new(RATE))
        .unwrap()
        .plan;
    plan.tracks[0].voices = 1;
    let mut graph = Graph::new(plan, GraphConfig::offline(256));
    graph.apply(Command::Play);
    let mut out = vec![0.0; 2 * 48_000];
    graph.process(&mut out);
    assert_eq!(graph.stats().stolen, 1);
    let samples = left(&out);
    let peak = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!(
        worst_step(&samples) <= 2.0 * natural_step(peak),
        "step {}",
        worst_step(&samples)
    );
}

/// #443: a pathological track (0.5 ms notes every 0.05 ms) asks for more voices at 4×
/// than the cap allows: each voice counts for 40 ms (two 5 ms ramps at 4×), about 800 deep,
/// more than even the pool of twice the cap. Its polyphony is clamped to `MAX_TRACK_POLYPHONY`, it plays at 1×
/// without a steal, and at 4× the steals it cannot avoid still do not step the output.
#[test]
fn issue_443_the_polyphony_cap_holds_and_steals_stay_smooth() {
    let notes: Vec<_> = (0..2_000)
        .map(|k| note(0.1 + f64::from(k) * 0.000_05, 0.000_5, 0.0))
        .collect();
    let score = score(1.0, vec![track("sine", TrackRole::Data, notes)]);
    let plan = RenderPlan::build(&score, &PlanConfig::new(RATE))
        .unwrap()
        .plan;
    assert_eq!(plan.tracks[0].polyphony, crate::plan::MAX_TRACK_POLYPHONY);
    assert_eq!(plan.tracks[0].voices, 2 * crate::plan::MAX_TRACK_POLYPHONY);
    for speed in [1.0, 4.0] {
        let mut graph = graph(&score, 256);
        graph.apply(Command::SetSpeed(speed));
        graph.apply(Command::Play);
        let mut out = vec![0.0; 2 * 48_000];
        graph.process(&mut out);
        if speed < 2.0 {
            assert_eq!(graph.stats().stolen, 0, "no steals at 1×");
        } else {
            assert!(graph.stats().stolen > 0, "the cap forces steals at 4×");
        }
        let samples = left(&out);
        let peak = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(
            worst_step(&samples) <= 2.0 * natural_step(peak),
            "speed {speed}: step {} (stolen {})",
            worst_step(&samples),
            graph.stats().stolen
        );
    }
}
