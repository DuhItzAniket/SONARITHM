// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The order of the outputs and what moves on to the next one, on outputs whose failures the
//! tests choose: no real driver refuses RAW on request.

use std::cell::RefCell;
use std::rc::Rc;

use sonarithm_core::{
    Cents, Db, EngineId, InstrumentRef, Mode, Note, SampleRate, Score, ScoreEvent, ScoreHeader,
    ScoreTrack, Seconds, SpecVersion, TrackId, TrackRole,
};
use sonarithm_render::graph::{Command, GainTarget};
use sonarithm_render::{PlanConfig, Processor};

use super::*;
use crate::backend::OutputPath;
use crate::player::{Player, PlayerEvent};

const BLOCK: usize = 256;
const SPEAKERS: &str = "speakers";
const HEADSET: &str = "headset";

/// The computer's devices.
struct Devices {
    default: &'static str,
    there: Vec<&'static str>,
}

/// What a test sets on an output, and what it sees of it.
struct State {
    rate: u32,
    /// The rate of the headset, where it is another one.
    headset_rate: Option<u32>,
    /// Why it does not even say its rate or its devices.
    mute: Option<fn() -> AudioError>,
    /// Why it does not open.
    refuse: Option<fn() -> AudioError>,
    /// The device that becomes the default while it refuses.
    replaced_by: Option<&'static str>,
    /// What the last stream was asked for.
    asked: StreamConfig,
    /// Whether it gives the processor back then.
    gives_back: bool,
    opened: usize,
    playing: Option<(Processor, Arc<StreamStatus>)>,
}

#[derive(Clone)]
struct Fake {
    path: OutputPath,
    devices: Rc<RefCell<Devices>>,
    state: Rc<RefCell<State>>,
}

impl Fake {
    fn rate(&self, device: Option<&str>) -> u32 {
        let state = self.state.borrow();
        let headset = self.device_id(device).as_deref() == Some(HEADSET);
        state.headset_rate.filter(|_| headset).unwrap_or(state.rate)
    }
}

impl Output for Fake {
    fn path(&self) -> OutputPath {
        self.path
    }

    fn devices(&self) -> Result<Vec<DeviceInfo>, AudioError> {
        self.state.borrow().mute.map_or(Ok(()), |why| Err(why()))?;
        Ok(vec![DeviceInfo {
            id: SPEAKERS.to_owned(),
            name: format!("{:?}", self.path),
            is_default: true,
            sample_rate: None,
            channels: None,
        }])
    }

    fn device_id(&self, device: Option<&str>) -> Option<String> {
        let devices = self.devices.borrow();
        let id = device.unwrap_or(devices.default);
        devices.there.contains(&id).then(|| id.to_owned())
    }

    fn sample_rate(&self, device: Option<&str>) -> Result<u32, AudioError> {
        self.state.borrow().mute.map_or(Ok(()), |why| Err(why()))?;
        if self.device_id(device).is_none() {
            return Err(AudioError::DeviceNotFound);
        }
        Ok(self.rate(device))
    }

    fn open(&mut self, config: &StreamConfig, processor: Processor) -> Result<Stream, Refused> {
        let rate = self.rate(config.device.as_deref());
        let mut state = self.state.borrow_mut();
        state.asked = config.clone();
        if let Some(default) = state.replaced_by {
            self.devices.borrow_mut().default = default;
        }
        let refused = state.refuse.map(|why| why()).or_else(|| {
            (processor.sample_rate().get() != rate).then(|| AudioError::SampleRate {
                plan_rate: processor.sample_rate(),
                device_rate: rate,
            })
        });
        if let Some(error) = refused {
            let mut refused = Refused::unplayed(error, processor);
            if !state.gives_back {
                refused.processor = None;
            }
            return Err(refused);
        }
        let status = Arc::new(StreamStatus::default());
        state.opened += 1;
        state.playing = Some((processor, Arc::clone(&status)));
        Ok(Stream {
            status,
            buffer_frames: None,
            device: "a device".to_owned(),
            sample_rate: rate,
            channels: 2,
            device_id: self.device_id(config.device.as_deref()),
            output: self.path,
            _keep: Box::new(()),
        })
    }
}

/// The three outputs of Windows, all of which work.
struct Computer {
    outputs: [Fake; 3],
    /// The first of them that this system has: 2 on macOS and Linux.
    from: usize,
    memory: SystemMemory,
}

