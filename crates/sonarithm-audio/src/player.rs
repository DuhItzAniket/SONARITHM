// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Playback on a device, with recovery from device loss (06 §11).
//!
//! A [`Player`] owns a backend, the Score, the control half of the render graph and the open
//! stream. Call [`Player::tick`] on the control thread every few milliseconds: it flushes
//! queued commands, frees retired graphs, and when the device is lost or the callback has
//! faulted, it rebuilds the stream on the default device. The rebuilt stream keeps the
//! transport position (converted if the new device runs at another sample rate), the speed,
//! the loop and the levels, and it stays **paused** until the user resumes (sound-design §12
//! HS-05), so a changed device never starts sounding unexpectedly. The levels are in the graph
//! before a stream opens, so its first frame is never louder than the volume (A11Y-15, F-310).

use std::collections::BTreeMap;

use sonarithm_core::{Db, SampleRate, Score};
use sonarithm_render::graph::{Command, GainTarget, LoopRange};
use sonarithm_render::{
    Controller, EngineState, Graph, GraphConfig, PlanConfig, PlanError, RenderPlan, realtime,
};

use crate::backend::{AudioBackend, AudioError, Stream, StreamConfig};

/// Why playback could not start or recover.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PlayerError {
    /// The device failed.
    #[error(transparent)]
    Audio(#[from] AudioError),
    /// The Score could not be planned.
    #[error(transparent)]
    Plan(#[from] PlanError),
    /// The device reports a sample rate of zero.
    #[error("the audio device reports no sample rate")]
    NoSampleRate,
    /// Two Score swaps are already waiting for the audio thread.
    #[error("two Score swaps are already waiting; try again after the next block")]
    SwapBusy,
}

/// Something the user should hear about (the UI announces it, 06 §11).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlayerEvent {
    /// Playback moved to another device and is paused: "Audio device changed to …".
    DeviceChanged {
        /// The new device's name.
        device: String,
    },
}

/// Transport settings replayed onto a rebuilt graph.
#[derive(Clone, Debug, Default)]
struct Replay {
    speed: Option<f64>,
    /// The last loop command, if any was sent (its range may be `None`: looping off).
    looping: Option<LoopCommand>,
    gains: BTreeMap<GainKey, Db>,
}

/// The range of the last [`Command::SetLoop`].
#[derive(Clone, Copy, Debug)]
struct LoopCommand(Option<LoopRange>);

/// An ordered key for gain targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum GainKey {
    Bus(usize),
    Master,
    Duck,
}

impl From<GainTarget> for GainKey {
    fn from(target: GainTarget) -> Self {
        match target {
            GainTarget::Bus(bus) => Self::Bus(bus.index()),
            GainTarget::Master => Self::Master,
            GainTarget::Duck => Self::Duck,
        }
    }
}

impl GainKey {
    fn target(self) -> Option<GainTarget> {
        match self {
            Self::Bus(index) => sonarithm_render::Bus::ALL
                .get(index)
                .copied()
                .map(GainTarget::Bus),
            Self::Master => Some(GainTarget::Master),
            Self::Duck => Some(GainTarget::Duck),
        }
    }
}

/// Plays a Score on a device and recovers from device loss.
pub struct Player<B: AudioBackend> {
    backend: B,
    score: Score,
    plan_config: PlanConfig,
    stream_config: StreamConfig,
    block: usize,
    controller: Controller,
    stream: Option<Stream>,
    replay: Replay,
    last: EngineState,
}

impl<B: AudioBackend> Player<B> {
    /// Plans `score` at the device's rate and opens a stream. The transport starts stopped,
    /// with the master at 0 dB: use [`Player::open_with_levels`] when a volume is set.
    ///
    /// # Errors
    ///
    /// [`PlayerError`] if the Score cannot be planned or the device cannot be opened.
    pub fn open(
        backend: B,
        score: Score,
        plan_config: PlanConfig,
        stream_config: StreamConfig,
        block: usize,
    ) -> Result<Self, PlayerError> {
        Self::open_with_levels(backend, score, plan_config, stream_config, block, &[])
    }

