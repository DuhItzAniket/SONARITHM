// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A change of speed while voices sound (06 §5, F-287): each goes on at the transport's score
//! position and ends where a voice that had played at the new speed from the start would.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "test frame counts are small and non-negative"
)]

use proptest::prelude::*;
use sonarithm_core::{
    Audify, Breakpoint, Cents, Db, EarconKind, Glide, Note, Score, ScoreEvent, Seconds, TrackRole,
};

use super::tests::{RATE, busy_score, graph, latency, left, note, score, track, worst_step};
use super::*;

/// The speeds before and after a change: the ones asked for (0.5, 2 and the live 1.5), a
/// catch-up's way back, and the two ends of the range.
const CHANGES: [(f64, f64); 6] = [
    (1.0, 0.5),
    (1.0, 2.0),
    (1.0, 1.5),
    (1.5, 1.0),
    (0.25, 4.0),
    (4.0, 0.25),
];

/// Plays `frames` device frames of `graph` in blocks of `block`, applying each command of
/// `script` at its device frame, and returns the left channel without the limiter's delay.
fn play(graph: &mut Graph, script: &[(usize, Command)], frames: usize, block: usize) -> Vec<f32> {
    let [left, _] = play_both(graph, script, frames, block);
    left
}

/// The same, with both channels.
fn play_both(
    graph: &mut Graph,
    script: &[(usize, Command)],
    frames: usize,
    block: usize,
) -> [Vec<f32>; 2] {
    let mut out = vec![0.0; 2 * (frames + graph.latency())];
    let mut done = 0;
    for &(at, command) in script {
        for chunk in out[2 * done..2 * at].chunks_mut(2 * block) {
            graph.process(chunk);
        }
        graph.apply(command);
        done = at;
    }
    for chunk in out[2 * done..].chunks_mut(2 * block) {
        graph.process(chunk);
    }
    [&out[..], &out[1..]].map(|channel| left(channel)[graph.latency()..].to_vec())
}

/// `score` played from the start at `before`, and at `after` from device frame `at`.
fn changed(score: &Score, before: f64, at: usize, after: f64, frames: usize) -> Vec<f32> {
    let mut graph = graph(score, 256);
    let script = [
        (0, Command::SetSpeed(before)),
        (0, Command::Play),
        (at, Command::SetSpeed(after)),
    ];
    play(&mut graph, &script, frames, 256)
}

/// The device frame at which the last voice of `score` ends, played as in [`changed`]: found
/// in blocks, then frame by frame in the block it is in.
fn ends_at(score: &Score, before: f64, at: usize, after: f64) -> usize {
    let run = |fine_from: usize| {
        let mut graph = graph(score, 256);
        graph.apply(Command::SetSpeed(before));
        graph.apply(Command::Play);
        let mut out = [0.0; 512];
        let (mut done, mut ends, mut sounding) = (0, (0, 0), false);
        while graph.stats().playing || graph.stats().active_voices > 0 || done == 0 {
            if done == at {
                graph.apply(Command::SetSpeed(after));
            }
            let mut block = if done >= fine_from { 1 } else { 256 };
            for stop in [at, fine_from] {
                if done < stop {
                    block = block.min(stop - done);
                }
            }
            graph.process(&mut out[..2 * block]);
            done += block;
            let sounds = graph.stats().active_voices > 0;
            if sounding && !sounds {
                ends = (done - block, done);
            }
            sounding = sounds;
            if done > ends.1 + 256 && ends.1 > fine_from {
                break;
            }
        }
        ends
    };
    let (from, _) = run(usize::MAX);
    run(from).1
}

/// The score frame at device frame `n`, for a change from `before` to `after` at `at`.
fn score_frame(before: f64, at: usize, after: f64, n: usize) -> f64 {
    at.min(n) as f64 * before + n.saturating_sub(at) as f64 * after
}

/// The device frame at which score frame `target` is reached, after the change.
fn device_frame(before: f64, at: usize, after: f64, target: f64) -> usize {
    (at as f64 + (target - at as f64 * before) / after).round() as usize
}

/// The frequency around sample `centre`: rising zero crossings within 12 ms either side,
/// each placed between its two samples.
fn pitch_at(samples: &[f32], centre: usize) -> f64 {
    let from = centre - 576;
    let crossings: Vec<f64> = samples[from..centre + 576]
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
        .map(|(i, w)| i as f64 + f64::from(w[0] / (w[0] - w[1])))
        .collect();
    let (first, last) = (crossings[0], crossings[crossings.len() - 1]);
    (crossings.len() - 1) as f64 / (last - first) * 48_000.0
}

/// The level around sample `centre`, over 10 ms.
fn level_at(samples: &[f32], centre: usize) -> f64 {
    let window = &samples[centre - 240..centre + 240];
    (window.iter().map(|s| f64::from(s * s)).sum::<f64>() / 480.0).sqrt()
}

