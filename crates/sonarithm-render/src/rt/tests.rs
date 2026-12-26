// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

use sonarithm_core::{
    Breakpoint, Cents, Db, Earcon, EarconKind, EngineId, Frames, Glide, Hz, InstrumentRef, Mode,
    Note, Pan, SampleRate, Score, ScoreEvent, ScoreHeader, ScoreTrack, Seconds, SpecVersion,
    TrackId, TrackRole,
};

use super::*;
use crate::earcon::EarconSound;
use crate::graph::{Cue, GainTarget, GraphConfig};
use crate::plan::{Instrument, PlanConfig, RenderPlan};

/// A plan with one note per second for `seconds`.
fn graph(seconds: u32) -> Graph {
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 3);
    header.duration = Seconds(f64::from(seconds));
    let mut score = Score::new(header);
    let mut track = ScoreTrack::new(
        TrackId::new("t"),
        TrackRole::Data,
        EngineId::from_static("numisona"),
        InstrumentRef("sine".to_owned()),
    );
    track.events = (0..seconds)
        .map(|s| ScoreEvent::Note(Note::new(Seconds(f64::from(s)), Seconds(0.8), Cents(0.0))))
        .collect();
    score.tracks = vec![track];
    let plan = RenderPlan::build(&score, &PlanConfig::new(SampleRate::HZ_48000))
        .unwrap()
        .plan;
    Graph::new(plan, GraphConfig::new(256))
}

#[test]
fn commands_reach_the_audio_thread_and_state_comes_back() {
    let (mut control, mut audio) = realtime(graph(4));
    control.send(Command::Seek(Frames(48_000)));
    control.send(Command::Play);
    let mut out = vec![0.0; 512];
    audio.process(&mut out, Some(Duration::from_millis(7)));
    let state = control.state();
    assert!(state.graph.playing);
    assert_eq!(state.graph.position, Frames(48_256));
    assert_eq!(state.host_time, Some(Duration::from_millis(7)));
    assert_eq!(state.blocks, 1);
    audio.report_xruns(1);
    audio.process(&mut out, None);
    assert_eq!(control.state().xruns, 1);
}

/// 06 §4: a full ring never blocks; queued commands coalesce (the latest seek wins) and
/// arrive in order once the audio thread drains the ring.
#[test]
fn a_full_ring_coalesces_and_never_blocks() {
    let (mut control, mut audio) = realtime(graph(4));
    for frame in 0..COMMAND_CAPACITY as u64 {
        control.send(Command::SetGain(
            GainTarget::Master,
            Db(-(frame as f64) / 100.0),
        ));
    }
    assert_eq!(control.overflows(), 0);
    for frame in 1..=500_u64 {
        control.send(Command::Seek(Frames(frame)));
        control.send(Command::SetSpeed(1.0 + frame as f64 / 1_000.0));
    }
    assert_eq!(control.overflows(), 1_000);
    assert_eq!(
        control.pending.len(),
        2,
        "one seek and one speed change remain"
    );
    let mut out = vec![0.0; 512];
    // 64 commands per block: 16 blocks drain the ring, then flushing sends the rest.
    for _ in 0..16 {
        audio.process(&mut out, None);
    }
    assert_eq!(control.flush(), 0);
    audio.process(&mut out, None);
    let state = control.state();
    assert_eq!(state.graph.position, Frames(500), "the latest seek won");
    assert!((state.graph.speed - 1.5).abs() < 1e-12);
}

/// 06 §4: a plan swap keeps the transport and frees the old graph on the control thread.
#[test]
fn a_plan_swap_keeps_the_transport_and_retires_the_old_graph() {
    let (mut control, mut audio) = realtime(graph(4));
    control.send(Command::Play);
    let mut out = vec![0.0; 2 * 4_800];
    audio.process(&mut out, None);
    assert_eq!(control.live_allocations(), 1);
    control.swap(graph(6)).map_err(|_| "ring full").unwrap();
    audio.process(&mut out, None);
    let state = control.state();
    assert_eq!(state.swaps, 1);
    assert!(state.graph.playing);
    assert_eq!(state.graph.position, Frames(9_600));
    // The old graph fades out for 20 ms, then the audio thread hands it to the collector.
    audio.process(&mut out, None);
    assert_eq!(control.live_allocations(), 2, "queued, not yet freed");
    control.collect();
    assert_eq!(control.live_allocations(), 1);
}

