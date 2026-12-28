// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! C04-T04: external instruments (`PlanConfig::instruments`) in the plan and the graph.
//!
//! A fake instrument, defined here, plays a deterministic sine per slot and logs every call
//! with the device frame it arrived at, so the tests check the plan's resolution order,
//! sample-accurate note on and off, block-size invariance, the slot limit, seek and Stop,
//! and stems without a `SoundFont` (OD-22).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use sonarithm_core::engine::{InstrumentVoices, PreparedInstrument};
use sonarithm_core::{
    Breakpoint, Cents, Db, EngineId, Frames, Glide, InstrumentRef, Mode, Note, Pan, SampleRate,
    Score, ScoreEvent, ScoreHeader, ScoreTrack, Seconds, SpecVersion, TrackId, TrackRole, math,
};
use sonarithm_render::graph::{Command, LoopRange};
use sonarithm_render::{
    Bus, EventKind, Graph, GraphConfig, Instrument, OfflineRender, PlanConfig, Planned, RenderPlan,
};

const RATE: SampleRate = SampleRate::HZ_48000;

/// A call the graph made, with the device frame it arrived at.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Call {
    On {
        frame: u64,
        slot: usize,
        hz: f64,
    },
    Off {
        frame: u64,
        slot: usize,
    },
    Move {
        frame: u64,
        slot: usize,
        hz: f64,
    },
    Level {
        frame: u64,
        slot: usize,
        gain: f32,
        pan: f32,
    },
    Reset {
        frame: u64,
    },
}

type Log = Arc<Mutex<Vec<Call>>>;

/// One slot of the fake: a sine with fixed channel gains, silent when off (no release).
#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    on: bool,
    phase: f64,
    step: f64,
    left: f32,
    right: f32,
}

struct SineVoices {
    rate: f64,
    slots: Vec<Slot>,
    frame: u64,
    log: Log,
}

impl SineVoices {
    fn record(&self, call: Call) {
        self.log.lock().unwrap().push(call);
    }
}

impl InstrumentVoices for SineVoices {
    fn note_on(&mut self, slot: usize, frequency: f64, gain: f32, pan: f32) {
        self.record(Call::On {
            frame: self.frame,
            slot,
            hz: frequency,
        });
        let step = std::f64::consts::TAU * frequency / self.rate;
        let entry = self.slots.get_mut(slot).unwrap();
        *entry = Slot {
            on: true,
            phase: 0.0,
            step,
            left: gain * (1.0 - pan) / 2.0,
            right: gain * (1.0 + pan) / 2.0,
        };
    }

    fn set_frequency(&mut self, slot: usize, frequency: f64) {
        self.record(Call::Move {
            frame: self.frame,
            slot,
            hz: frequency,
        });
        self.slots.get_mut(slot).unwrap().step = std::f64::consts::TAU * frequency / self.rate;
    }

    fn set_level(&mut self, slot: usize, gain: f32, pan: f32) {
        self.record(Call::Level {
            frame: self.frame,
            slot,
            gain,
            pan,
        });
        let entry = self.slots.get_mut(slot).unwrap();
        entry.left = gain * (1.0 - pan) / 2.0;
        entry.right = gain * (1.0 + pan) / 2.0;
    }

    fn note_off(&mut self, slot: usize) {
        self.record(Call::Off {
            frame: self.frame,
            slot,
        });
        self.slots.get_mut(slot).unwrap().on = false;
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            for slot in self.slots.iter_mut().filter(|slot| slot.on) {
                #[expect(clippy::cast_possible_truncation, reason = "samples are f32")]
                let v = sonarithm_core::math::sin(slot.phase) as f32;
                *l += v * slot.left;
                *r += v * slot.right;
                slot.phase += slot.step;
            }
        }
        self.frame += left.len() as u64;
    }

    fn reset(&mut self) {
        self.record(Call::Reset { frame: self.frame });
        self.slots.iter_mut().for_each(|slot| slot.on = false);
    }
}

#[derive(Debug)]
struct Fake {
    name: &'static str,
    polyphony: usize,
    log: Log,
}