fn cents_between(a: f64, b: f64) -> f64 {
    1_200.0 * sonarithm_core::math::log2(a / b)
}

/// A sine glide from A4 up two octaves over 4 s, along a straight line.
fn rising() -> Score {
    let curve = vec![
        Breakpoint::new(Seconds(0.0), Cents(0.0)),
        Breakpoint::new(Seconds(4.0), Cents(2_400.0)),
    ];
    let glide = Glide::new(Seconds(0.0), Seconds(4.0), curve);
    score(
        4.0,
        vec![track(
            "sine",
            TrackRole::Data,
            vec![ScoreEvent::Glide(glide)],
        )],
    )
}

/// One second into the score at the first speed.
fn a_second_in(before: f64) -> usize {
    (48_000.0 / before) as usize
}

/// F-287: a glide that is sounding follows the transport. Its pitch at each score position
/// is that of a glide played at the new speed from the start.
#[test]
fn f_287_a_sounding_glide_follows_a_change_of_speed() {
    let score = rising();
    for (before, after) in CHANGES {
        let at = a_second_in(before);
        let frames = device_frame(before, at, after, 4.0 * 48_000.0);
        let heard = changed(&score, before, at, after, frames);
        let steady = changed(&score, after, 0, after, (4.0 * 48_000.0 / after) as usize);
        for second in [1.2, 2.0, 3.0, 3.6] {
            let target = second * 48_000.0;
            let now = pitch_at(&heard, device_frame(before, at, after, target));
            let from_the_start = pitch_at(&steady, (target / after) as usize);
            let off = cents_between(now, from_the_start);
            assert!(
                off.abs() < 6.0,
                "{before} to {after}, {second} s: {now:.1} Hz, not {from_the_start:.1}"
            );
            let written = 440.0 * sonarithm_core::math::exp2(second / 2.0);
            assert!(cents_between(now, written).abs() < 6.0, "{now} {written}");
        }
    }
}

/// B05's measurement (F-287): louder rows late in a continuous sound are heard at their
/// place, also after the speed changed. Halved, they came too early; doubled, never.
#[test]
fn f_287_louder_rows_of_a_glide_are_heard_at_their_place() {
    let point = |t: f64, gain: f64| {
        let mut point = Breakpoint::new(Seconds(t), Cents(0.0));
        point.gain = Db(gain);
        point
    };
    let curve = vec![
        point(0.0, -18.0),
        point(2.99, -18.0),
        point(3.0, -6.0),
        point(3.4, -6.0),
        point(3.41, -18.0),
        point(4.0, -18.0),
    ];
    let glide = Glide::new(Seconds(0.0), Seconds(4.0), curve);
    let score = score(
        4.0,
        vec![track(
            "sine",
            TrackRole::Data,
            vec![ScoreEvent::Glide(glide)],
        )],
    );
    for (before, after) in CHANGES {
        let at = a_second_in(before);
        let frames = device_frame(before, at, after, 4.0 * 48_000.0);
        let heard = changed(&score, before, at, after, frames);
        let quiet = level_at(&heard, device_frame(before, at, after, 2.9 * 48_000.0));
        let loud = level_at(&heard, device_frame(before, at, after, 3.2 * 48_000.0));
        let again = level_at(&heard, device_frame(before, at, after, 3.6 * 48_000.0));
        assert!(
            (3.6..4.4).contains(&(loud / quiet)) && (3.6..4.4).contains(&(loud / again)),
            "{before} to {after}: {quiet} {loud} {again}"
        );
    }
}

/// An audified series is read on from the same sample at the new speed. When both renders
/// read the same positions, they are the same bits as a render at that speed throughout.
#[test]
fn f_287_a_sounding_audification_follows_a_change_of_speed() {
    // Each stretch of the series sounds different, so a wrong position cannot pass.
    let samples: Vec<f32> = (0..96_000)
        .map(|i| {
            let i = f64::from(i);
            (0.5 * sonarithm_core::math::sin(i * (0.02 + i * 1e-7))) as f32
        })
        .collect();
    let score = score(
        2.0,
        vec![track(
            "sine",
            TrackRole::Data,
            vec![ScoreEvent::Audify(Audify::new(
                Seconds(0.0),
                48_000.0,
                samples,
            ))],
        )],
    );
    for (before, after) in CHANGES {
        // Half a second into the score, a position that every one of these speeds reads.
        let at = (24_000.0 / before) as usize;
        let frames = device_frame(before, at, after, 96_000.0) + 480;
        let heard = changed(&score, before, at, after, frames);
        let there = (24_000.0 / after) as usize;
        let rest = (72_000.0 / after) as usize;
        let steady = changed(&score, after, 0, after, there + rest);
        let differs = heard[at..at + rest]
            .iter()
            .zip(&steady[there..there + rest])
            .position(|(a, b)| a.to_bits() != b.to_bits());
        assert_eq!(differs, None, "{before} to {after}");
        assert!(level_at(&heard, at + rest / 2) > 0.1, "it is audible");
        assert!(
            heard[at + rest..].iter().all(|s| s.abs() < 1e-6),
            "and ends"
        );
    }
}

