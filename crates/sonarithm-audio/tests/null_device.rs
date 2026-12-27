// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The backend contract on the null device: playback, latency reporting, and recovery from
//! device loss with the transport position kept (A05-T06; the real-device check is the
//! manual hot-plug script in docs/engineering/manual-tests/).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::time::{Duration, Instant};

use sonarithm_audio::{AudioBackend, NullBackend, NullConfig, Player, PlayerEvent, StreamConfig};
use sonarithm_core::{
    Cents, Db, EngineId, InstrumentRef, Mode, Note, Score, ScoreEvent, ScoreHeader, ScoreTrack,
    Seconds, SpecVersion, TrackId, TrackRole,
};
use sonarithm_render::graph::{Command, GainTarget};
use sonarithm_render::{PlanConfig, realtime};

fn drone(seconds: f64) -> Score {
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 1);
    header.duration = Seconds(seconds);
    let mut score = Score::new(header);
    let mut track = ScoreTrack::new(
        TrackId::new("drone"),
        TrackRole::Data,
        EngineId::from_static("numisona"),
        InstrumentRef("sine".to_owned()),
    );
    track.gain = Db(-30.0);
    track.events = vec![ScoreEvent::Note(Note::new(
        Seconds(0.0),
        Seconds(seconds),
        Cents(0.0),
    ))];
    score.tracks = vec![track];
    score
}

fn null(paced: bool) -> NullBackend {
    let mut config = NullConfig::new(48_000, 256);
    config.paced = paced;
    config.capture = 2 * 48_000;
    NullBackend::new(config)
}

/// Ticks until `done` holds or two seconds pass.
fn tick_until<B: AudioBackend>(
    player: &mut Player<B>,
    done: impl Fn(&sonarithm_render::EngineState) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        player.tick().unwrap();
        if done(&player.state()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("timed out; state {:?}", player.state());
}

#[test]
fn the_null_device_plays_the_graph() {
    let mut player = Player::open(
        null(false),
        drone(4.0),
        PlanConfig::new(sonarithm_core::SampleRate::HZ_48000),
        StreamConfig::default(),
        256,
    )
    .unwrap();
    player.send(Command::Play);
    tick_until(&mut player, |state| state.graph.position.0 >= 24_000);
    let stream = player.stream().unwrap();
    assert_eq!(stream.device(), "null");
    assert_eq!(stream.latency().buffer_frames, Some(256));
    assert!(stream.latency().reported.is_some());
    assert_eq!(
        stream.status().late_callbacks(),
        0,
        "the null clock is never late"
    );
    let captured = player.backend_mut().take_captured();
    assert!(
        captured.iter().any(|s| s.abs() > 1e-3),
        "the drone is audible"
    );
    // −30 dB track, −20 dB start-up ramp at first: nowhere near full scale.
    assert!(captured.iter().all(|s| s.abs() < 0.05));
}

/// B06-T07: a Score swapped in while playing (live monitoring) keeps playing from the
/// same position; the transport never restarts.
#[test]
fn a_swapped_score_keeps_playing_from_the_same_position() {
    let mut player = Player::open(
        null(false),
        drone(4.0),
        PlanConfig::new(sonarithm_core::SampleRate::HZ_48000),
        StreamConfig::default(),
        256,
    )
    .unwrap();
    player.send(Command::Play);
    tick_until(&mut player, |state| state.graph.position.0 >= 24_000);
    let before = player.state().graph.position.0;
    player.swap(drone(8.0)).unwrap();
    tick_until(&mut player, |state| state.swaps >= 1);
    let after = player.state();
    assert!(after.graph.playing, "still playing");
    assert!(
        after.graph.position.0 >= before,
        "kept the position: {} then {}",
        before,
        after.graph.position.0
    );
    tick_until(&mut player, |state| state.graph.position.0 >= 48_000 * 5);
    assert!(
        player.state().graph.playing,
        "plays on into the longer Score"
    );
}

/// 06 §11 and HS-05: after the device is unplugged, the player rebuilds on the default
/// device, keeps the position and the levels, and stays paused.
#[test]
fn unplugging_keeps_the_position_and_pauses() {
    let mut player = Player::open(
        null(true),
        drone(30.0),
        PlanConfig::new(sonarithm_core::SampleRate::HZ_48000),
        StreamConfig::default(),
        256,
    )
    .unwrap();
    player.send(Command::SetGain(GainTarget::Master, Db(-6.0)));
    player.send(Command::Play);
    tick_until(&mut player, |state| state.graph.position.0 >= 9_600);
    let control = player.backend_mut().control().unwrap();
    control.unplug();
    let before = player.state().graph.position;
    let mut event = None;
    let deadline = Instant::now() + Duration::from_secs(10);
    while event.is_none() && Instant::now() < deadline {
        event = player.tick().unwrap();
    }
    assert_eq!(
        event,
        Some(PlayerEvent::DeviceChanged {
            device: "null".to_owned()
        })
    );
    tick_until(&mut player, |state| state.blocks > 2);
    let after = player.state().graph;
    assert!(!after.playing, "paused after a device change (HS-05)");
    // The position is the last one published before the loss, within one block.
    assert!(
        after.position.0.abs_diff(before.0) <= 256,
        "{before:?} → {:?}",
        after.position
    );
    player.send(Command::Play);
    tick_until(&mut player, |state| {
        state.graph.position.0 > before.0 + 4_800
    });
}

#[test]
fn a_plan_at_the_wrong_rate_is_refused() {
    let plan = sonarithm_render::RenderPlan::build(
        &drone(1.0),
        &PlanConfig::new(sonarithm_core::SampleRate::new(44_100).unwrap()),
    )
    .unwrap()
    .plan;
    let (_control, processor) = realtime(sonarithm_render::Graph::new(
        plan,
        sonarithm_render::GraphConfig::new(256),
    ));
    let error = null(false)
        .open(&StreamConfig::default(), processor)
        .err()
        .unwrap();
    assert!(error.to_string().contains("48000"), "{error}");
}

/// A smoke test of the real default device, silent: an empty Score through cpal for half a
/// second. Run it by hand with `cargo test -p sonarithm-audio -- --ignored`; CI machines
/// have no sound card.
#[test]
#[ignore = "needs an audio output device"]
fn cpal_opens_the_default_device_silently() {
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 0);
    header.duration = Seconds(1.0);
    let backend = sonarithm_audio::CpalBackend::new();
    let rate = backend.sample_rate(None).unwrap();
    let mut player = Player::open(
        backend,
        Score::new(header),
        PlanConfig::new(sonarithm_core::SampleRate::new(rate).unwrap()),
        StreamConfig::default(),
        256,
    )
    .unwrap();
    player.send(Command::Play);
    std::thread::sleep(Duration::from_millis(500));
    player.tick().unwrap();
    let state = player.state();
    let stream = player.stream().unwrap();
    println!(
        "device {}, {} Hz, {} channels, buffer {:?}, reported latency {:?}, callbacks {}, late {}, xruns {}",
        stream.device(),
        stream.sample_rate(),
        stream.channels(),
        stream.latency().buffer_frames,
        stream.latency().reported,
        stream.status().callbacks(),
        stream.status().late_callbacks(),
        stream.status().xruns()
    );
    assert!(state.blocks > 0, "the callback ran");
    assert!(state.graph.peak.iter().all(|p| *p == 0.0), "silence");
}

