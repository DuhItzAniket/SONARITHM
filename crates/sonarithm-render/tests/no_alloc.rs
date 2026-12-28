// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A05-T10, coding-standards §11.5: the audio thread never allocates or frees memory.
//!
//! A scripted session drives [`Processor::process`] through every command and a plan swap
//! (testing-strategy §8: play, seek, loop, plan swap, cues, gain changes, stop). Each
//! block runs inside `allocation_counter::measure`, which counts every allocation and free
//! made by this thread; any count fails the test. Control tests show that the check fails
//! on an allocation or a free inside the measured block, and that allocations on other
//! threads are not counted. The checker replaces `assert_no_alloc`, whose BSD-1-Clause
//! licence `deny.toml` does not allow (F-038, approved by the coordinator).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use sonarithm_core::{Db, Frames, Hz, Pan, SampleRate, Seconds};
use sonarithm_render::fixtures::{BENCHMARK_SEED, benchmark_score};
use sonarithm_render::graph::{Command, Cue, GainTarget, LoopRange};
use sonarithm_render::{
    Bus, EarconSound, Graph, GraphConfig, Instrument, PlanConfig, Processor, RenderPlan, realtime,
};

fn graph(seconds: f64) -> Graph {
    let plan = RenderPlan::build(
        &benchmark_score(seconds, BENCHMARK_SEED),
        &PlanConfig::new(SampleRate::HZ_48000),
    )
    .unwrap()
    .plan;
    Graph::new(plan, GraphConfig::new(256))
}

/// Runs `f`, failing if this thread allocated or freed memory meanwhile. A free of memory
/// allocated elsewhere shows as a negative `count_current`.
fn assert_no_allocation(step: &str, block: usize, f: impl FnOnce()) {
    let info = allocation_counter::measure(f);
    assert!(
        info.count_total == 0 && info.count_current == 0,
        "{step}, block {block}: {info:?}"
    );
}

/// Processes `blocks` blocks of 256 frames, failing on any allocation or free.
fn blocks(audio: &mut Processor, out: &mut [f32], blocks: usize, step: &str) {
    for block in 0..blocks {
        assert_no_allocation(step, block, || {
            audio.process(out, Some(Duration::from_millis(block as u64)));
        });
    }
}

#[test]
fn a_scripted_session_never_allocates_on_the_audio_thread() {
    let (mut control, mut audio) = realtime(graph(6.0));
    let mut out = vec![0.0; 512];

    control.send(Command::Play);
    blocks(&mut audio, &mut out, 200, "play");
    control.send(Command::Seek(Frames(96_000)));
    blocks(&mut audio, &mut out, 50, "seek");
    control.send(Command::SetLoop(Some(LoopRange {
        start: Frames(48_000),
        end: Frames(60_000),
    })));
    blocks(&mut audio, &mut out, 200, "loop wraps");
    control.send(Command::SetGain(GainTarget::Bus(Bus::Context), Db(-20.0)));
    control.send(Command::SetGain(GainTarget::Master, Db(-6.0)));
    control.send(Command::SetGain(
        GainTarget::Duck,
        sonarithm_render::DUCK_LEVEL,
    ));
    control.send(Command::SetSpeed(1.5));
    blocks(&mut audio, &mut out, 50, "gain and speed");
    // More cues than may sound (the oldest fades) and, in one block, more than the slots
    // hold (a fading voice is stolen): F-211, B03-T09.
    let cue = Cue {
        frequency: Hz(660.0),
        gain: Db(-12.0),
        pan: Pan::CENTRE,
        instrument: Instrument::Square,
        duration: Seconds(0.12),
    };
    for _ in 0..6 {
        control.send(Command::Cue(cue));
        blocks(&mut audio, &mut out, 5, "cue");
    }
    for _ in 0..10 {
        control.send(Command::Cue(cue));
    }
    blocks(&mut audio, &mut out, 5, "cue pool full");
    // Every earcon live, more than the earcon pool holds (B03-T06).
    for sound in EarconSound::ALL {
        control.send(Command::Earcon(sound));
        blocks(&mut audio, &mut out, 3, "earcon");
    }
    // A plan swap: the new graph is built here, off the audio thread; the old one fades out
    // and is handed to the collector without being freed on the audio thread.
    control
        .swap(graph(6.0))
        .map_err(|_| "swap ring full")
        .unwrap();
    blocks(&mut audio, &mut out, 100, "plan swap");
    control.collect();
    // Two more at once: the second waits for the first one's crossfade (F-263).
    for _ in 0..2 {
        control
            .swap(graph(6.0))
            .map_err(|_| "swap ring full")
            .unwrap();
    }
    blocks(&mut audio, &mut out, 100, "a plan swap during a plan swap");
    control.collect();
    control.send(Command::SetLoop(None));
    control.send(Command::Pause);
    blocks(&mut audio, &mut out, 20, "pause");
    control.send(Command::Play);
    blocks(&mut audio, &mut out, 20, "resume");
    control.send(Command::StopAll);
    blocks(&mut audio, &mut out, 20, "stop all");
    control.send(Command::Stop);
    blocks(&mut audio, &mut out, 20, "stop");
    // A flood of commands larger than one block's cap.
    for frame in 0..300 {
        control.send(Command::Seek(Frames(frame * 100)));
    }
    control.send(Command::Play);
    blocks(&mut audio, &mut out, 20, "command flood");
    // A block larger than the graph's maximum is processed in pieces.
    let mut large = vec![0.0; 2 * 4_096];
    blocks(&mut audio, &mut large, 5, "large block");
    assert_eq!(control.state().swaps, 3);
    control.collect();
    assert_eq!(
        control.live_allocations(),
        1,
        "the retired graph was collected"
    );
}