/// A held note, a glide and an audification end at the score frame where one played at the
/// new speed from the start ends, and the note keeps its pitch.
#[test]
fn f_287_a_held_voice_ends_where_the_new_speed_ends_it() {
    let one = |event| score(1.0, vec![track("sine", TrackRole::Data, vec![event])]);
    let held = one(note(0.0, 0.6, 0.0));
    let curve = vec![
        Breakpoint::new(Seconds(0.0), Cents(0.0)),
        Breakpoint::new(Seconds(0.6), Cents(700.0)),
    ];
    let glide = one(ScoreEvent::Glide(Glide::new(
        Seconds(0.0),
        Seconds(0.6),
        curve,
    )));
    let audified = one(ScoreEvent::Audify(Audify::new(
        Seconds(0.0),
        48_000.0,
        vec![0.25; 28_800],
    )));
    for (before, after) in CHANGES {
        let at = (9_600.0 / before) as usize;
        for (what, score) in [
            ("note", &held),
            ("glide", &glide),
            ("audification", &audified),
        ] {
            let end = score_frame(before, at, after, ends_at(score, before, at, after));
            let steady = ends_at(score, after, 0, after) as f64 * after;
            let frame = after.max(1.0);
            assert!(
                (end - steady).abs() <= frame && (end - 28_800.0).abs() <= frame,
                "{what}, {before} to {after}: ends at score frame {end}, not {steady}"
            );
        }
        let frames = device_frame(before, at, after, 28_800.0);
        let heard = changed(&held, before, at, after, frames);
        let pitch = pitch_at(&heard, at + (frames - at) / 2);
        assert!((pitch - 440.0).abs() < 0.5, "{pitch} Hz");
    }
}

/// SDR-22: no step in the output when the speed changes, wherever in the sound: in the
/// attack, in the middle, and so close to the end that the release no longer fits. The ramps
/// never go under 5 ms.
#[test]
fn sdr_22_a_change_of_speed_does_not_click() {
    let held = score(
        1.0,
        vec![track("sine", TrackRole::Data, vec![note(0.0, 0.5, 0.0)])],
    );
    let pad = score(
        1.0,
        vec![track(
            "soft-pad",
            TrackRole::Data,
            vec![note(0.0, 0.5, 0.0)],
        )],
    );
    let curve = vec![
        Breakpoint::new(Seconds(0.0), Cents(0.0)),
        Breakpoint::new(Seconds(0.5), Cents(100.0)),
    ];
    let glide = score(
        1.0,
        vec![track(
            "sine",
            TrackRole::Data,
            vec![ScoreEvent::Glide(Glide::new(
                Seconds(0.0),
                Seconds(0.5),
                curve,
            ))],
        )],
    );
    for (what, score) in [("note", &held), ("pad", &pad), ("glide", &glide)] {
        for (before, after) in CHANGES {
            let whole = (24_000.0 / before) as usize;
            // A pad that is played fast never gets to its full level.
            let natural = [before, after]
                .map(|speed| {
                    let frames = (24_000.0 / speed) as usize + 4_800;
                    worst_step(&changed(score, speed, 0, speed, frames))
                })
                .into_iter()
                .fold(0.0, f32::max);
            for at in [
                100,
                1_000,
                whole / 2 + 7,
                whole - 4_000,
                whole - 2_500,
                whole - 1_921,
            ] {
                let frames = at + (24_000.0 / after) as usize + 4_800;
                let heard = changed(score, before, at, after, frames);
                let step = worst_step(&heard);
                // The sine's own steepest step, with some room for a shortened release.
                assert!(
                    step <= 1.15 * natural,
                    "{what}, {before} to {after} at {at} of {whole}: step {step}, not {natural}"
                );
            }
        }
    }
}

/// Speeding up shortly before a note's release leaves less time than the release takes: the
/// note still ends at its score frame, or 5 ms after the change if that is later.
#[test]
fn f_287_a_release_that_no_longer_fits_still_ends_in_time() {
    let held = score(
        2.0,
        vec![track("sine", TrackRole::Data, vec![note(0.0, 1.0, 0.0)])],
    );
    let min_ramp = 240.0;
    // Only the widest changes leave less than 5 ms.
    for (before, after) in [(1.0, 1.5), (1.0, 2.0), (1.0, 4.0), (0.25, 2.0), (0.25, 4.0)] {
        let whole = (48_000.0 / before) as usize;
        // The release is 1 920 frames.
        for early in [4_000, 2_500, 2_000, 1_921] {
            let at = whole - early;
            let due = (48_000.0 - at as f64 * before) / after;
            let end = ends_at(&held, before, at, after) - at;
            assert!(
                (end as f64 - due.max(min_ramp)).abs() <= 1.0,
                "{before} to {after} at {at}: {end} frames, not {due}"
            );
        }
    }
}