/// F-269: a live window after a gap is far past the end of the one before, and the seek to it
/// is sent with the swap. The audio thread applies commands first, on the old, shorter graph.
/// The new graph starts where the seek went, also when the swap waits for another's crossfade.
#[test]
fn a_seek_past_the_end_goes_there_in_the_next_plan() {
    let seconds = |seconds: u64| Frames(seconds * 48_000);
    let (mut control, mut audio) = realtime(bed_window("bed", 0.0, 1.0));
    let mut out = vec![0.0; 2 * 480];
    control.send(Command::Play);
    audio.process(&mut out, None);
    let mut after = |control: &mut Controller, end: f64, seek: Option<u64>| {
        let next = bed_window("bed", end - 1.0, end);
        control.swap(next).map_err(|_| "ring full").unwrap();
        if let Some(target) = seek {
            control.send(Command::Seek(seconds(target)));
        }
        audio.process(&mut out, None);
        control.state().graph.position.0
    };
    assert_eq!(after(&mut control, 60.0, Some(58)), seconds(58).0 + 480);
    // 10 ms later the first crossfade still runs, so this swap waits and takes the seek along.
    let waiting = after(&mut control, 120.0, Some(118));
    assert!(
        waiting < seconds(61).0,
        "still in the shorter plan: {waiting}"
    );
    for _ in 0..4 {
        audio.process(&mut out, None);
    }
    let there = control.state().graph.position.0;
    assert!((seconds(118).0..seconds(119).0).contains(&there), "{there}");
    // It is used once, and a later seek or a stop replaces it.
    for command in [Command::Seek(Frames(480)), Command::Stop] {
        control.send(Command::Seek(seconds(500)));
        control.send(command);
        control
            .swap(bed_window("bed", 0.0, 600.0))
            .map_err(|_| "ring full")
            .unwrap();
        for _ in 0..4 {
            audio.process(&mut out, None);
        }
        let position = control.state().graph.position.0;
        assert!(position < seconds(1).0, "{position}");
    }
}

/// F-269: a live stream that has run dry goes on where it ended when the next window comes.
/// One that was paused, stopped or silenced since does not start by itself (A11Y-15).
#[test]
fn a_plan_that_ran_out_goes_on_in_the_next_one() {
    for (command, plays) in [
        (None, true),
        (Some(Command::Pause), false),
        (Some(Command::Stop), false),
        (Some(Command::StopAll), false),
    ] {
        let (mut control, mut audio) = realtime(bed_window("bed", 0.0, 0.1));
        let mut out = vec![0.0; 2 * 4_800];
        control.send(Command::Play);
        for _ in 0..3 {
            audio.process(&mut out, None);
        }
        assert!(!control.state().graph.playing, "it has run out");
        if let Some(command) = command {
            control.send(command);
            audio.process(&mut out, None);
        }
        let before = control.state().graph.position.0;
        control
            .swap(bed_window("bed", 0.0, 1.0))
            .map_err(|_| "ring full")
            .unwrap();
        audio.process(&mut out, None);
        let state = control.state().graph;
        assert_eq!(state.playing, plays, "after {command:?}");
        let moved = if plays { 4_800 } else { 0 };
        assert_eq!(state.position.0, before + moved, "after {command:?}");
    }
}