impl PreparedInstrument for Fake {
    fn name(&self) -> &str {
        self.name
    }

    fn polyphony(&self) -> usize {
        self.polyphony
    }

    fn voices(&self, sample_rate: u32) -> Box<dyn InstrumentVoices> {
        Box::new(SineVoices {
            rate: f64::from(sample_rate),
            slots: vec![Slot::default(); self.polyphony],
            frame: 0,
            log: Arc::clone(&self.log),
        })
    }
}

/// A fake named `name` with `polyphony` slots, and its log.
fn fake(name: &'static str, polyphony: usize) -> (Arc<dyn PreparedInstrument>, Log) {
    let log = Log::default();
    let fake = Fake {
        name,
        polyphony,
        log: Arc::clone(&log),
    };
    (Arc::new(fake), log)
}

fn track(id: &str, instrument: &str, events: Vec<ScoreEvent>) -> ScoreTrack {
    let mut track = ScoreTrack::new(
        TrackId::new(id),
        TrackRole::Data,
        EngineId::from_static("axonote"),
        InstrumentRef(instrument.to_owned()),
    );
    track.events = events;
    track
}

/// A note at −12 dB, so several sum well below the limiter.
fn note(t: f64, dur: f64, cents: f64) -> ScoreEvent {
    let mut note = Note::new(Seconds(t), Seconds(dur), Cents(cents));
    note.gain = Db(-12.0);
    ScoreEvent::Note(note)
}

fn score(duration: f64, tracks: Vec<ScoreTrack>) -> Score {
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 11);
    header.duration = Seconds(duration);
    let mut score = Score::new(header);
    score.tracks = tracks;
    score
}

fn planned(score: &Score, table: &[(&str, &Arc<dyn PreparedInstrument>)]) -> Planned {
    let table: BTreeMap<String, Arc<dyn PreparedInstrument>> = table
        .iter()
        .map(|(name, instrument)| ((*name).to_owned(), Arc::clone(instrument)))
        .collect();
    let config = PlanConfig::new(RATE)
        .without_compensation()
        .with_instruments(table);
    RenderPlan::build(score, &config).unwrap()
}

/// Plays `graph` for `frames` frames in blocks of `block`.
fn run(graph: &mut Graph, frames: usize, block: usize) {
    let mut out = vec![0.0; 2 * block];
    let mut left = frames;
    while left > 0 {
        let n = left.min(block);
        graph.process(&mut out[..2 * n]);
        left -= n;
    }
}

fn calls(log: &Log) -> Vec<Call> {
    log.lock().unwrap().clone()
}

fn hz(cents: f64) -> f64 {
    Cents(cents).to_hz().0
}