/// A voice in its release, or fading out, finishes as it is.
#[test]
fn f_287_a_release_goes_on_as_it_is() {
    let held = score(
        4.0,
        vec![track("sine", TrackRole::Data, vec![note(0.0, 1.0, 0.0)])],
    );
    // 1 000 frames into the release, and in the fade of a pause.
    for (at, first) in [(47_080, None), (20_100, Some((20_000, Command::Pause)))] {
        let heard = |after: Option<f64>| {
            let mut graph = graph(&held, 256);
            let mut script = vec![(0, Command::Play)];
            script.extend(first);
            script.extend(after.map(|speed| (at, Command::SetSpeed(speed))));
            play(&mut graph, &script, 60_000, 256)
        };
        for speed in [0.5, 1.5, 2.0] {
            assert!(heard(Some(speed)) == heard(None), "{speed} at {at}");
        }
    }
}

/// So do the voices that a seek fades out, whose place in the score the transport has left.
#[test]
fn f_287_what_a_seek_fades_out_goes_on_as_it_is() {
    let events = vec![
        ScoreEvent::Audify(Audify::new(
            Seconds(0.0),
            48_000.0,
            (0..48_000).map(|i| (i % 100) as f32 / 200.0).collect(),
        )),
        note(3.0, 0.5, 0.0),
    ];
    let score = score(4.0, vec![track("sine", TrackRole::Data, events)]);
    let heard = |speed: Option<f64>| {
        let mut graph = graph(&score, 256);
        // Two seconds in there is nothing to hear.
        let mut script = vec![(0, Command::Play), (20_000, Command::Seek(Frames(96_000)))];
        script.extend(speed.map(|speed| (20_100, Command::SetSpeed(speed))));
        play(&mut graph, &script, 21_000, 256)
    };
    let kept = heard(None);
    assert!(kept[20_100..20_200].iter().any(|s| s.abs() > 0.05));
    for speed in [0.5, 1.5, 4.0] {
        assert!(heard(Some(speed)) == kept, "speed {speed}");
    }
}

/// A glide looks one control step ahead: at 4 times the speed that is 128 score frames. After
/// a slow-down that is not how far it gets, so a loud place just ahead is not heard early.
#[test]
fn f_287_a_slower_glide_forgets_what_it_was_heading_for() {
    // 8 frames after a control step, and 64 score frames before the loud place.
    let at = 32 * 400 + 8;
    let loud = 4 * at as u32 + 64;
    let point = |frame: u32, gain: f64| {
        let mut point = Breakpoint::new(Seconds(f64::from(frame) / 48_000.0), Cents(1_200.0));
        point.gain = Db(gain);
        point
    };
    let curve = vec![
        point(0, -60.0),
        point(loud, -60.0),
        point(loud + 8, 0.0),
        point(96_000, 0.0),
    ];
    let glide = Glide::new(Seconds(0.0), Seconds(2.0), curve);
    let score = score(
        2.0,
        vec![track(
            "sine",
            TrackRole::Data,
            vec![ScoreEvent::Glide(glide)],
        )],
    );
    let heard = changed(&score, 4.0, at, 0.25, at + 1_000);
    let most = |part: &[f32]| part.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    let full = most(&heard[at + 400..]);
    // 64 score frames are 256 device frames; the step before the change got a quarter up.
    let early = most(&heard[at..at + 200]);
    assert!(full > 0.1, "{full}");
    assert!(early < 0.3 * full, "{early} of {full}");
    assert!(most(&heard[at + 48..at + 200]) < 0.02 * full);
}

/// "A voice lasts at least two ramps" (#443) holds after a change too: a short note that has
/// passed its end in the score, because its ramps do not shrink, still ends without a cut.
#[test]
fn f_287_a_short_note_keeps_its_two_ramps() {
    let short = score(
        1.0,
        vec![track("sine", TrackRole::Data, vec![note(0.0, 0.01, 0.0)])],
    );
    for (before, after) in [(4.0, 0.25), (1.0, 4.0), (0.25, 4.0), (4.0, 1.0)] {
        for at in [1, 100, 200, 239] {
            let end = ends_at(&short, before, at, after);
            assert!(end >= 480, "{before} to {after} at {at}: {end} frames");
            let heard = changed(&short, before, at, after, 4_000);
            let natural = worst_step(&changed(&short, before, 0, before, 4_000));
            assert!(worst_step(&heard) <= 1.2 * natural);
        }
    }
}