/// C03-T05, AGENTS.md rule 2: playing, seeking into and speeding up an audification reads
/// its preallocated buffer and never allocates on the audio thread.
/// #443: a steal, and the de-click that fades the stolen voice, allocate nothing. Every
/// pool is forced to one voice so the benchmark Score steals constantly.
#[test]
fn rt_voice_steals_never_allocate_on_the_audio_thread() {
    let mut plan = RenderPlan::build(
        &benchmark_score(6.0, BENCHMARK_SEED),
        &PlanConfig::new(SampleRate::HZ_48000),
    )
    .unwrap()
    .plan;
    for track in &mut plan.tracks {
        track.voices = 1;
    }
    let (mut control, mut audio) = realtime(Graph::new(plan, GraphConfig::new(256)));
    let mut out = vec![0.0; 512];
    control.send(Command::Play);
    blocks(&mut audio, &mut out, 300, "steals");
    control.send(Command::Seek(Frames(96_000)));
    blocks(&mut audio, &mut out, 1, "seek");
    control.send(Command::Seek(Frames(120_000)));
    blocks(&mut audio, &mut out, 100, "seek inside a crossfade");
}

/// C04-T07: a stem graph taps its bus and runs the tapped limiter with preallocated
/// buffers only; the stem path shares `Graph::process` with playback.
#[test]
fn rt_stem_tap_never_allocates_on_the_audio_thread() {
    let plan = RenderPlan::build(
        &benchmark_score(4.0, BENCHMARK_SEED),
        &PlanConfig::new(SampleRate::HZ_48000),
    )
    .unwrap()
    .plan;
    for bus in Bus::ALL {
        let config = GraphConfig::new(256).with_stem(bus);
        let (mut control, mut audio) = realtime(Graph::new(plan.clone(), config));
        let mut out = vec![0.0; 512];
        control.send(Command::Play);
        blocks(&mut audio, &mut out, 200, bus.name());
    }
}

/// C04-T03: the clarinet-like and soft-pad presets play from the preallocated voice pools
/// like every other preset.
#[test]
fn rt_new_presets_never_allocate_on_the_audio_thread() {
    use sonarithm_render::EventKind;
    for instrument in [Instrument::ClarinetLike, Instrument::SoftPad] {
        let mut plan = RenderPlan::build(
            &benchmark_score(4.0, BENCHMARK_SEED),
            &PlanConfig::new(SampleRate::HZ_48000),
        )
        .unwrap()
        .plan;
        for track in &mut plan.tracks {
            track.instrument = instrument;
            for event in &mut track.events {
                if let EventKind::Tone(tone) = &mut event.kind {
                    tone.instrument = instrument;
                }
            }
        }
        let (mut control, mut audio) = realtime(Graph::new(plan, GraphConfig::new(256)));
        let mut out = vec![0.0; 512];
        control.send(Command::Play);
        blocks(&mut audio, &mut out, 200, instrument.name());
    }
}