/// ADR-0016: the WASAPI backend opens the default device in RAW shared mode, silently.
/// Run by hand: `cargo test -p sonarithm-audio -- --ignored`.
#[cfg(windows)]
#[test]
#[ignore = "needs an audio output device"]
fn wasapi_opens_the_default_device_raw_and_silently() {
    wasapi_silent(sonarithm_audio::WasapiMode::SharedRaw);
}

/// ADR-0016: the same with the device's own processing, for devices without RAW.
#[cfg(windows)]
#[test]
#[ignore = "needs an audio output device"]
fn wasapi_opens_the_default_device_in_normal_mode_and_silently() {
    wasapi_silent(sonarithm_audio::WasapiMode::Shared);
}

/// ADR-0016: the output that applications open works on this computer, and says which one it
/// is. Silent.
#[test]
#[ignore = "needs an audio output device"]
fn the_system_output_opens_the_default_device_silently() {
    let backend = sonarithm_audio::SystemBackend::new(sonarithm_audio::SystemMemory::default());
    let default = backend
        .devices()
        .unwrap()
        .into_iter()
        .find(|d| d.is_default);
    let mut player = Player::open(
        backend,
        Score::new(ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 0)),
        PlanConfig::new(sonarithm_core::SampleRate::HZ_48000),
        StreamConfig::default(),
        256,
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(3_000));
    assert_eq!(player.tick().unwrap(), None, "nothing was lost");
    let state = player.state();
    assert_eq!(player.device_id(), default.as_ref().map(|d| d.id.as_str()));
    let stream = player.stream().unwrap();
    println!(
        "output {:?}, {} Hz, {} channels, buffer {:?}, reported latency {:?}, callbacks {}, late {}, xruns {}",
        stream.output(),
        stream.sample_rate(),
        stream.channels(),
        stream.latency().buffer_frames,
        stream.latency().reported,
        stream.status().callbacks(),
        stream.status().late_callbacks(),
        stream.status().xruns()
    );
    assert!(state.blocks > 0, "the callback ran");
    assert!(state.graph.peak.iter().all(|p| *p == 0.0), "silence");
}