/// Every built-in timbre follows, whatever its envelope is doing: a mallet decays through
/// nearly the whole note. So do the earcons of a score that decay.
#[test]
fn f_287_every_timbre_ends_where_the_new_speed_ends_it() {
    let one =
        |instrument: &str, event| score(1.0, vec![track(instrument, TrackRole::Data, vec![event])]);
    let mut scores: Vec<(String, Score, f64)> = Instrument::ALL
        .into_iter()
        .map(|i| (i.name().to_owned(), one(i.name(), note(0.0, 0.6, 0.0)), 0.6))
        .collect();
    for kind in [EarconKind::Landmark, EarconKind::Stream] {
        let earcon = sonarithm_core::Earcon::new(Seconds(0.0), kind);
        scores.push((
            format!("{kind:?}"),
            one("sine", ScoreEvent::Earcon(earcon)),
            crate::plan::earcon_duration(kind).0,
        ));
    }
    for (what, score, seconds) in &scores {
        for (before, after) in [(1.0, 0.5), (1.0, 2.0)] {
            // A third of the way in.
            let at = (seconds * 16_000.0) as usize;
            let end = score_frame(before, at, after, ends_at(score, before, at, after));
            assert!(
                (end - seconds * 48_000.0).abs() <= after.max(1.0),
                "{what}, {before} to {after}: ends at score frame {end}"
            );
        }
    }
}

/// An audified series is not left without samples under a ramp that outlasts it: here it is a
/// constant, whose end would be a step.
#[test]
fn sdr_22_an_audified_series_does_not_run_out_under_its_release() {
    let series = |frames: usize| {
        let event = Audify::new(Seconds(0.0), 48_000.0, vec![0.5; frames]);
        score(
            1.0,
            vec![track(
                "sine",
                TrackRole::Data,
                vec![ScoreEvent::Audify(event)],
            )],
        )
    };
    // The release takes 240 frames. The second one is short enough for its two ramps to count.
    for (frames, at) in [
        (19_200, 18_900),
        (19_200, 18_959),
        (19_200, 18_700),
        (1_000, 100),
        (1_000, 700),
    ] {
        for after in [1.5, 2.0, 4.0] {
            let heard = changed(&series(frames), 1.0, at, after, at + 2_000);
            let step = worst_step(&heard);
            // A 5 ms ramp moves by at most π/2 of the level in 240 frames.
            assert!(step < 0.5 * 0.0071, "{frames} at {at} to {after}: {step}");
        }
    }
}

/// A short series that was read more slowly, for the ramps to fit, is still read to its end
/// after another change.
#[test]
fn f_287_a_short_series_is_read_to_its_end_after_two_changes() {
    // Silent but for its last quarter.
    let samples = (0..960).map(|i| if i < 720 { 0.0 } else { 0.5 }).collect();
    let score = score(
        1.0,
        vec![track(
            "sine",
            TrackRole::Data,
            vec![ScoreEvent::Audify(Audify::new(
                Seconds(0.0),
                48_000.0,
                samples,
            ))],
        )],
    );
    let script = [
        (0, Command::Play),
        (48, Command::SetSpeed(4.0)),
        (198, Command::SetSpeed(0.25)),
    ];
    let heard = play(&mut graph(&score, 256), &script, 2_000, 256);
    // It ends at 198 + (960 - 648) / 0.25, with a release of 240 frames.
    assert!(heard[..700].iter().all(|s| s.abs() < 1e-6));
    assert!(heard[1_100] > 0.3, "{}", heard[1_100]);
    assert!(heard[1_446..].iter().all(|s| s.abs() < 1e-6));
    assert!(worst_step(&heard[1_100..]) < 0.5 * 0.0071);
}

/// The second glide of a track, with pan, brightness and level moving and a filter: both
/// channels and the pitch are at each place what they are at the new speed throughout.
#[test]
fn f_287_a_later_glide_follows_with_all_it_moves() {
    let point = |t: f64, cents: f64, gain: f64, pan: f64, brightness: f64| {
        let mut point = Breakpoint::new(Seconds(t), Cents(cents));
        (point.gain, point.pan, point.brightness) = (Db(gain), Pan(pan), brightness);
        point
    };
    let first = vec![
        point(0.0, 1_200.0, 0.0, 0.0, 0.5),
        point(0.1, 1_200.0, 0.0, 0.0, 0.5),
        point(0.2, 1_200.0, 0.0, 0.0, 0.5),
    ];
    let second = vec![
        point(0.3, -900.0, -6.0, -0.8, 0.2),
        point(0.6, -600.0, -12.0, 0.8, 0.2),
        point(1.0, 0.0, -3.0, -0.8, 0.9),
        point(1.4, -300.0, -12.0, 0.8, 0.1),
        point(1.8, 300.0, -3.0, 0.0, 0.5),
    ];
    let glides = [(0.0, 0.2, first), (0.3, 1.8, second)]
        .map(|(from, to, curve)| ScoreEvent::Glide(Glide::new(Seconds(from), Seconds(to), curve)));
    let score = score(2.0, vec![track("saw", TrackRole::Data, glides.to_vec())]);
    for (before, after) in [(1.0, 0.5), (1.0, 1.5), (1.0, 2.0)] {
        let at = 33_600;
        let run = |script: &[(usize, Command)], frames| {
            play_both(&mut graph(&score, 256), script, frames, 256)
        };
        let heard = run(
            &[
                (0, Command::SetSpeed(before)),
                (0, Command::Play),
                (at, Command::SetSpeed(after)),
            ],
            device_frame(before, at, after, 86_400.0),
        );
        let steady = run(
            &[(0, Command::SetSpeed(after)), (0, Command::Play)],
            (86_400.0 / after) as usize,
        );
        for second in [0.75, 0.95, 1.05, 1.3, 1.6] {
            let target = second * 48_000.0;
            let there = device_frame(before, at, after, target);
            let then = (target / after) as usize;
            for (heard, steady) in heard.iter().zip(&steady) {
                let ratio = level_at(heard, there) / level_at(steady, then);
                let off = cents_between(pitch_at(heard, there), pitch_at(steady, then));
                assert!(
                    (0.93..1.08).contains(&ratio) && off.abs() < 12.0,
                    "to {after}, {second} s: level {ratio}, {off} cents"
                );
            }
        }
    }
}