/// RFC-0004, C04-T04: a defined instrument hides a preset of the same name, a preset name
/// not in the table plays the preset, and an unknown name still plays the mallet with
/// `SNR-RENDER-001`. A note's own preset plays that preset; the track's glides play the
/// instrument (C04-T11).
#[test]
fn c04_t04_the_table_resolves_first_then_presets_then_the_mallet() {
    let (sine, _) = fake("sine", 4);
    let mut preset_note = note(0.5, 0.2, 0.0);
    if let ScoreEvent::Note(note) = &mut preset_note {
        note.timbre.preset = Some(InstrumentRef("square".to_owned()));
    }
    let glide = ScoreEvent::Glide(Glide::new(
        Seconds(0.8),
        Seconds(1.0),
        vec![
            Breakpoint::new(Seconds(0.8), Cents(0.0)),
            Breakpoint::new(Seconds(1.0), Cents(100.0)),
        ],
    ));
    let score = score(
        1.0,
        vec![
            track(
                "hidden",
                "sine",
                vec![note(0.0, 0.2, 0.0), preset_note, glide],
            ),
            track("preset", "square", vec![note(0.0, 0.2, 0.0)]),
            track("unknown", "piano", vec![note(0.0, 0.2, 0.0)]),
        ],
    );
    let planned = planned(&score, &[("sine", &sine)]);
    let [hidden, preset, unknown] = planned.plan.tracks.as_slice() else {
        panic!("three tracks");
    };

    let external = hidden.external.as_ref().unwrap();
    assert_eq!(external.name, "sine");
    assert!(Arc::ptr_eq(&external.instrument, &sine));
    assert_eq!(
        hidden.instrument,
        Instrument::Mallet,
        "the fallback, which plays nothing"
    );
    let kinds: Vec<(bool, Instrument)> = hidden
        .events
        .iter()
        .filter_map(|event| match event.kind {
            EventKind::Tone(tone) => Some((tone.external, tone.instrument)),
            EventKind::Glide(glide) => Some((glide.external, glide.instrument)),
            _ => None,
        })
        .collect();
    assert_eq!(
        kinds,
        [
            (true, Instrument::Mallet),
            (false, Instrument::Square),
            (true, Instrument::Mallet)
        ]
    );

    assert_eq!(preset.external, None);
    assert_eq!(preset.instrument, Instrument::Square);
    assert_eq!(unknown.external, None);
    assert_eq!(unknown.instrument, Instrument::Mallet);
    let codes: Vec<&str> = planned
        .diagnostics
        .iter()
        .map(|d| d.code.as_str())
        .collect();
    assert_eq!(codes, ["SNR-RENDER-001"], "only `piano` is unknown");

    // Without the table, `sine` is the preset again: the table changes only the plan.
    let plain = RenderPlan::build(&score, &PlanConfig::new(RATE).without_compensation())
        .unwrap()
        .plan;
    assert_eq!(plain.tracks[0].external, None);
    assert_eq!(plain.tracks[0].instrument, Instrument::Sine);
    assert_ne!(plain, planned.plan);
}

/// C04-T04: a note starts at its exact onset frame in the lowest free slot and is released
/// at its exact end frame; a note starting where another ends reuses its slot.
#[test]
fn c04_t04_notes_start_and_end_at_their_exact_frames() {
    let (instrument, log) = fake("lead", 1);
    let score = score(
        1.0,
        vec![track(
            "lead",
            "lead",
            vec![note(0.5, 0.25, 0.0), note(0.75, 0.125, 1200.0)],
        )],
    );
    let plan = planned(&score, &[("lead", &instrument)]).plan;
    let mut graph = Graph::new(plan, GraphConfig::offline(100));
    graph.apply(Command::Play);
    run(&mut graph, 48_000, 100);
    assert_eq!(
        calls(&log),
        [
            Call::On {
                frame: 24_000,
                slot: 0,
                hz: hz(0.0)
            },
            Call::Off {
                frame: 36_000,
                slot: 0
            },
            Call::On {
                frame: 36_000,
                slot: 0,
                hz: hz(1200.0)
            },
            Call::Off {
                frame: 42_000,
                slot: 0
            },
        ]
    );
    assert_eq!(graph.stats().skipped, 0);
}

/// F-287: a held external note is released at its score frame also after the speed changed, and
/// keeps its pitch. Nothing was needed for it: the release was always on the transport's
/// score position.
#[test]
fn f_287_external_notes_end_at_their_score_frame_after_a_change_of_speed() {
    for (speed, ends) in [(0.5, 42_000), (1.5, 34_000), (2.0, 33_000)] {
        let (instrument, log) = fake("lead", 1);
        let score = score(1.0, vec![track("lead", "lead", vec![note(0.5, 0.25, 0.0)])]);
        let plan = planned(&score, &[("lead", &instrument)]).plan;
        let mut graph = Graph::new(plan, GraphConfig::offline(100));
        graph.apply(Command::Play);
        // The note sounds from frame 24 000 to 36 000 of the score.
        run(&mut graph, 30_000, 100);
        graph.apply(Command::SetSpeed(speed));
        run(&mut graph, 30_000, 100);
        assert_eq!(
            calls(&log),
            [
                Call::On {
                    frame: 24_000,
                    slot: 0,
                    hz: hz(0.0)
                },
                Call::Off {
                    frame: ends,
                    slot: 0
                },
            ],
            "speed {speed}"
        );
    }
}