impl Computer {
    fn new() -> Self {
        let devices = Rc::new(RefCell::new(Devices {
            default: SPEAKERS,
            there: vec![SPEAKERS, HEADSET],
        }));
        let output = |path| Fake {
            path,
            devices: Rc::clone(&devices),
            state: Rc::new(RefCell::new(State {
                rate: 48_000,
                headset_rate: None,
                mute: None,
                refuse: None,
                replaced_by: None,
                asked: StreamConfig::default(),
                gives_back: true,
                opened: 0,
                playing: None,
            })),
        };
        Self {
            outputs: [OutputPath::Raw, OutputPath::Normal, OutputPath::Cpal].map(output),
            from: 0,
            memory: SystemMemory::default(),
        }
    }

    fn state(&self, output: usize) -> std::cell::RefMut<'_, State> {
        self.outputs[output].state.borrow_mut()
    }

    fn devices(&self) -> std::cell::RefMut<'_, Devices> {
        self.outputs[0].devices.borrow_mut()
    }

    fn backend(&self) -> SystemBackend {
        let outputs = self.outputs[self.from..]
            .iter()
            .map(|output| Box::new(output.clone()) as Box<dyn Output>)
            .collect();
        SystemBackend::over(outputs, self.memory.clone())
    }

    fn open_on(
        &self,
        device: Option<&str>,
        levels: &[(GainTarget, Db)],
    ) -> Result<Player<SystemBackend>, crate::PlayerError> {
        Player::open_with_levels(
            self.backend(),
            drone(),
            PlanConfig::new(SampleRate::HZ_48000),
            StreamConfig {
                device: device.map(str::to_owned),
                buffer_frames: Some(960),
            },
            BLOCK,
            levels,
        )
    }

    fn open(&self) -> Player<SystemBackend> {
        self.open_on(None, &[]).unwrap()
    }

    /// The next `blocks` blocks of the stream on `output`.
    fn play(&self, output: usize, blocks: usize) -> Vec<f32> {
        let mut out = vec![0.0; 2 * BLOCK * blocks];
        let mut state = self.state(output);
        let (processor, _) = state.playing.as_mut().unwrap();
        for block in out.chunks_mut(2 * BLOCK) {
            processor.process(block, None);
        }
        out
    }

    fn status(&self, output: usize) -> Arc<StreamStatus> {
        Arc::clone(&self.state(output).playing.as_ref().unwrap().1)
    }

    /// The stream on `output` is lost, and the player notices.
    fn lose(&self, output: usize, player: &mut Player<SystemBackend>) {
        self.status(output).lose_device();
        rebuilt(player);
    }

    /// As if the last stream had been opened `ago`.
    fn opened(&self, ago: Duration) {
        let mut memory = self.memory.lock();
        let last = memory.last.as_mut().unwrap();
        last.at = last.at.checked_sub(ago).unwrap();
    }
}

/// The player notices that its stream is lost, and tells it once.
fn rebuilt(player: &mut Player<SystemBackend>) {
    let event = player.tick().unwrap();
    assert!(matches!(event, Some(PlayerEvent::DeviceChanged { .. })));
    assert_eq!(player.tick().unwrap(), None);
}

/// The device that plays, by its stream and by the player.
fn device(player: &Player<SystemBackend>) -> &str {
    let id = player.stream().unwrap().device_id().unwrap();
    assert_eq!(player.device_id(), Some(id));
    id
}