/// Set to `yes` to let a test take the audio device exclusively. Only the owner of the
/// computer sets it, and only while nobody there depends on a screen reader.
#[cfg(windows)]
const ALLOW_EXCLUSIVE: &str = "SONARITHM_ALLOW_EXCLUSIVE_AUDIO";

/// ADR-0016: exclusive mode opens too (silently). It takes the device from every other
/// application for a second, a screen reader's speech included, so `--ignored` alone does not
/// run it.
#[cfg(windows)]
#[test]
#[ignore = "takes the audio device exclusively: it can silence a screen reader"]
fn wasapi_opens_the_default_device_exclusively_and_silently() {
    if std::env::var(ALLOW_EXCLUSIVE).as_deref() != Ok("yes") {
        println!(
            "skipped: this test takes the audio device from every other application, so it can \
             silence a screen reader. The owner of the computer can set {ALLOW_EXCLUSIVE}=yes."
        );
        return;
    }
    wasapi_silent(sonarithm_audio::WasapiMode::Exclusive);
}

#[cfg(windows)]
fn wasapi_silent(mode: sonarithm_audio::WasapiMode) {
    use sonarithm_audio::{OutputPath, WasapiBackend, WasapiMode};
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 0);
    header.duration = Seconds(1.0);
    let backend = WasapiBackend::new(mode);
    let rate = backend.sample_rate(None).unwrap();
    let mut player = Player::open(
        backend,
        Score::new(header),
        PlanConfig::new(sonarithm_core::SampleRate::new(rate).unwrap()),
        StreamConfig::default(),
        256,
    )
    .unwrap();
    player.send(Command::Play);
    std::thread::sleep(Duration::from_millis(1_000));
    player.tick().unwrap();
    let state = player.state();
    let info = player.backend_mut().last_stream().unwrap();
    let stream = player.stream().unwrap();
    println!(
        "device {}, {} Hz, {} channels, {info:?}, reported latency {:?}, callbacks {}, late {}, xruns {}",
        stream.device(),
        stream.sample_rate(),
        stream.channels(),
        stream.latency().reported,
        stream.status().callbacks(),
        stream.status().late_callbacks(),
        stream.status().xruns()
    );
    let expected = match mode {
        WasapiMode::SharedRaw => OutputPath::Raw,
        WasapiMode::Shared => OutputPath::Normal,
        _ => OutputPath::Exclusive,
    };
    assert_eq!(stream.output(), expected, "a device without RAW falls back");
    assert!(state.blocks > 0, "the callback ran");
    assert!(state.graph.peak.iter().all(|p| *p == 0.0), "silence");
}

/// testing-strategy §5.2, real-time path equivalence: the graph driven by a device thread
/// (the null device, through the command ring and the callback adapter) produces exactly
/// the samples of the offline driver, after the limiter's look-ahead delay.
#[test]
fn the_real_time_path_matches_the_offline_render() {
    use sonarithm_render::fixtures::{BENCHMARK_SEED, benchmark_score};
    use sonarithm_render::{Graph, GraphConfig, OfflineRender, RenderPlan};

    let score = benchmark_score(2.0, BENCHMARK_SEED);
    let plan = RenderPlan::build(
        &score,
        &PlanConfig::new(sonarithm_core::SampleRate::HZ_48000),
    )
    .unwrap()
    .plan;
    let offline = OfflineRender::new(plan.clone(), 256).render_all();
    // An offline-style graph (no start-up ramp) on the device path.
    let graph = Graph::new(plan, GraphConfig::offline(256));
    let latency = graph.latency();
    let (mut control, processor) = realtime(graph);
    control.send(Command::Play);
    let mut config = NullConfig::new(48_000, 480);
    config.paced = false;
    config.capture = 2 * (96_000 + latency + 480);
    let mut backend = NullBackend::new(config);
    let stream = backend.open(&StreamConfig::default(), processor).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while stream.status().callbacks() * 480 < (96_000 + latency) as u64 + 480
        && Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(stream);
    let captured = backend.take_captured();
    let device = &captured[2 * latency..2 * (latency + 96_000)];
    let first = device
        .iter()
        .zip(&offline)
        .position(|(a, b)| a.to_bits() != b.to_bits());
    assert_eq!(
        first, None,
        "the device path diverges from the offline render"
    );
}