/// #443: chords whose releases still ring when the speed goes up have the other half of the
/// pool, so the chords that follow at once steal nothing.
#[test]
fn issue_443_releases_that_ring_on_after_a_speed_up_steal_nothing() {
    let chords = (0..16)
        .flat_map(|k| [0.0, 400.0, 700.0].map(|cents| note(f64::from(k) * 0.35, 0.35, cents)))
        .collect();
    let score = score(6.0, vec![track("sine", TrackRole::Data, chords)]);
    let mut graph = graph(&score, 64);
    assert_eq!(graph.plan().tracks[0].polyphony, 3);
    // 200 frames into the release of the first chord, which then rings into the second.
    let at = 4 * 16_800 - 1_720;
    let script = [
        (0, Command::SetSpeed(0.25)),
        (0, Command::Play),
        (at, Command::SetSpeed(4.0)),
    ];
    play(&mut graph, &script, at + 1_000, 64);
    assert_eq!(graph.stats().active_voices, 6, "both chords sound");
    play(&mut graph, &[], 60_000, 64);
    assert_eq!(graph.stats().stolen, 0);
}

/// Setting the speed that is already set changes nothing, not one bit. Neither does a change
/// that is taken back before the next block, but for the rounding of the position, which is
/// exact here.
#[test]
fn f_287_the_same_speed_again_changes_no_bit() {
    let score = busy_score();
    for speed in [1.0, 1.5, 0.3] {
        let run = |commands: &[f64]| {
            let mut graph = graph(&score, 256);
            let mut script = vec![(0, Command::SetSpeed(speed)), (0, Command::Play)];
            for at in [10_001, 20_000, 30_123] {
                script.extend(commands.iter().map(|s| (at, Command::SetSpeed(*s))));
            }
            play(&mut graph, &script, 80_000, 256)
        };
        let kept = run(&[]);
        assert!(run(&[speed]) == kept, "the same speed, {speed}");
        for none in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(run(&[none]) == kept, "{none} is no speed");
        }
    }
    let run = |commands: &[f64]| {
        let mut graph = graph(&score, 256);
        let mut script = vec![(0, Command::Play)];
        for at in [10_001, 20_000, 30_123] {
            script.extend(commands.iter().map(|s| (at, Command::SetSpeed(*s))));
        }
        play(&mut graph, &script, 80_000, 256)
    };
    assert!(run(&[4.0, 1.0]) == run(&[]), "taken back at once");
    assert!(
        run(&[4.0, 0.25, 2.0]) == run(&[2.0]),
        "the last of several counts"
    );
}

/// The output does not depend on how the host cuts its blocks, also after changes of speed.
#[test]
fn f_287_block_size_does_not_matter_after_a_change() {
    let score = busy_score();
    let run = |block: usize| {
        let mut graph = graph(&score, 4_096);
        let script = [
            (0, Command::Play),
            (6_001, Command::SetSpeed(1.5)),
            (20_017, Command::SetSpeed(0.5)),
            (41_333, Command::SetSpeed(2.0)),
        ];
        play(&mut graph, &script, 90_000, block)
    };
    let reference = run(256);
    assert!(reference.iter().any(|s| s.abs() > 0.05), "it is audible");
    for block in [1, 63, 1_000, 4_096] {
        assert!(run(block) == reference, "block {block}");
    }
}

/// A change and its way back leave a voice where the transport is: nothing adds up.
#[test]
fn f_287_many_changes_do_not_drift() {
    let score = rising();
    let mut graph = graph(&score, 256);
    let mut script = vec![(0, Command::Play)];
    let (mut at, mut position, mut speed) = (0_usize, 0.0, 1.0);
    // 60 changes in the first two seconds, at uneven frames.
    for k in 0..60_usize {
        let next = at + 777 + 13 * (k % 7);
        position += (next - at) as f64 * speed;
        at = next;
        speed = [1.5, 0.7, 2.0, 0.9, 1.0, 0.25][k % 6];
        script.push((at, Command::SetSpeed(speed)));
    }
    let end = at + ((192_000.0 - position) / speed) as usize;
    let heard = play(&mut graph, &script, end, 256);
    for target in [130_000.0, 170_000.0] {
        assert!(target > position, "past the changes");
        let there = at + ((target - position) / speed) as usize;
        let written = 440.0 * sonarithm_core::math::exp2(target / 96_000.0);
        let off = cents_between(pitch_at(&heard, there), written);
        assert!(off.abs() < 3.0, "{off} cents at {target}");
    }
}