fn path(player: &Player<SystemBackend>) -> OutputPath {
    player.stream().unwrap().output()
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

fn failure() -> AudioError {
    AudioError::Backend("refused".to_owned())
}

/// ADR-0016: RAW first on Windows, and cpal alone elsewhere. It opens no device.
#[test]
fn the_system_has_its_outputs_in_their_order() {
    let system = SystemBackend::new(SystemMemory::default());
    let paths: Vec<OutputPath> = system.outputs.iter().map(|output| output.path()).collect();
    let windows = [OutputPath::Raw, OutputPath::Normal, OutputPath::Cpal];
    let expected = if cfg!(windows) {
        &windows[..]
    } else {
        &windows[2..]
    };
    assert_eq!(paths, expected);
}

/// ADR-0016: RAW first, then the device's own processing, then cpal.
#[test]
fn the_outputs_are_tried_in_their_order() {
    let computer = Computer::new();
    assert_eq!(path(&computer.open()), OutputPath::Raw);
    computer.state(0).refuse = Some(failure);
    assert_eq!(path(&computer.open()), OutputPath::Normal);
    computer.state(1).refuse = Some(failure);
    assert_eq!(path(&computer.open()), OutputPath::Cpal);
    computer.state(2).refuse = Some(failure);
    let error = computer.open_on(None, &[]).err().unwrap();
    assert!(error.to_string().contains("refused"), "{error}");
    // A refusal alone is not remembered: the device may only have been busy.
    computer.state(0).refuse = None;
    assert_eq!(path(&computer.open()), OutputPath::Raw);
}

/// An output can fail before anything is opened: when it is asked for the rate.
#[test]
fn an_output_that_does_not_even_answer_leads_to_the_next() {
    let computer = Computer::new();
    let named = |computer: &Computer| computer.backend().devices().unwrap()[0].name.clone();
    for (output, path_after) in [(0, OutputPath::Normal), (1, OutputPath::Cpal)] {
        computer.state(output).mute = Some(failure);
        computer.state(output).refuse = Some(failure);
        assert_eq!(path(&computer.open()), path_after);
        assert_eq!(named(&computer), format!("{path_after:?}"));
    }
    computer.state(2).mute = Some(failure);
    assert!(computer.open_on(None, &[]).is_err());
    computer.state(0).mute = Some(|| AudioError::NoDevice);
    let error = computer.open_on(None, &[]).err().unwrap();
    assert_eq!(error.to_string(), AudioError::NoDevice.to_string());
}

/// Every output is asked for the chosen device, its rate and the buffer that was set.
#[test]
fn a_chosen_device_and_the_buffer_reach_every_output() {
    let computer = Computer::new();
    for output in 0..3 {
        computer.state(output).headset_rate = Some(44_100);
        let player = computer.open_on(Some(HEADSET), &[]).unwrap();
        assert_eq!(device(&player), HEADSET);
        assert_eq!(player.stream().unwrap().sample_rate(), 44_100);
        let asked = computer.state(output).asked.clone();
        assert_eq!(
            asked,
            StreamConfig::default().on_device(HEADSET).with_buffer(960)
        );
        computer.state(output).refuse = Some(failure);
        for next in 0..3 {
            computer.state(next).headset_rate = Some(44_100);
        }
    }
}

/// Another device becomes the default while RAW fails to open: that says nothing about RAW on
/// the new one, so it starts there from the beginning.
#[test]
fn a_new_default_during_an_open_starts_from_raw() {
    let computer = Computer::new();
    computer.state(0).refuse = Some(failure);
    computer.state(0).replaced_by = Some(HEADSET);
    // RAW is tried twice, once on each device, and then the next output.
    assert_eq!(path(&computer.open()), OutputPath::Normal);

    let computer = Computer::new();
    let only_once = || {
        thread_local!(static ASKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
        if ASKED.replace(true) {
            AudioError::NoDevice
        } else {
            failure()
        }
    };
    computer.state(0).refuse = Some(only_once);
    computer.state(0).replaced_by = Some(HEADSET);
    let error = computer.open_on(None, &[]).err().unwrap();
    assert_eq!(
        error.to_string(),
        AudioError::NoDevice.to_string(),
        "RAW again"
    );
    assert_eq!(computer.state(1).opened, 0);
}

/// A device that is not there is not there for the next output either.
#[test]
fn only_a_failing_device_api_leads_to_the_next_output() {
    for refuse in [(|| AudioError::NoDevice) as fn() -> AudioError, || {
        AudioError::DeviceNotFound
    }] {
        let computer = Computer::new();
        computer.state(0).refuse = Some(refuse);
        let error = computer.open_on(None, &[]).err().unwrap();
        assert_eq!(error.to_string(), refuse().to_string());
        assert_eq!(computer.state(1).opened, 0);
    }
    // Nothing is left to play when the processor is gone.
    let computer = Computer::new();
    computer.state(0).refuse = Some(failure);
    computer.state(0).gives_back = false;
    assert!(computer.open_on(None, &[]).is_err());
    assert_eq!(computer.state(1).opened, 0);
}

/// A11Y-15, F-310: a refused output takes nothing of the sound or its levels with it.
#[test]
fn a11y_15_the_next_output_plays_the_same_at_the_same_levels() {
    let play = |refuse: Option<fn() -> AudioError>, output: usize, levels: &[_]| {
        let computer = Computer::new();
        computer.state(0).refuse = refuse;
        let mut player = computer.open_on(None, levels).unwrap();
        player.send(Command::Play);
        computer.play(output, 20)
    };
    let quiet = [(GainTarget::Master, Db(-60.0))];
    let expected = play(None, 0, &quiet);
    assert!(expected.iter().any(|sample| *sample != 0.0));
    assert_eq!(play(Some(failure), 1, &quiet), expected);
    assert_ne!(play(Some(failure), 1, &[]), expected);
}

/// The plan is made for the rate of the output that opens, also when that is not the first.
#[test]
fn an_output_with_another_rate_gets_its_own_plan() {
    let computer = Computer::new();
    computer.state(0).rate = 44_100;
    computer.state(0).refuse = Some(failure);
    let player = computer.open();
    assert_eq!(path(&player), OutputPath::Normal);
    assert_eq!(player.stream().unwrap().sample_rate(), 48_000);
    // That is for this once and for this device.
    computer.state(0).rate = 48_000;
    computer.state(0).refuse = None;
    let mut player = player;
    computer.devices().default = HEADSET;
    computer.status(1).lose_to_another_default();
    rebuilt(&mut player);
    assert_eq!((path(&player), device(&player)), (OutputPath::Raw, HEADSET));
    // It does not hold back the step after an early loss either.
    let computer = Computer::new();
    computer.state(0).rate = 44_100;
    computer.state(0).refuse = Some(failure);
    let mut player = computer.open();
    computer.lose(1, &mut player);
    assert_eq!(path(&player), OutputPath::Cpal);
    // A device whose rate never fits is reported, not tried for ever.
    let computer = Computer::new();
    computer.state(0).refuse = Some(|| AudioError::SampleRate {
        plan_rate: SampleRate::HZ_48000,
        device_rate: 44_100,
    });
    assert!(computer.open_on(None, &[]).is_err());
}

/// A11Y-15, HS-05: an output that dies at once is replaced by the next one, which can be about
/// 12 dB louder (F-032). It takes over in silence and stays silent until the user plays.
#[test]
fn a11y_15_the_step_to_a_louder_output_never_happens_while_it_sounds() {
    let computer = Computer::new();
    let mut player = computer.open();
    player.send(Command::Play);
    let before = computer.play(0, 40);
    assert!(before.iter().any(|sample| *sample != 0.0), "it sounds");
    computer.lose(0, &mut player);
    assert_eq!(path(&player), OutputPath::Normal);
    let after = computer.play(1, 200);
    assert!(after.iter().all(|sample| *sample == 0.0), "silence");
    assert!(!player.state().graph.playing);
    player.send(Command::Play);
    let resumed = computer.play(1, 40);
    assert!(resumed.iter().any(|sample| *sample != 0.0), "on request");
}

/// An output that died at once is not tried on that device again while the application runs.
#[test]
fn an_output_that_dies_at_once_is_left_for_that_device_only() {
    let computer = Computer::new();
    // The chosen device, which is not the default: the sound stays there.
    let mut player = computer.open_on(Some(HEADSET), &[]).unwrap();
    computer.lose(0, &mut player);
    assert_eq!(
        (path(&player), device(&player)),
        (OutputPath::Normal, HEADSET)
    );
    drop(player);
    let mut player = computer.open_on(Some(HEADSET), &[]).unwrap();
    assert_eq!(path(&player), OutputPath::Normal);
    assert_eq!(path(&computer.open()), OutputPath::Raw, "the speakers");
    drop(player);

    player = computer.open_on(Some(HEADSET), &[]).unwrap();
    computer.lose(1, &mut player);
    assert_eq!(
        (path(&player), device(&player)),
        (OutputPath::Cpal, HEADSET)
    );
    // The next start of the application tries RAW again.
    let next = Computer {
        memory: SystemMemory::default(),
        ..computer
    };
    let player = next.open_on(Some(HEADSET), &[]).unwrap();
    assert_eq!(path(&player), OutputPath::Raw);
}

/// When the last output dies at once too, it is not opened again and again: a chosen device
/// gives way to the default one, and without another device the loss is reported. The user can
/// still try again.
#[test]
fn a_device_on_which_nothing_works_is_given_up() {
    let computer = Computer::new();
    for output in 0..2 {
        computer.state(output).refuse = Some(failure);
    }
    let mut player = computer.open_on(Some(HEADSET), &[]).unwrap();
    computer.lose(2, &mut player);
    assert_eq!(
        (path(&player), device(&player)),
        (OutputPath::Cpal, SPEAKERS)
    );
    computer.status(2).lose_device();
    let error = player.tick().unwrap_err().to_string();
    assert!(
        error.contains("stopped as soon as it was opened"),
        "{error}"
    );
    drop(player);
    assert_eq!(path(&computer.open()), OutputPath::Cpal);
}

/// The same on a system with cpal alone: a chosen device that dies at once is not opened, and
/// announced, for ever.
#[test]
fn a_device_that_dies_at_once_is_given_up_with_one_output_too() {
    let mut computer = Computer::new();
    computer.from = 2;
    let mut player = computer.open_on(Some(HEADSET), &[]).unwrap();
    computer.lose(2, &mut player);
    assert_eq!(
        (path(&player), device(&player)),
        (OutputPath::Cpal, SPEAKERS)
    );
    computer.status(2).lose_device();
    assert!(player.tick().is_err());
    drop(player);
    // One that worked for a while and is still there keeps the sound.
    let mut player = computer.open_on(Some(HEADSET), &[]).unwrap();
    computer.opened(Duration::from_secs(60));
    computer.lose(2, &mut player);
    assert_eq!(device(&player), HEADSET);
}

/// 2 s are the limit, from the opening to the loss and not to the time the player looks.
#[test]
fn only_a_loss_within_two_seconds_is_an_early_one() {
    for (lived_ms, after) in [(1_900, OutputPath::Normal), (2_100, OutputPath::Raw)] {
        let computer = Computer::new();
        let mut player = computer.open();
        computer.opened(Duration::from_millis(lived_ms));
        computer.lose(0, &mut player);
        assert_eq!(path(&player), after, "{lived_ms} ms");
    }
    // The player was busy for three seconds.
    let computer = Computer::new();
    let mut player = computer.open();
    let status = computer.status(0);
    status.lose_device_after(Duration::from_secs(3));
    computer.opened(Duration::from_secs(4));
    rebuilt(&mut player);
    assert_eq!(path(&player), OutputPath::Normal);
}

/// A loss that is not the output's fault does not cost the device its RAW mode.
#[test]
fn a_device_that_is_changed_unplugged_or_set_up_anew_keeps_its_output() {
    // Another default device.
    let computer = Computer::new();
    let mut player = computer.open();
    computer.devices().default = HEADSET;
    computer.status(0).lose_to_another_default();
    rebuilt(&mut player);
    assert_eq!((path(&player), device(&player)), (OutputPath::Raw, HEADSET));
    computer.devices().default = SPEAKERS;
    assert_eq!(path(&computer.open()), OutputPath::Raw);
    // cpal only says that the stream is lost then.
    let mut player = computer.open();
    computer.devices().default = HEADSET;
    computer.lose(0, &mut player);
    assert_eq!((path(&player), device(&player)), (OutputPath::Raw, HEADSET));
    computer.devices().default = SPEAKERS;
    assert_eq!(path(&computer.open()), OutputPath::Raw);

    // Unplugged, and back.
    let mut player = computer.open();
    *computer.devices() = Devices {
        default: HEADSET,
        there: vec![HEADSET],
    };
    computer.lose(0, &mut player);
    assert_eq!((path(&player), device(&player)), (OutputPath::Raw, HEADSET));
    *computer.devices() = Devices {
        default: SPEAKERS,
        there: vec![SPEAKERS, HEADSET],
    };
    assert_eq!(path(&computer.open()), OutputPath::Raw);

    // Another rate in the settings of Windows.
    let mut player = computer.open();
    computer.state(0).rate = 44_100;
    computer.lose(0, &mut player);
    assert_eq!(path(&player), OutputPath::Raw);

    // One setting after the other, on a device that has worked for a while.
    computer.opened(Duration::from_secs(60));
    computer.lose(0, &mut player);
    computer.lose(0, &mut player);
    assert_eq!(path(&player), OutputPath::Raw);
    // But not for ever.
    computer.lose(0, &mut player);
    assert_eq!(path(&player), OutputPath::Normal);
}