/// A graph of one track with `events`, lasting `seconds`.
fn one_track(
    id: &str,
    role: TrackRole,
    instrument: &str,
    seconds: f64,
    events: Vec<ScoreEvent>,
) -> Graph {
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Monitoring, 3);
    header.duration = Seconds(seconds);
    let mut score = Score::new(header);
    let mut track = ScoreTrack::new(
        TrackId::new(id),
        role,
        EngineId::from_static("sonotrace"),
        InstrumentRef(instrument.to_owned()),
    );
    track.events = events;
    score.tracks = vec![track];
    let plan = RenderPlan::build(&score, &PlanConfig::new(SampleRate::HZ_48000))
        .unwrap()
        .plan;
    Graph::new(plan, GraphConfig::new(256))
}

/// One steady glide over a live window from `start` to `end`, like SONOTRACE's monitoring
/// bed: a dark triangle at A3 on the monitor bus.
fn bed_window(id: &str, start: f64, end: f64) -> Graph {
    let curve = [start, end].map(|t| {
        let mut point = Breakpoint::new(Seconds(t), Cents(-1_200.0));
        point.brightness = 0.15;
        point
    });
    let glide = Glide::new(Seconds(start), Seconds(end), curve.to_vec());
    one_track(
        id,
        TrackRole::Monitor,
        "triangle",
        end,
        vec![ScoreEvent::Glide(glide)],
    )
}

fn bed() -> Graph {
    bed_window("monitor-bed", 0.0, 10.0)
}

/// The left channel from 1.03 s, past the start-up ramp, sending `command` at that moment
/// and swapping in one graph of `swaps` at the start of each second. At 1.03 s the bed is
/// 0.6 of a cycle in, so a voice restarted at phase 0 would nearly cancel it.
fn from_a_second(
    first: Graph,
    command: Option<Command>,
    seconds: usize,
    swaps: Vec<Graph>,
) -> Vec<f32> {
    let (mut control, mut audio) = realtime(first);
    control.send(Command::Play);
    let mut out = vec![0.0; 2 * 480];
    for _ in 0..103 {
        audio.process(&mut out, None);
    }
    if let Some(command) = command {
        control.send(command);
        audio.process(&mut out, None);
    }
    let mut swaps = swaps.into_iter();
    let mut heard = Vec::with_capacity(seconds * 48_000);
    for _ in 0..seconds {
        if let Some(graph) = swaps.next() {
            control.swap(graph).map_err(|_| "ring full").unwrap();
        }
        for _ in 0..100 {
            audio.process(&mut out, None);
            heard.extend(out.iter().step_by(2));
        }
    }
    heard
}

/// Fails if two renders differ by more than 1 % of the first one's peak.
fn assert_same_sound(what: &str, kept: &[f32], swapped: &[f32]) {
    let apart = kept
        .iter()
        .zip(swapped)
        .fold(0.0_f32, |most, (a, b)| most.max((a - b).abs()));
    let peak = kept.iter().fold(0.0_f32, |most, s| most.max(s.abs()));
    assert!(peak > 1e-3, "{what} is audible: {peak}");
    assert!(
        apart < 0.01 * peak,
        "a swap changed {what} by {apart}, against a peak of {peak}"
    );
}

/// F-263, NFR-10: the start-up ramp belongs to an opening stream. A swap into a playing one
/// must not take the whole mix 20 dB down again.
#[test]
fn nfr_10_a_plan_swap_keeps_the_master_level() {
    // From 40 ms, past the swap's crossfade, to 100 ms.
    let level = |heard: &[f32]| {
        let window = &heard[1_920..4_800];
        (window.iter().map(|s| s * s).sum::<f32>() / window.len() as f32).sqrt()
    };
    let (kept, swapped) = (
        level(&from_a_second(bed(), None, 1, Vec::new())),
        level(&from_a_second(bed(), None, 1, vec![bed()])),
    );
    // Within 1 dB either way.
    let ratio = swapped / kept;
    assert!(
        (0.89..1.12).contains(&ratio),
        "the level changed by a factor of {ratio}"
    );
}