#[test]
fn rt_audification_never_allocates_on_the_audio_thread() {
    use sonarithm_core::score::{Audify, Score, ScoreEvent, ScoreHeader, ScoreTrack};
    use sonarithm_core::{EngineId, InstrumentRef, Mode, SpecVersion, TrackId, TrackRole};
    #[expect(clippy::cast_possible_truncation, reason = "samples are f32")]
    let samples: Vec<f32> = (0..44_000)
        .map(|i| (0.8 * sonarithm_core::math::sin(0.0628 * f64::from(i))) as f32)
        .collect();
    let event = Audify::new(Seconds::ZERO, 22_000.0, samples);
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 7);
    header.duration = Seconds(2.5);
    let mut score = Score::new(header);
    let mut track = ScoreTrack::new(
        TrackId::new("audify"),
        TrackRole::Data,
        EngineId::from_static("curvasona"),
        InstrumentRef("sine".to_owned()),
    );
    track.events.push(ScoreEvent::Audify(event));
    score.tracks.push(track);
    let plan = RenderPlan::build(&score, &PlanConfig::new(SampleRate::HZ_48000))
        .unwrap()
        .plan;
    let (mut control, mut audio) = realtime(Graph::new(plan, GraphConfig::new(256)));
    let mut out = vec![0.0; 512];
    control.send(Command::Play);
    blocks(&mut audio, &mut out, 100, "audify play");
    control.send(Command::Seek(Frames(60_000)));
    blocks(&mut audio, &mut out, 50, "audify seek");
    control.send(Command::SetSpeed(1.5));
    blocks(&mut audio, &mut out, 50, "audify speed");
}

/// F-287, AGENTS rule 2: sounding glides, notes and audifications that follow changes of
/// speed, some so close to their end that the release is shortened, several in one block and
/// during a plan swap, allocate nothing.
#[test]
fn rt_a_change_of_speed_never_allocates_on_the_audio_thread() {
    use sonarithm_core::score::{Audify, Score, ScoreEvent, ScoreHeader, ScoreTrack};
    use sonarithm_core::{
        Breakpoint, Cents, EngineId, Glide, InstrumentRef, Mode, Note, SpecVersion, TrackId,
        TrackRole,
    };
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 7);
    header.duration = Seconds(8.0);
    let mut score = Score::new(header);
    let curve = (0..=800_u32)
        .map(|k| {
            Breakpoint::new(
                Seconds(f64::from(k) / 100.0),
                Cents(f64::from(k % 24) * 100.0),
            )
        })
        .collect();
    let notes = (0..156_u32)
        .map(|k| {
            let start = Seconds(f64::from(k) * 0.05);
            ScoreEvent::Note(Note::new(start, Seconds(0.2), Cents(0.0)))
        })
        .collect();
    let series = Audify::new(Seconds::ZERO, 48_000.0, vec![0.25; 384_000]);
    for (id, events) in [
        (
            "saw",
            vec![ScoreEvent::Glide(Glide::new(
                Seconds::ZERO,
                Seconds(8.0),
                curve,
            ))],
        ),
        ("mallet", notes),
        ("sine", vec![ScoreEvent::Audify(series)]),
    ] {
        let mut track = ScoreTrack::new(
            TrackId::new(id),
            TrackRole::Data,
            EngineId::from_static("numisona"),
            InstrumentRef(id.to_owned()),
        );
        track.events = events;
        score.tracks.push(track);
    }
    let plan = RenderPlan::build(&score, &PlanConfig::new(SampleRate::HZ_48000))
        .unwrap()
        .plan;
    let (mut control, mut audio) = realtime(Graph::new(plan.clone(), GraphConfig::new(256)));
    let mut out = vec![0.0; 512];
    control.send(Command::Play);
    for (round, speed) in [1.5, 0.25, 4.0, 1.0, 0.5, 2.0].into_iter().enumerate() {
        for block in 0..20 {
            control.send(Command::SetSpeed(speed + f64::from(block) / 1_000.0));
            blocks(&mut audio, &mut out, 1, "a change in every block");
        }
        for step in 0..40 {
            control.send(Command::SetSpeed(1.0 + f64::from(step) / 40.0));
        }
        blocks(&mut audio, &mut out, 1, "many changes in one block");
        if round % 2 == 0 {
            control
                .swap(Graph::new(plan.clone(), GraphConfig::new(256)))
                .map_err(|_| "swap ring full")
                .unwrap();
            for speed in [2.0, 0.5, 1.0] {
                control.send(Command::SetSpeed(speed));
                blocks(&mut audio, &mut out, 1, "a change during a plan swap");
            }
            blocks(&mut audio, &mut out, 5, "the end of the swap");
            control.collect();
        }
    }
    let state = control.state();
    assert!(
        state.graph.playing && state.graph.active_voices >= 3,
        "{state:?}"
    );
    assert_eq!(state.swaps, 3);
}