/// C04-T04: the output does not depend on the render block size, with an external track
/// beside a built-in one and onsets that fall inside blocks.
#[test]
fn c04_t04_external_output_is_the_same_for_any_block_size() {
    let (instrument, _) = fake("lead", 4);
    let score = score(
        0.6,
        vec![
            track(
                "lead",
                "lead",
                vec![
                    note(0.0, 0.2, 0.0),
                    note(0.0123, 0.3, 700.0),
                    note(0.1001, 0.05, -500.0),
                    note(0.2347, 0.3, 300.0),
                ],
            ),
            track(
                "context",
                "mallet",
                vec![note(0.05, 0.1, 1200.0), note(0.3331, 0.2, -1200.0)],
            ),
        ],
    );
    let plan = planned(&score, &[("lead", &instrument)]).plan;
    let reference = OfflineRender::new(plan.clone(), 256).render_all();
    assert!(reference.iter().any(|s| s.abs() > 0.01), "it sounds");
    for block in [1, 64, 1024, 30_000] {
        let other = OfflineRender::new(plan.clone(), block).render_all();
        assert!(
            reference
                .iter()
                .zip(&other)
                .all(|(a, b)| a.to_bits() == b.to_bits())
                && reference.len() == other.len(),
            "block {block} differs from block 256"
        );
    }
}

/// C04-T04: with every slot busy a note is skipped, deterministically, and counted; the
/// next note after a release takes the lowest free slot.
#[test]
fn c04_t04_notes_beyond_the_slots_are_skipped_deterministically() {
    let run_once = || {
        let (instrument, log) = fake("lead", 2);
        let score = score(
            1.0,
            vec![track(
                "lead",
                "lead",
                vec![
                    note(0.0, 0.5, 0.0),
                    note(0.1, 0.5, 100.0),
                    note(0.2, 0.2, 200.0),
                    note(0.6, 0.1, 300.0),
                ],
            )],
        );
        let plan = planned(&score, &[("lead", &instrument)]).plan;
        let mut graph = Graph::new(plan, GraphConfig::offline(256));
        graph.apply(Command::Play);
        run(&mut graph, 48_000, 256);
        (calls(&log), graph.stats().skipped)
    };
    let (log, skipped) = run_once();
    assert_eq!(skipped, 1);
    assert_eq!(
        log,
        [
            Call::On {
                frame: 0,
                slot: 0,
                hz: hz(0.0)
            },
            Call::On {
                frame: 4_800,
                slot: 1,
                hz: hz(100.0)
            },
            Call::Off {
                frame: 24_000,
                slot: 0
            },
            Call::Off {
                frame: 28_800,
                slot: 1
            },
            Call::On {
                frame: 28_800,
                slot: 0,
                hz: hz(300.0)
            },
            Call::Off {
                frame: 33_600,
                slot: 0
            },
        ]
    );
    assert_eq!(run_once(), (log, skipped), "the same every time");
}

/// C04-T04: a seek releases the external notes (their tails ring out, SDR-22) and does not
/// resume a note that began before the target; the next note plays at its frame. Stop
/// releases too; nothing is reset, so nothing clicks.
#[test]
fn c04_t04_a_seek_and_stop_release_the_voices() {
    let (instrument, log) = fake("lead", 2);
    let score = score(
        1.0,
        vec![track(
            "lead",
            "lead",
            vec![note(0.0, 0.5, 0.0), note(0.6, 0.2, 100.0)],
        )],
    );
    let plan = planned(&score, &[("lead", &instrument)]).plan;
    let mut graph = Graph::new(plan, GraphConfig::offline(256));
    graph.apply(Command::Play);
    run(&mut graph, 12_000, 256);
    graph.apply(Command::Seek(Frames(14_400)));
    // From score frame 14 400, the second note at 28 800 is 14 400 device frames away.
    run(&mut graph, 20_000, 256);
    graph.apply(Command::Stop);
    run(&mut graph, 256, 256);
    assert_eq!(
        calls(&log),
        [
            Call::On {
                frame: 0,
                slot: 0,
                hz: hz(0.0)
            },
            Call::Off {
                frame: 12_000,
                slot: 0
            },
            Call::On {
                frame: 26_400,
                slot: 0,
                hz: hz(100.0)
            },
            Call::Off {
                frame: 32_000,
                slot: 0
            },
        ]
    );
    assert_eq!(graph.stats().active_voices, 0);
}