/// F-263, F-262: the monitoring bed plays on through one live window after another, each
/// with its own glide that starts a second later. It neither restarts nor dips.
#[test]
fn a_plan_swap_does_not_restart_a_sounding_glide() {
    let windows = (1..=4_u32)
        .map(|k| bed_window("monitor-bed", f64::from(k), f64::from(k) + 10.0))
        .collect();
    assert_same_sound(
        "the bed",
        &from_a_second(bed(), None, 4, Vec::new()),
        &from_a_second(bed(), None, 4, windows),
    );
}

/// F-263: notes, earcons and live cues that are sounding go on through a swap. A mallet is
/// not struck again, and an earcon does not play again from its beginning.
#[test]
fn a_plan_swap_carries_on_notes_earcons_and_live_cues() {
    /// A name, the graph played and swapped in, and a command sent just before.
    type Case<'a> = (&'a str, &'a dyn Fn() -> Graph, Option<Command>);

    let mallet = || {
        let note = Note::new(Seconds(1.0), Seconds(0.8), Cents(0.0));
        one_track(
            "notes",
            TrackRole::Data,
            "mallet",
            4.0,
            vec![ScoreEvent::Note(note)],
        )
    };
    let earcon = || {
        let earcon = Earcon::new(Seconds(1.0), EarconKind::Stream);
        one_track(
            "monitor-events",
            TrackRole::Earcon,
            "sine",
            4.0,
            vec![ScoreEvent::Earcon(earcon)],
        )
    };
    let cue = Command::Cue(Cue {
        frequency: Hz(660.0),
        gain: Db(-12.0),
        pan: Pan::CENTRE,
        instrument: Instrument::Square,
        duration: Seconds(0.12),
    });
    let heard = |graph: &dyn Fn() -> Graph, command, swap: bool| {
        let swaps = if swap { vec![graph()] } else { Vec::new() };
        from_a_second(graph(), command, 1, swaps)
    };
    let sine = || graph(4);
    let cases: [Case<'_>; 5] = [
        ("a mallet note", &mallet, None),
        ("a sine note", &sine, None),
        ("an earcon", &earcon, None),
        ("a live cue", &sine, Some(cue)),
        (
            "a live earcon",
            &sine,
            Some(Command::Earcon(EarconSound::Landmark)),
        ),
    ];
    for (what, graph, command) in cases {
        assert_same_sound(
            what,
            &heard(graph, command, false),
            &heard(graph, command, true),
        );
    }
}

/// One second of `graph()` from 1.03 s at `speed`, set `change` blocks of 240 frames after a
/// swap to an equal graph (before it, in the same block, for 0), and the same without a swap.
fn change_near_a_swap(graph: &dyn Fn() -> Graph, change: usize, speed: f64) -> [Vec<f32>; 2] {
    [false, true].map(|swap| {
        let (mut control, mut audio) = realtime(graph());
        control.send(Command::Play);
        let mut out = vec![0.0; 2 * 240];
        for _ in 0..206 {
            audio.process(&mut out, None);
        }
        let mut heard = Vec::with_capacity(48_000);
        for block in 0..200 {
            if swap && block == 0 {
                control.swap(graph()).map_err(|_| "ring full").unwrap();
            }
            if block == change {
                control.send(Command::SetSpeed(speed));
            }
            audio.process(&mut out, None);
            heard.extend(out.iter().step_by(2));
        }
        assert_eq!(control.state().swaps, u64::from(swap));
        heard
    })
}