/// C04-T04, AGENTS rule 2: an external instrument's voices are built in `Graph::new`, off
/// the audio thread; note on and off, the slot table, release, reset on seek, loop and
/// Stop, Pause, a plan swap and skipped notes allocate nothing on it. The instrument here
/// is a fixed-slot sine, so any allocation counted is the graph's.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one scripted session covers every transport command"
)]
fn rt_external_instruments_never_allocate_on_the_audio_thread() {
    use std::collections::BTreeMap;

    use sonarithm_core::engine::{InstrumentVoices, PreparedInstrument};
    use sonarithm_core::score::{
        Breakpoint, Glide, Note, Score, ScoreEvent, ScoreHeader, ScoreTrack,
    };
    use sonarithm_core::{Cents, EngineId, InstrumentRef, Mode, SpecVersion, TrackId, TrackRole};

    /// A sine per slot: phase, step and gain, preallocated.
    struct SineVoices {
        rate: f64,
        slots: Vec<(bool, f64, f64, f32)>,
    }

    impl InstrumentVoices for SineVoices {
        fn note_on(&mut self, slot: usize, frequency: f64, gain: f32, _pan: f32) {
            if let Some(entry) = self.slots.get_mut(slot) {
                *entry = (
                    true,
                    0.0,
                    std::f64::consts::TAU * frequency / self.rate,
                    gain,
                );
            }
        }
        fn set_frequency(&mut self, slot: usize, frequency: f64) {
            if let Some(entry) = self.slots.get_mut(slot) {
                entry.2 = std::f64::consts::TAU * frequency / self.rate;
            }
        }
        fn set_level(&mut self, slot: usize, gain: f32, _pan: f32) {
            if let Some(entry) = self.slots.get_mut(slot) {
                entry.3 = gain;
            }
        }
        fn note_off(&mut self, slot: usize) {
            if let Some(entry) = self.slots.get_mut(slot) {
                entry.0 = false;
            }
        }
        fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                for (on, phase, step, gain) in &mut self.slots {
                    if *on {
                        #[expect(clippy::cast_possible_truncation, reason = "samples are f32")]
                        let v = sonarithm_core::math::sin(*phase) as f32 * *gain;
                        *l += v;
                        *r += v;
                        *phase += *step;
                    }
                }
            }
        }
        fn reset(&mut self) {
            self.slots.iter_mut().for_each(|entry| entry.0 = false);
        }
    }

    #[derive(Debug)]
    struct Fake;

    impl PreparedInstrument for Fake {
        #[expect(
            clippy::unnecessary_literal_bound,
            reason = "the trait returns a name borrowed from the instrument"
        )]
        fn name(&self) -> &str {
            "fake"
        }
        fn polyphony(&self) -> usize {
            3
        }
        fn voices(&self, sample_rate: u32) -> Box<dyn InstrumentVoices> {
            Box::new(SineVoices {
                rate: f64::from(sample_rate),
                slots: vec![(false, 0.0, 0.0, 0.0); 3],
            })
        }
    }

    // A note every 50 ms lasting 200 ms: four overlap, so with three slots some are
    // skipped.
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 3);
    header.duration = Seconds(4.0);
    let mut score = Score::new(header);
    let mut track = ScoreTrack::new(
        TrackId::new("lead"),
        TrackRole::Data,
        EngineId::from_static("axonote"),
        InstrumentRef("fake".to_owned()),
    );
    for k in 0..76_u32 {
        let t = Seconds(0.05 * f64::from(k));
        let note = Note::new(t, Seconds(0.2), Cents(f64::from(k % 12) * 100.0));
        track.events.push(ScoreEvent::Note(note));
    }
    // C04-T11: a glide over the whole Score, with many breakpoints, sounds in every step
    // below: it is moved, resumed after each seek, loop wrap and pause, and follows the speed.
    let curve = (0..=400_u32)
        .map(|k| {
            let cents = Cents(f64::from(k % 7) * 400.0);
            Breakpoint::new(Seconds(0.01 * f64::from(k)), cents)
        })
        .collect();
    let line = Glide::new(Seconds(0.0), Seconds(4.0), curve);
    track.events.insert(0, ScoreEvent::Glide(line));
    score.tracks.push(track);
    let instruments: BTreeMap<String, Arc<dyn PreparedInstrument>> = BTreeMap::from([(
        "fake".to_owned(),
        Arc::new(Fake) as Arc<dyn PreparedInstrument>,
    )]);
    let config = PlanConfig::new(SampleRate::HZ_48000).with_instruments(instruments);
    let plan = RenderPlan::build(&score, &config).unwrap().plan;
    assert!(plan.tracks[0].external.is_some());

    let (mut control, mut audio) = realtime(Graph::new(plan.clone(), GraphConfig::new(256)));
    let mut out = vec![0.0; 512];
    control.send(Command::Play);
    blocks(&mut audio, &mut out, 200, "external play");
    control.send(Command::Seek(Frames(96_000)));
    blocks(&mut audio, &mut out, 50, "external seek");
    control.send(Command::SetLoop(Some(LoopRange {
        start: Frames(48_000),
        end: Frames(60_000),
    })));
    blocks(&mut audio, &mut out, 200, "external loop wraps");
    control.send(Command::SetLoop(None));
    control.send(Command::SetSpeed(1.5));
    control.send(Command::Pause);
    blocks(&mut audio, &mut out, 20, "external pause");
    control.send(Command::Play);
    blocks(&mut audio, &mut out, 50, "external resume");
    control
        .swap(Graph::new(plan, GraphConfig::new(256)))
        .map_err(|_| "swap ring full")
        .unwrap();
    blocks(&mut audio, &mut out, 100, "external plan swap");
    control.collect();
    control.send(Command::Stop);
    blocks(&mut audio, &mut out, 20, "external stop");
    control.send(Command::Play);
    blocks(&mut audio, &mut out, 20, "external play again");
    control.send(Command::StopAll);
    blocks(&mut audio, &mut out, 20, "external stop all");
    let stats = control.state().graph;
    assert!(stats.skipped > 0, "{stats:?}");
}