/// C04-T04, C04-T07: external voices play into their track's bus before the bus gain, so
/// the data stem carries them, equal to the master when only the data bus sounds.
#[test]
fn c04_t04_the_data_stem_carries_external_voices() {
    let (instrument, _) = fake("lead", 2);
    let score = score(
        0.5,
        vec![track(
            "lead",
            "lead",
            vec![note(0.0, 0.2, 0.0), note(0.1, 0.3, 700.0)],
        )],
    );
    let plan = planned(&score, &[("lead", &instrument)]).plan;
    let master = OfflineRender::new(plan.clone(), 256).render_all();
    let stem = OfflineRender::stem(plan.clone(), 256, Bus::Data).render_all();
    let context = OfflineRender::stem(plan, 256, Bus::Context).render_all();
    assert!(stem.iter().any(|s| s.abs() > 0.01), "the stem sounds");
    assert!(
        master.iter().zip(&stem).all(|(m, s)| (m - s).abs() <= 1e-6),
        "the data stem is the master"
    );
    assert!(
        context.iter().all(|s| s.abs() < f32::MIN_POSITIVE),
        "no other bus has it"
    );
}

/// A glide through `points` (seconds, cents, gain in dB, pan).
fn glide(points: &[(f64, f64, f64, f64)]) -> ScoreEvent {
    let curve: Vec<Breakpoint> = points
        .iter()
        .map(|&(t, cents, gain, pan)| {
            let mut point = Breakpoint::new(Seconds(t), Cents(cents));
            point.gain = Db(gain);
            point.pan = Pan(pan);
            point
        })
        .collect();
    let (first, last) = (curve[0].t, curve[curve.len() - 1].t);
    ScoreEvent::Glide(Glide::new(first, last, curve))
}

/// A graph that plays `events` on a fake with `polyphony` slots, and its log.
fn playing(duration: f64, polyphony: usize, events: Vec<ScoreEvent>) -> (Graph, Log) {
    let (instrument, log) = fake("lead", polyphony);
    let score = score(duration, vec![track("lead", "lead", events)]);
    let plan = planned(&score, &[("lead", &instrument)]).plan;
    let mut graph = Graph::new(plan, GraphConfig::offline(256));
    graph.apply(Command::Play);
    (graph, log)
}

/// The cents of `hz` relative to A4.
fn cents(hz: f64) -> f64 {
    1200.0 * math::log2(hz / 440.0)
}

/// The moves of the log as (frame, cents relative to A4).
fn moves(log: &Log) -> Vec<(u64, f64)> {
    calls(log)
        .into_iter()
        .filter_map(|call| match call {
            Call::Move { frame, hz, .. } => Some((frame, cents(hz))),
            _ => None,
        })
        .collect()
}

/// C04-T11: a glide is one note from its exact onset to its exact end, moved every 32 frames
/// to where the curve is 32 frames later, with its gain and pan.
#[test]
fn c04_t11_a_glide_is_one_note_that_moves_along_its_curve() {
    let (mut graph, log) = playing(
        1.0,
        1,
        vec![glide(&[
            (0.25, -1200.0, -12.0, -1.0),
            (0.75, 1200.0, 0.0, 1.0),
        ])],
    );
    run(&mut graph, 48_000, 256);
    let calls = calls(&log);
    assert_eq!(
        calls.first(),
        Some(&Call::On {
            frame: 12_000,
            slot: 0,
            hz: hz(-1200.0)
        })
    );
    assert_eq!(
        calls.last(),
        Some(&Call::Off {
            frame: 36_000,
            slot: 0
        })
    );
    // One move and one level for each 32 of the 24 000 frames, and nothing else.
    assert_eq!(calls.len(), 2 + 2 * 750);
    for (step, pair) in (0_u32..).zip(calls[1..calls.len() - 1].as_chunks::<2>().0) {
        let (
            Call::Move { frame, hz, .. },
            Call::Level {
                frame: at,
                gain,
                pan,
                ..
            },
        ) = (pair[0], pair[1])
        else {
            panic!("a move and a level: {pair:?}");
        };
        let start = 12_000 + 32 * u64::from(step);
        assert_eq!((frame, at), (start, start));
        let x = f64::from(step + 1) * 32.0 / 24_000.0;
        let cents = cents(hz);
        assert!(
            (cents - (-1200.0 + 2400.0 * x)).abs() < 1e-6,
            "{step}: {cents}"
        );
        let wanted = Db(-12.0 + 12.0 * x).to_gain();
        assert!((f64::from(gain) - wanted).abs() < 1e-6, "{step}: {gain}");
        assert!(
            (f64::from(pan) - (2.0 * x - 1.0)).abs() < 1e-6,
            "{step}: {pan}"
        );
    }
    assert_eq!(graph.stats().skipped, 0);
}