    /// As [`Player::open`], with the levels the stream starts at. The first frame already has
    /// them. A [`Command::SetGain`] sent after opening glides there from the default level
    /// instead, so the start would be too loud (A11Y-15, F-310). A stream rebuilt after a
    /// device loss starts at the latest levels in the same way.
    ///
    /// # Errors
    ///
    /// As [`Player::open`].
    pub fn open_with_levels(
        mut backend: B,
        score: Score,
        plan_config: PlanConfig,
        stream_config: StreamConfig,
        block: usize,
        levels: &[(GainTarget, Db)],
    ) -> Result<Self, PlayerError> {
        let replay = Replay {
            gains: levels
                .iter()
                .map(|(target, level)| (GainKey::from(*target), *level))
                .collect(),
            ..Replay::default()
        };
        let (controller, stream) = start(
            &mut backend,
            &score,
            plan_config.clone(),
            &stream_config,
            block,
            &replay.gains,
            None,
        )?;
        Ok(Self {
            backend,
            score,
            plan_config,
            stream_config,
            block,
            controller,
            stream: Some(stream),
            replay,
            last: EngineState::default(),
        })
    }

    /// Replaces the Score while it plays (live monitoring, B06-T07): the new plan swaps in
    /// at the next block with a crossfade and keeps the transport (position, speed, loop,
    /// play state and levels; 06 §5). Planning runs here, on the control thread; the audio
    /// thread only adopts the finished graph. A device rebuilt after a loss plays the new
    /// Score.
    ///
    /// Only for the next window of a live stream. When the Score in use has played to its end
    /// and nobody has paused or stopped it, the new one goes on sounding from there. After an
    /// ordinary edit that would start a finished sound by itself (A11Y-15): load that Score
    /// instead.
    ///
    /// # Errors
    ///
    /// [`PlayerError::Plan`] if the Score cannot be planned; [`PlayerError::SwapBusy`] if
    /// two swaps are still waiting, in which case the Score in use stays.
    pub fn swap(&mut self, score: Score) -> Result<(), PlayerError> {
        let rate = self
            .stream
            .as_ref()
            .and_then(|stream| SampleRate::new(stream.sample_rate()))
            .unwrap_or(self.plan_config.sample_rate);
        let plan = RenderPlan::build(&score, &self.plan_config.clone().at_rate(rate))?.plan;
        let graph = Graph::new(plan, GraphConfig::new(self.block));
        self.controller
            .swap(graph)
            .map_err(|_| PlayerError::SwapBusy)?;
        self.score = score;
        Ok(())
    }

    /// Sends a transport or mixer command.
    pub fn send(&mut self, command: Command) {
        match command {
            Command::SetSpeed(speed) => self.replay.speed = Some(speed),
            Command::SetLoop(range) => self.replay.looping = Some(LoopCommand(range)),
            Command::SetGain(target, level) => {
                self.replay.gains.insert(GainKey::from(target), level);
            }
            _ => {}
        }
        self.controller.send(command);
    }

    /// The latest engine state.
    pub fn state(&mut self) -> EngineState {
        self.last = self.controller.state();
        self.last
    }

    /// The open stream.
    #[must_use]
    pub fn stream(&self) -> Option<&Stream> {
        self.stream.as_ref()
    }

    /// The backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// The control tick: flushes commands, frees retired graphs, and rebuilds the stream if
    /// the device was lost or the callback faulted.
    ///
    /// # Errors
    ///
    /// [`PlayerError`] if no device can be opened; call `tick` again to retry.
    pub fn tick(&mut self) -> Result<Option<PlayerEvent>, PlayerError> {
        self.controller.flush();
        self.controller.collect();
        let state = self.controller.state();
        if state.blocks > 0 {
            self.last = state;
        }
        let broken = self
            .stream
            .as_ref()
            .is_none_or(|stream| stream.status().device_lost() || stream.status().fault());
        if broken {
            return self.rebuild();
        }
        // The backend followed a new default device by itself: pause there too (HS-05).
        if self
            .stream
            .as_ref()
            .is_some_and(|stream| stream.status().take_device_changed())
        {
            self.controller.send(Command::Pause);
            let device = self
                .backend
                .devices()
                .ok()
                .and_then(|devices| devices.into_iter().find(|d| d.is_default))
                .map_or_else(|| "the default device".to_owned(), |d| d.name);
            return Ok(Some(PlayerEvent::DeviceChanged { device }));
        }
        Ok(None)
    }