/// A change while paused: the sound goes on from its place at the new speed, exactly as if
/// the speed had been set before a seek there.
#[test]
fn f_287_a_change_while_paused_counts_from_play() {
    let score = rising();
    for (_, after) in CHANGES {
        let mut paused = graph(&score, 256);
        let script = [
            (0, Command::Play),
            (48_000, Command::Pause),
            (50_000, Command::SetSpeed(after)),
            (52_000, Command::Play),
        ];
        let resumed = play(&mut paused, &script, 90_000, 256);
        let mut fresh = graph(&score, 256);
        let script = [
            (0, Command::SetSpeed(after)),
            (0, Command::Seek(Frames(48_000))),
            (52_000, Command::Play),
        ];
        let expected = play(&mut fresh, &script, 90_000, 256);
        assert!(resumed[52_000..] == expected[52_000..], "speed {after}");
        assert!(level_at(&resumed, 56_000) > 0.1, "it sounds");
    }
}

/// A seek or Play and a change of speed in one block: the order makes no difference, because
/// nothing has sounded in between. Most of a short note would be lost otherwise.
#[test]
fn f_287_a_change_of_speed_right_after_a_seek_is_as_good_as_before_it() {
    let short = score(
        1.0,
        vec![track("sine", TrackRole::Data, vec![note(0.0, 0.16, 0.0)])],
    );
    for (what, score, target) in [
        ("a short note", &short, 1_000),
        ("a glide", &rising(), 50_001),
        ("many sounds", &busy_score(), 20_000),
    ] {
        for (before, after) in CHANGES {
            let run = |seek_first: bool| {
                let mut commands = [
                    (0, Command::Seek(Frames(target))),
                    (0, Command::SetSpeed(after)),
                ];
                if !seek_first {
                    commands.reverse();
                }
                let start = [(0, Command::SetSpeed(before)), (0, Command::Play)];
                let script = [&start[..], &commands[..]].concat();
                play(&mut graph(score, 256), &script, 10_000, 256)
            };
            let heard = run(true);
            assert!(heard == run(false), "{what}, {before} to {after}");
            let peak = heard.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.1, "{what}, {before} to {after}: a peak of {peak}");
        }
    }
}

/// Live cues and live earcons run at speed 1 whatever the transport does.
#[test]
fn f_287_live_cues_and_earcons_keep_their_length() {
    // A track that is silent for the time the cues sound.
    let silent = score(
        4.0,
        vec![track("sine", TrackRole::Data, vec![note(3.0, 0.5, 0.0)])],
    );
    let cue = Command::Cue(Cue {
        frequency: Hz(880.0),
        gain: Db(-6.0),
        pan: Pan::CENTRE,
        instrument: Instrument::Mallet,
        duration: Seconds(0.12),
    });
    for command in [cue, Command::Earcon(crate::EarconSound::Alarm)] {
        let run = |speed: Option<f64>| {
            let mut graph = graph(&silent, 256);
            let mut script = vec![(0, Command::Play), (1_000, command)];
            script.extend(speed.map(|speed| (2_000, Command::SetSpeed(speed))));
            play(&mut graph, &script, 33_000, 256)
        };
        let kept = run(None);
        assert!(kept.iter().any(|s| s.abs() > 0.05), "it is audible");
        for speed in [0.5, 1.5, 4.0] {
            assert!(run(Some(speed)) == kept, "{command:?} at {speed}");
        }
    }
}

/// #443: a held note that kept its length after a speed-up would overlap more notes than the
/// plan counts. Notes that follow one another go on needing one voice.
#[test]
fn issue_443_a_speed_up_does_not_stack_held_notes() {
    let notes = (0..6).map(|k| note(f64::from(k) * 0.5, 0.5, 0.0)).collect();
    let score = score(3.0, vec![track("sine", TrackRole::Data, notes)]);
    let mut graph = graph(&score, 256);
    assert_eq!(graph.plan().tracks[0].polyphony, 1);
    graph.apply(Command::SetSpeed(0.25));
    graph.apply(Command::Play);
    let mut out = [0.0; 2];
    let mut most = 0;
    for frame in 0..100_000 {
        if frame == 20_000 {
            graph.apply(Command::SetSpeed(4.0));
        }
        graph.process(&mut out);
        most = most.max(graph.stats().active_voices);
    }
    assert_eq!(most, 1, "one note at a time");
    assert_eq!(graph.stats().stolen, 0);
}