/// Control: the checker is live, so an allocation inside a measured block fails the check.
#[test]
fn b01_t04_the_meter_window_never_allocates_and_reaches_the_control_side() {
    // The meter window (B01-T04) runs inside `Graph::process` on the audio thread; its
    // levels reach the control thread through the engine state's triple buffer, with no
    // lock.
    let (mut control, mut audio) = realtime(graph(6.0));
    let mut out = vec![0.0; 512];
    control.send(Command::Play);
    // 400 blocks of 256 frames: about 2 s, many complete 50 ms windows.
    blocks(&mut audio, &mut out, 400, "metering");
    let meter = control.state().graph.meter;
    assert!(meter.peak[0] > 0.0 && meter.peak[1] > 0.0, "{meter:?}");
    assert!(meter.peak[0] <= 1.0 && meter.peak[1] <= 1.0, "{meter:?}");
}

#[test]
#[should_panic(expected = "allocating block")]
fn an_allocation_in_the_measured_block_fails_the_check() {
    let (_control, mut audio) = realtime(graph(1.0));
    let mut out = vec![0.0; 512];
    assert_no_allocation("allocating block", 0, || {
        audio.process(&mut out, None);
        std::hint::black_box(vec![0_u8; 16]);
    });
}

/// Control: freeing memory allocated elsewhere inside a measured block fails the check too.
#[test]
#[should_panic(expected = "freeing block")]
fn a_free_in_the_measured_block_fails_the_check() {
    let (_control, mut audio) = realtime(graph(1.0));
    let mut out = vec![0.0; 512];
    let elsewhere = std::hint::black_box(vec![0_u8; 16]);
    assert_no_allocation("freeing block", 0, move || {
        audio.process(&mut out, None);
        drop(elsewhere);
    });
}

/// Control: the count is per thread. Another thread allocating throughout the measurement
/// is not counted, so the check sees only the audio thread's own allocations.
#[test]
fn allocations_on_another_thread_are_not_counted() {
    let stop = Arc::new(AtomicBool::new(false));
    let made = Arc::new(AtomicU64::new(0));
    let other = {
        let (stop, made) = (Arc::clone(&stop), Arc::clone(&made));
        std::thread::spawn(move || {
            while !stop.load(Ordering::Acquire) {
                std::hint::black_box(vec![0_u8; 64]);
                made.fetch_add(1, Ordering::Release);
            }
        })
    };
    let (_control, mut audio) = realtime(graph(1.0));
    let mut out = vec![0.0; 512];
    let before = made.load(Ordering::Acquire);
    let info = allocation_counter::measure(|| {
        for block in 0..50 {
            audio.process(&mut out, Some(Duration::from_millis(block)));
        }
        // Measure until the other thread has allocated and freed many times.
        while made.load(Ordering::Acquire) < before + 1_000 {
            std::hint::spin_loop();
        }
    });
    stop.store(true, Ordering::Release);
    other.join().unwrap();
    assert!(made.load(Ordering::Acquire) >= before + 1_000);
    assert_eq!((info.count_total, info.count_current), (0, 0), "{info:?}");
}