    fn rebuild(&mut self) -> Result<Option<PlayerEvent>, PlayerError> {
        let old_rate = self.stream.as_ref().map(Stream::sample_rate);
        // Drop the old stream (and its processor) before opening the device again.
        self.stream = None;
        // A named device that vanished is replaced by the default device (06 §11).
        let config = StreamConfig {
            device: None,
            ..self.stream_config.clone()
        };
        let position = self.last.graph.position;
        let resume_at = old_rate
            .and_then(SampleRate::new)
            .map(|rate| position.to_seconds(rate));
        let (controller, stream) = start(
            &mut self.backend,
            &self.score,
            self.plan_config.clone(),
            &config,
            self.block,
            &self.replay.gains,
            resume_at,
        )?;
        self.controller = controller;
        if let Some(speed) = self.replay.speed {
            self.controller.send(Command::SetSpeed(speed));
        }
        if let Some(LoopCommand(range)) = self.replay.looping {
            self.controller.send(Command::SetLoop(range));
        }
        let device = stream.device().to_owned();
        self.stream = Some(stream);
        self.stream_config = config;
        Ok(Some(PlayerEvent::DeviceChanged { device }))
    }
}

/// Plans the Score at the device's rate, builds the graph (at `levels`, seeking to
/// `resume_at`, paused) and opens the stream.
fn start<B: AudioBackend>(
    backend: &mut B,
    score: &Score,
    plan_config: PlanConfig,
    stream_config: &StreamConfig,
    block: usize,
    levels: &BTreeMap<GainKey, Db>,
    resume_at: Option<sonarithm_core::Seconds>,
) -> Result<(Controller, Stream), PlayerError> {
    let rate = backend.sample_rate(stream_config.device.as_deref())?;
    let rate = SampleRate::new(rate).ok_or(PlayerError::NoSampleRate)?;
    let plan = RenderPlan::build(score, &plan_config.at_rate(rate))?.plan;
    let mut graph = Graph::new(plan, GraphConfig::new(block));
    // Before the stream opens: the device may ask for its first block at once.
    for (key, level) in levels {
        if let Some(target) = key.target() {
            graph.set_initial_level(target, *level);
        }
    }
    if let Some(frame) = resume_at.and_then(|t| t.to_frames(rate)) {
        graph.apply(Command::Seek(frame));
    }
    let (controller, processor) = realtime(graph);
    let stream = backend.open(stream_config, processor)?;
    Ok((controller, stream))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    use sonarithm_core::{
        Cents, EngineId, InstrumentRef, Mode, Note, ScoreEvent, ScoreHeader, ScoreTrack, Seconds,
        SpecVersion, TrackId, TrackRole,
    };
    use sonarithm_render::{Bus, Processor};

    use super::*;
    use crate::backend::{DeviceInfo, StreamStatus};

    const BLOCK: usize = 256;

    /// A device whose blocks the test asks for itself, so a command is always sent before the
    /// block it should act on.
    #[derive(Clone, Default)]
    struct ByHand {
        processor: Rc<RefCell<Option<Processor>>>,
        opened: Rc<RefCell<usize>>,
    }

    impl AudioBackend for ByHand {
        fn name(&self) -> &'static str {
            "by-hand"
        }

        fn devices(&self) -> Result<Vec<DeviceInfo>, AudioError> {
            Ok(Vec::new())
        }

        fn sample_rate(&self, _device: Option<&str>) -> Result<u32, AudioError> {
            Ok(48_000)
        }

        fn open(&mut self, _: &StreamConfig, processor: Processor) -> Result<Stream, AudioError> {
            *self.processor.borrow_mut() = Some(processor);
            *self.opened.borrow_mut() += 1;
            Ok(Stream {
                status: Arc::new(StreamStatus::default()),
                buffer_frames: None,
                device: "by-hand".to_owned(),
                sample_rate: 48_000,
                channels: 2,
                _keep: Box::new(()),
            })
        }
    }

    impl ByHand {
        /// The next `blocks` blocks, interleaved.
        fn play(&self, blocks: usize) -> Vec<f32> {
            let mut out = vec![0.0; 2 * BLOCK * blocks];
            let mut processor = self.processor.borrow_mut();
            let processor = processor.as_mut().unwrap();
            for block in out.chunks_mut(2 * BLOCK) {
                processor.process(block, None);
            }
            out
        }
    }

    /// One long tone, quiet enough that the limiter never acts.
    fn drone() -> Score {
        let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 1);
        header.duration = Seconds(10.0);
        let mut score = Score::new(header);
        let mut track = ScoreTrack::new(
            TrackId::new("drone"),
            TrackRole::Data,
            EngineId::from_static("numisona"),
            InstrumentRef("sine".to_owned()),
        );
        track.gain = Db(-12.0);
        track.events = vec![ScoreEvent::Note(Note::new(
            Seconds(0.0),
            Seconds(10.0),
            Cents(0.0),
        ))];
        score.tracks = vec![track];
        score
    }

    fn open(levels: &[(GainTarget, Db)]) -> (Player<ByHand>, ByHand) {
        let device = ByHand::default();
        let player = Player::open_with_levels(
            device.clone(),
            drone(),
            PlanConfig::new(SampleRate::HZ_48000),
            StreamConfig::default(),
            BLOCK,
            levels,
        )
        .unwrap();
        (player, device)
    }

    /// Every sample of `quiet` is `level` below the same sample of `reference`.
    fn assert_below(quiet: &[f32], reference: &[f32], level: Db) {
        let gain = level.to_gain();
        assert!(
            reference[..2 * BLOCK].iter().any(|s| s.abs() > 1e-5),
            "the first block sounds"
        );
        for (i, (q, r)) in quiet.iter().zip(reference).enumerate() {
            let expected = f64::from(*r) * gain;
            assert!(
                (f64::from(*q) - expected).abs() <= 1e-3 * gain,
                "sample {i}: {q}, not {expected}"
            );
        }
    }

    /// The levels used below: 95 dB down in all, each target with its part.
    const LEVELS: [(GainTarget, Db); 3] = [
        (GainTarget::Master, Db(-60.0)),
        (GainTarget::Duck, Db(-20.0)),
        (GainTarget::Bus(Bus::Data), Db(-15.0)),
    ];

    /// A11Y-15, F-310: a stream starts at the volume that is set, from its first frame.
    #[test]
    fn a11y_15_a_new_stream_starts_at_its_levels() {
        let (mut reference, loud) = open(&[]);
        reference.send(Command::Play);
        let loud = loud.play(20);
        let single = LEVELS.map(|(target, level)| (vec![(target, level)], level));
        let all = (LEVELS.to_vec(), Db(-95.0));
        for (levels, total) in single.into_iter().chain([all]) {
            let (mut player, device) = open(&levels);
            player.send(Command::Play);
            assert_below(&device.play(20), &loud, total);
        }
    }

    /// A11Y-15, HS-05, F-310: a stream rebuilt after a device loss starts at the latest levels,
    /// those it was opened with and those set since.
    #[test]
    fn a11y_15_a_rebuilt_stream_starts_at_its_levels() {
        let rebuilt = |opened: &[(GainTarget, Db)], set: &[(GainTarget, Db)]| {
            let (mut player, device) = open(opened);
            for (target, level) in set {
                player.send(Command::SetGain(*target, *level));
            }
            player.send(Command::Play);
            device.play(20);
            player.tick().unwrap();
            player.stream().unwrap().status().lose_device();
            assert!(player.tick().unwrap().is_some(), "moved to a new device");
            assert_eq!(*device.opened.borrow(), 2);
            player.send(Command::Play);
            device.play(20)
        };
        let loud = rebuilt(&[], &[]);
        assert_below(&rebuilt(&LEVELS, &[]), &loud, Db(-95.0));
        assert_below(&rebuilt(&[], &LEVELS), &loud, Db(-95.0));
        let changed = rebuilt(&LEVELS, &[(GainTarget::Master, Db(-40.0))]);
        assert_below(&changed, &loud, Db(-75.0));
    }
}