/// F-287: a change of speed in the block of a plan swap, or during its crossfade, reaches the
/// voices of both graphs, so a sound both hold goes on as it does without the swap.
#[test]
fn f_287_a_change_of_speed_during_a_plan_swap_keeps_the_sound() {
    let sound = |instrument: &'static str, event: fn() -> ScoreEvent| {
        move || one_track("sound", TrackRole::Data, instrument, 6.0, vec![event()])
    };
    let held = || ScoreEvent::Note(Note::new(Seconds(1.0), Seconds(3.0), Cents(0.0)));
    let audified = || {
        #[expect(clippy::cast_possible_truncation, reason = "samples are f32")]
        let samples = (0..192_000)
            .map(|i| {
                let i = f64::from(i);
                (0.5 * sonarithm_core::math::sin(i * (0.02 + i * 1e-7))) as f32
            })
            .collect();
        ScoreEvent::Audify(sonarithm_core::Audify::new(Seconds(0.0), 48_000.0, samples))
    };
    let (sine, mallet) = (sound("sine", held), sound("mallet", held));
    // Resampled once: that takes far longer than playing it.
    let series = sound("sine", audified)().plan().clone();
    let series = || Graph::new(series.clone(), GraphConfig::new(256));
    let cases: [(&str, &dyn Fn() -> Graph); 4] = [
        ("a note", &sine),
        ("a mallet note", &mallet),
        ("an audification", &series),
        ("a steady glide", &bed),
    ];
    for (what, graph) in cases {
        // The crossfade is over in the fifth block.
        for change in [0, 1, 2, 3, 6] {
            for speed in [0.5, 1.5, 2.0] {
                let [kept, swapped] = change_near_a_swap(graph, change, speed);
                let what = format!("{what}, speed {speed} after {change} blocks");
                assert_same_sound(&what, &kept, &swapped);
            }
        }
    }
}

/// F-287, F-263: a release that a change of speed made shorter goes on through a swap that
/// comes before it is over.
#[test]
fn f_287_a_shortened_release_goes_on_through_a_plan_swap() {
    let graph = || {
        let note = Note::new(Seconds(1.0), Seconds(0.5), Cents(0.0));
        one_track(
            "sound",
            TrackRole::Data,
            "sine",
            4.0,
            vec![ScoreEvent::Note(note)],
        )
    };
    let [kept, swapped] = [false, true].map(|swap| {
        let (mut control, mut audio) = realtime(graph());
        control.send(Command::Play);
        let mut out = vec![0.0; 2 * 240];
        let mut heard = Vec::new();
        for block in 0..330 {
            // 2 400 frames before the end, 480 before the release: 600 are left at speed 4.
            if block == 290 {
                control.send(Command::SetSpeed(4.0));
            }
            if swap && block == 291 {
                control.swap(graph()).map_err(|_| "ring full").unwrap();
            }
            audio.process(&mut out, None);
            if block >= 290 {
                heard.extend(out.iter().step_by(2));
            }
        }
        heard
    });
    assert_same_sound("the end of a note", &kept, &swapped);
    // The limiter's delay, and the 600 frames.
    assert!(kept[702..].iter().all(|s| s.abs() < 1e-6), "it has ended");
}

/// F-263: a sound the new plan does not hold fades out, without a step.
#[test]
fn a_plan_swap_fades_out_a_track_the_new_plan_drops() {
    let kept = from_a_second(bed(), None, 1, Vec::new());
    let dropped = from_a_second(bed(), None, 1, vec![bed_window("other", 5.0, 6.0)]);
    let step = |heard: &[f32]| {
        heard
            .windows(2)
            .fold(0.0_f32, |most, pair| most.max((pair[1] - pair[0]).abs()))
    };
    assert!(step(&dropped) <= 1.1 * step(&kept), "no click");
    // The limiter's delay and the 20 ms crossfade are over well within 30 ms.
    assert!(dropped[1_440..].iter().all(|s| s.abs() < 1e-6), "silent");
}