/// C04-T11: the output with glides does not depend on the render block size, at any speed.
#[test]
fn c04_t11_glides_sound_the_same_for_any_block_size() {
    let render = |block: usize, speed: f64| {
        let (mut graph, _) = playing(
            0.6,
            3,
            vec![
                glide(&[
                    (0.0123, 0.0, -12.0, 0.0),
                    (0.2001, 900.0, -9.0, -0.5),
                    (0.41, -300.0, -15.0, 0.5),
                ]),
                note(0.1001, 0.2, -500.0),
                glide(&[(0.25, 200.0, -12.0, 0.0), (0.5557, 1400.0, -12.0, 0.0)]),
            ],
        );
        graph.apply(Command::SetSpeed(speed));
        let mut out = vec![0.0; 2 * 60_000];
        for piece in out.chunks_mut(2 * block) {
            graph.process(piece);
        }
        out
    };
    for speed in [1.0, 0.7, 3.0] {
        let reference = render(256, speed);
        assert!(reference.iter().any(|s| s.abs() > 0.01), "it sounds");
        for block in [1, 64, 1_024] {
            assert!(
                render(block, speed) == reference,
                "block {block}, speed {speed}"
            );
        }
    }
}

/// C04-T11: a glide that began before the target of a seek goes on from there, unlike a
/// note, and so does one after Pause and Play. A line chart is often one glide.
#[test]
fn c04_t11_a_glide_goes_on_after_a_seek_a_pause_and_a_loop() {
    let line = || {
        vec![
            glide(&[(0.0, 0.0, -12.0, 0.0), (1.0, 1200.0, -12.0, 0.0)]),
            note(0.0, 1.0, -700.0),
        ]
    };
    let on = |log: &Log| -> Vec<(u64, f64)> {
        calls(log)
            .into_iter()
            .filter_map(|call| match call {
                Call::On { frame, hz, .. } => Some((frame, cents(hz))),
                _ => None,
            })
            .collect()
    };
    let near = |got: (u64, f64), want: (u64, f64)| {
        assert_eq!(got.0, want.0);
        assert!((got.1 - want.1).abs() < 1e-6, "{got:?}, wanted {want:?}");
    };

    let (mut graph, log) = playing(1.0, 4, line());
    run(&mut graph, 4_800, 256);
    graph.apply(Command::Seek(Frames(24_000)));
    run(&mut graph, 4_800, 256);
    let started = on(&log);
    assert_eq!(started.len(), 3, "the note is not resumed: {started:?}");
    near(started[2], (4_800, 600.0));
    near(*moves(&log).last().unwrap(), (9_600 - 32, 720.0));

    graph.apply(Command::Pause);
    run(&mut graph, 4_800, 256);
    let paused = calls(&log).len();
    run(&mut graph, 4_800, 256);
    assert_eq!(calls(&log).len(), paused, "nothing moves while paused");
    graph.apply(Command::Play);
    run(&mut graph, 256, 256);
    near(*on(&log).last().unwrap(), (4_800 * 4, 720.0));

    // A loop inside the glide: at each wrap it starts at the loop's start.
    let (mut graph, log) = playing(1.0, 4, line());
    graph.apply(Command::SetLoop(Some(LoopRange {
        start: Frames(12_000),
        end: Frames(16_800),
    })));
    run(&mut graph, 16_800 + 2 * 4_800, 256);
    let started = on(&log);
    near(started[2], (16_800, 300.0));
    near(started[3], (21_600, 300.0));
}