/// Earcons of the score end like every other voice of a track, and their pitch and pace stay.
#[test]
fn f_287_an_earcon_of_the_score_ends_where_the_new_speed_ends_it() {
    let alarm = sonarithm_core::Earcon::new(Seconds(0.0), EarconKind::Alarm);
    let score = score(
        1.0,
        vec![track(
            "sine",
            TrackRole::Earcon,
            vec![ScoreEvent::Earcon(alarm)],
        )],
    );
    // 600 ms of alarm: 28 800 frames, a third of them played.
    let end = ends_at(&score, 1.0, 9_600, 2.0);
    assert!(end.abs_diff(9_600 + 9_600) <= 1, "{end}");
    // Up to its release, 240 frames, it sounds as it would have.
    let (kept, heard) = (
        changed(&score, 1.0, 0, 1.0, 19_200),
        changed(&score, 1.0, 9_600, 2.0, 19_200),
    );
    assert!(heard[..18_950] == kept[..18_950] && level_at(&kept, 10_000) > 0.01);
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// Whatever the speeds and the moments of the changes, a note, a glide and an
    /// audification are over at their score frame, or one shortest ramp (5 ms) after it. Only a
    /// change during the release, which finishes as it is, can move that, by the release. The
    /// output never steps.
    #[test]
    fn f_287_voices_end_with_the_score_whatever_the_speed_does(
        first in 0.25_f64..4.0,
        changes in prop::collection::vec((1_usize..6_000, 0.25_f64..4.0), 1..8),
        kind in 0_usize..3,
    ) {
        let length = 0.4;
        let event = match kind {
            0 => note(0.0, length, 0.0),
            1 => ScoreEvent::Glide(Glide::new(
                Seconds(0.0),
                Seconds(length),
                vec![
                    Breakpoint::new(Seconds(0.0), Cents(0.0)),
                    Breakpoint::new(Seconds(length), Cents(0.0)),
                ],
            )),
            _ => ScoreEvent::Audify(Audify::new(
                Seconds(0.0),
                48_000.0,
                (0..19_200)
                    .map(|i| {
                        let turns = f64::from(i) * 110.0 / 48_000.0;
                        sonarithm_core::math::sin(core::f64::consts::TAU * turns) as f32
                    })
                    .collect(),
            )),
        };
        // The score is longer than the event, so the transport goes on past it.
        let score = score(3.0, vec![track("sine", TrackRole::Data, vec![event])]);
        let mut graph = graph(&score, 256);
        graph.apply(Command::SetSpeed(first));
        graph.apply(Command::Play);
        let (mut samples, mut out) = (Vec::<f32>::new(), [0.0; 32]);
        let (mut at, mut next) = (0, changes.iter());
        let mut change = next.next();
        let (mut ended, mut speed, mut in_release) = (None, first, false);
        let mut device = 0;
        while ended.is_none() && device < 200_000 {
            if let Some((after, to)) = change && device == at + after {
                in_release |= (19_200.0 - graph.position()) / speed <= 1_921.0;
                speed = *to;
                graph.apply(Command::SetSpeed(speed));
                at = device;
                change = next.next();
            }
            let block = change.map_or(16, |(after, _)| (at + after - device).min(16));
            graph.process(&mut out[..2 * block]);
            samples.extend(out[..2 * block].iter().step_by(2));
            device += block;
            if graph.stats().active_voices == 0 {
                ended = Some(graph.position());
            }
        }
        let ended = ended.expect("the voice ends");
        let (early, late) = if in_release { (1_920.0, 1_920.0) } else { (0.0, 240.0) };
        // The end is seen at the end of a block of 16 frames.
        prop_assert!(ended >= 19_200.0 - 4.0 * early - 4.0, "over at {ended}");
        prop_assert!(ended <= 19_200.0 + 4.0 * late + 4.0 * 17.0, "over at {ended}");
        // The steepest a 440 Hz sine gets, or the series read at four times its speed, with
        // the ramps on top.
        let peak = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        let natural = core::f32::consts::TAU * 440.0 / 48_000.0 * peak;
        prop_assert!(worst_step(&samples) <= 1.3 * natural, "{}", worst_step(&samples));
    }
}

/// The helpers above measure what they say, on a sound whose speed never changes.
#[test]
fn the_measurements_hold_on_a_steady_glide() {
    let heard = changed(&rising(), 1.0, 0, 1.0, 192_000);
    let off = cents_between(pitch_at(&heard, 96_000), 880.0);
    assert!(off.abs() < 3.0, "{off} cents at half the way");
    assert_eq!(latency(), graph(&rising(), 256).latency());
    assert_eq!(RATE, SampleRate::HZ_48000);
    let note = Note::new(Seconds(0.0), Seconds(1.0), Cents(0.0));
    let one = score(
        2.0,
        vec![track("sine", TrackRole::Data, vec![ScoreEvent::Note(note)])],
    );
    assert_eq!(ends_at(&one, 1.0, 0, 1.0), 48_000);
}