/// F-263: a swap that arrives during another's crossfade waits for its end, so the gains of
/// the graphs being mixed always add to 1.
#[test]
fn a_swap_during_a_swap_waits_for_the_crossfade() {
    let (mut control, mut audio) = realtime(bed());
    control.send(Command::Play);
    let mut out = vec![0.0; 2 * 480];
    for _ in 0..100 {
        audio.process(&mut out, None);
    }
    control.swap(bed()).map_err(|_| "ring full").unwrap();
    audio.process(&mut out, None);
    assert_eq!(control.state().swaps, 1);
    // 10 ms into the first swap, which takes 22 ms: the limiter's delay and the crossfade.
    control.swap(bed()).map_err(|_| "ring full").unwrap();
    for _ in 0..2 {
        audio.process(&mut out, None);
        assert_eq!(control.state().swaps, 1, "the first swap is still fading");
    }
    audio.process(&mut out, None);
    let state = control.state();
    assert_eq!(state.swaps, 2, "then the second one is taken");
    assert!(state.graph.playing);
    assert_eq!(state.graph.position, Frames(104 * 480));
    for _ in 0..3 {
        audio.process(&mut out, None);
    }
    control.collect();
    assert_eq!(control.live_allocations(), 1, "both old graphs are gone");
}

/// F-263: only a sounding graph is faded over. Playback that starts right after a swap into
/// a stopped transport is, sample for sample, what it is without the swap.
#[test]
fn a_swap_into_a_stopped_transport_changes_nothing() {
    let play = |swap: bool| {
        let (mut control, mut audio) = realtime(bed());
        let mut out = vec![0.0; 2 * 64];
        for _ in 0..100 {
            audio.process(&mut out, None);
        }
        if swap {
            control.swap(bed()).map_err(|_| "ring full").unwrap();
        }
        audio.process(&mut out, None);
        control.send(Command::Play);
        let mut heard = Vec::new();
        for _ in 0..100 {
            audio.process(&mut out, None);
            heard.extend_from_slice(&out);
        }
        heard
    };
    let kept = play(false);
    assert!(kept.iter().any(|s| s.abs() > 1e-3), "the bed is audible");
    // The first sample that differs, not two long lists of samples.
    let differs = play(true)
        .iter()
        .zip(&kept)
        .position(|(a, b)| a.to_bits() != b.to_bits());
    assert_eq!(differs, None);
}

#[test]
fn a_third_waiting_swap_is_refused() {
    let (mut control, _audio) = realtime(graph(1));
    assert!(control.swap(graph(1)).is_ok());
    assert!(control.swap(graph(1)).is_ok());
    assert!(control.swap(graph(1)).is_err());
}

/// testing-strategy §8: the command ring, the plan swap and the collector under shuttle's
/// randomized schedules. The control thread sends seeks and swaps while the audio thread
/// renders; every schedule must end with the last seek applied, every swap taken, and every
/// retired graph freed by the collector.
#[test]
fn shuttle_the_rt_protocol_under_random_schedules() {
    shuttle::check_random(
        || {
            let (mut control, audio) = realtime(graph(2));
            let worker = shuttle::thread::spawn(move || {
                let mut audio = audio;
                let mut out = vec![0.0; 128];
                for _ in 0..40 {
                    audio.process(&mut out, None);
                    shuttle::thread::yield_now();
                }
                audio
            });
            let mut swapped = 0;
            for frame in 1..=20_u64 {
                control.send(Command::Seek(Frames(frame * 100)));
                if frame % 7 == 0 && control.swap(graph(2)).is_ok() {
                    swapped += 1;
                }
                control.collect();
                shuttle::thread::yield_now();
            }
            let mut audio = worker.join().unwrap();
            let mut out = vec![0.0; 2 * 2_048];
            while control.flush() > 0 {
                audio.process(&mut out, None);
            }
            // Drain any command or swap still in the rings, then let retiring graphs go.
            for _ in 0..4 {
                audio.process(&mut out, None);
            }
            let state = control.state();
            assert_eq!(state.swaps, swapped);
            assert_eq!(state.graph.position, Frames(2_000), "the last seek wins");
            control.collect();
            assert_eq!(
                control.live_allocations(),
                1,
                "only the current graph is alive"
            );
            drop(audio);
            control.collect();
            assert_eq!(control.live_allocations(), 0);
        },
        200,
    );
}