/// F-287, C04-T11: a glide follows a change of speed from the next block on, up and down,
/// and is released at its score frame.
#[test]
fn f_287_an_external_glide_follows_a_change_of_speed() {
    // (speed before, score frame of the change, speed after)
    for (before, at, speed) in [
        (4.0, 24_004.0, 0.25),
        (4.0, 24_004.0, 0.5),
        (4.0, 24_004.0, 1.0),
        (1.0, 6_001.0, 2.0),
        (1.0, 6_001.0, 4.0),
        (2.0, 12_002.0, 4.0),
    ] {
        let curve = [
            (0.0, 0.0, -12.0, 0.0),
            (0.501, 600.0, -12.0, 0.0),
            (1.0, -600.0, -12.0, 0.0),
        ];
        let (mut graph, log) = playing(1.0, 1, vec![glide(&curve)]);
        // Slowed down from 4, a control point ahead was on the next segment already.
        graph.apply(Command::SetSpeed(before));
        run(&mut graph, 6_001, 256);
        graph.apply(Command::SetSpeed(speed));
        run(&mut graph, 256, 1);
        let changed = moves(&log);
        let first = changed
            .iter()
            .position(|(frame, _)| *frame >= 6_001)
            .unwrap();
        for &(frame, cents) in &changed[first..] {
            #[expect(clippy::cast_precision_loss, reason = "small frame counts")]
            let position = at + (frame - 6_001 + 32) as f64 * speed;
            let t = position.floor() / 48_000.0;
            let wanted = if t < 0.501 {
                600.0 * t / 0.501
            } else {
                600.0 - 1200.0 * (t - 0.501) / 0.499
            };
            assert!(
                (cents - wanted).abs() < 0.03,
                "{before} to {speed}, {frame}: {cents}, {wanted}"
            );
        }
        assert_eq!(
            changed[first].0, 6_001,
            "{before} to {speed}: at once, not at the next control point"
        );
        run(&mut graph, 200_000, 256);
        let Some(&Call::Off { frame, .. }) = calls(&log).last() else {
            panic!("the glide ends");
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a small positive frame count"
        )]
        let end = 6_001 + ((48_000.0 - at) / speed).ceil() as u64;
        assert_eq!(frame, end, "{before} to {speed}");
    }
}

/// C04-T11: with every slot busy a glide is skipped and counted, as a note is; and a very
/// short one keeps its length, so it takes no slot longer than the compiler counted.
#[test]
fn c04_t11_a_glide_takes_a_slot_for_as_long_as_it_lasts() {
    let (mut graph, log) = playing(
        1.0,
        1,
        vec![
            glide(&[(0.0, 0.0, -12.0, 0.0), (0.001, 100.0, -12.0, 0.0)]),
            glide(&[(0.001, 0.0, -12.0, 0.0), (0.5, 100.0, -12.0, 0.0)]),
            glide(&[(0.25, 0.0, -12.0, 0.0), (0.5, 100.0, -12.0, 0.0)]),
        ],
    );
    run(&mut graph, 48_000, 256);
    let ends: Vec<Call> = calls(&log)
        .into_iter()
        .filter(|call| matches!(call, Call::On { .. } | Call::Off { .. }))
        .collect();
    assert_eq!(
        ends,
        [
            Call::On {
                frame: 0,
                slot: 0,
                hz: hz(0.0)
            },
            Call::Off { frame: 48, slot: 0 },
            Call::On {
                frame: 48,
                slot: 0,
                hz: hz(0.0)
            },
            Call::Off {
                frame: 24_000,
                slot: 0
            },
        ]
    );
    assert_eq!(graph.stats().skipped, 1);
}
