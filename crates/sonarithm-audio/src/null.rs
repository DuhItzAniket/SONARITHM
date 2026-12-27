// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A timer-driven null device (testing-strategy §9.3): a thread that calls the callback in
//! fixed blocks, paced like a real device or as fast as possible, with no audio hardware.
//! It drives the allocation soak, the real-time-path equivalence test, and tests of device
//! loss, so they run on CI machines without sound cards.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rtrb::{Consumer, Producer, RingBuffer};
use sonarithm_render::Processor;

use crate::backend::{
    AudioBackend, AudioError, DeviceInfo, OutputPath, Stream, StreamConfig, StreamStatus,
};
use crate::callback::Callback;

/// The null device's identifier and name.
pub const NULL_DEVICE: &str = "null";

/// How the null device runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct NullConfig {
    /// Frames per callback.
    pub block: usize,
    /// The device's sample rate.
    pub sample_rate: u32,
    /// Channels per frame.
    pub channels: u16,
    /// Sleep between callbacks to match real time; otherwise run as fast as possible.
    ///
    /// A paced device counts an underrun (an xrun) whenever a block is ready after its
    /// deadline, one period after the device asked for it. That is a device holding two
    /// periods, the one playing and the one being rendered: stricter than most real devices.
    pub paced: bool,
    /// Interleaved samples to keep for inspection, at most.
    pub capture: usize,
    /// How long every call into the "driver" takes (listing devices, reading the rate,
    /// opening a stream): a slow driver, for the test that start-up never waits for one
    /// (B01-T07). Zero by default.
    pub driver_delay: Duration,
    /// Once, before this block, the paced device stops for this long, as when the machine is
    /// busy: for tests of what is played after that. None by default.
    pub stall: Option<(u32, Duration)>,
    /// Once, before this block, the device goes away, and the one that takes its place has this
    /// sample rate: for tests of what plays on. None by default.
    pub replaced: Option<(u32, u32)>,
}

impl NullConfig {
    /// Stereo at `sample_rate` in blocks of `block`, paced, capturing nothing.
    #[must_use]
    pub fn new(sample_rate: u32, block: usize) -> Self {
        Self {
            block: block.max(1),
            sample_rate,
            channels: 2,
            paced: true,
            capture: 0,
            driver_delay: Duration::ZERO,
            stall: None,
            replaced: None,
        }
    }

    /// Waits for the simulated driver.
    fn driver(&self) {
        if !self.driver_delay.is_zero() {
            std::thread::sleep(self.driver_delay);
        }
    }
}

/// A backend whose one device is a thread.
pub struct NullBackend {
    config: NullConfig,
    captured: Option<Consumer<f32>>,
    current: Option<Arc<NullControl>>,
}

/// Control over an open null stream, for tests: stop it or make its device disappear.
#[derive(Debug)]
pub struct NullControl {
    stop: AtomicBool,
    status: Arc<StreamStatus>,
}

impl NullControl {
    /// Makes the device disappear, as an unplugged headset does.
    pub fn unplug(&self) {
        self.status.lose_device();
        self.stop.store(true, Ordering::Release);
    }
}

impl NullBackend {
    /// A null backend with `config`.
    #[must_use]
    pub fn new(config: NullConfig) -> Self {
        Self {
            config,
            captured: None,
            current: None,
        }
    }

    /// Takes the samples captured so far by the last opened stream (interleaved).
    pub fn take_captured(&mut self) -> Vec<f32> {
        let Some(consumer) = &mut self.captured else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(consumer.slots());
        while let Ok(sample) = consumer.pop() {
            out.push(sample);
        }
        out
    }

    /// Control over the last opened stream.
    #[must_use]
    pub fn control(&self) -> Option<Arc<NullControl>> {
        self.current.clone()
    }
}

/// Stops the device thread when the stream is dropped.
struct NullStream {
    control: Arc<NullControl>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for NullStream {
    fn drop(&mut self) {
        self.control.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl AudioBackend for NullBackend {
    fn name(&self) -> &'static str {
        "null"
    }

    fn devices(&self) -> Result<Vec<DeviceInfo>, AudioError> {
        self.config.driver();
        Ok(vec![DeviceInfo {
            id: NULL_DEVICE.to_owned(),
            name: NULL_DEVICE.to_owned(),
            is_default: true,
            sample_rate: Some(self.config.sample_rate),
            channels: Some(self.config.channels),
        }])
    }

    fn sample_rate(&self, _device: Option<&str>) -> Result<u32, AudioError> {
        self.config.driver();
        Ok(self.config.sample_rate)
    }

    fn open(&mut self, config: &StreamConfig, processor: Processor) -> Result<Stream, AudioError> {
        self.config.driver();
        if config.device.as_deref().is_some_and(|id| id != NULL_DEVICE) {
            return Err(AudioError::DeviceNotFound);
        }
        let device = self.config;
        if let Some((_, next)) = self.config.replaced.take() {
            self.config.sample_rate = next;
        }
        if processor.sample_rate().get() != device.sample_rate {
            return Err(AudioError::SampleRate {
                plan_rate: processor.sample_rate(),
                device_rate: device.sample_rate,
            });
        }
        let status = Arc::new(StreamStatus::default());
        let control = Arc::new(NullControl {
            stop: AtomicBool::new(false),
            status: Arc::clone(&status),
        });
        let (producer, consumer) = RingBuffer::new(device.capture.max(1));
        self.captured = Some(consumer);
        self.current = Some(Arc::clone(&control));
        let callback = Callback::new(processor, Arc::clone(&status));
        let thread_control = Arc::clone(&control);
        let thread = std::thread::Builder::new()
            .name("sonarithm-null-device".to_owned())
            .spawn(move || run(callback, device, producer, &thread_control))
            .map_err(|error| AudioError::Backend(error.to_string()))?;
        Ok(Stream {
            status,
            buffer_frames: u32::try_from(device.block).ok(),
            device: NULL_DEVICE.to_owned(),
            sample_rate: device.sample_rate,
            channels: device.channels,
            device_id: Some(NULL_DEVICE.to_owned()),
            output: OutputPath::Silent,
            _keep: Box::new(NullStream {
                control,
                thread: Some(thread),
            }),
        })
    }
}

/// The device thread: one callback per block until stopped.
fn run(
    mut callback: Callback,
    device: NullConfig,
    mut capture: Producer<f32>,
    control: &NullControl,
) {
    // Real-time priority, as real device threads have it, so missed deadlines measure the
    // render and not the scheduler's treatment of a normal thread.
    #[cfg(windows)]
    let _priority = audio_thread_priority::promote_current_thread_to_real_time(
        u32::try_from(device.block).unwrap_or(u32::MAX),
        device.sample_rate,
    );
    let channels = usize::from(device.channels);
    let mut buffer = vec![0.0; device.block * channels];
    let period = Duration::from_nanos(
        u64::try_from(device.block).unwrap_or(u64::MAX) * 1_000_000_000
            / u64::from(device.sample_rate.max(1)),
    );
    // Deadlines run from an anchor that moves to the present after a missed one, so one
    // late block counts once.
    let mut anchor = Instant::now();
    let mut anchored_at = 0_u32;
    let mut blocks = 0_u32;
    while !control.stop.load(Ordering::Acquire) {
        if device.replaced.is_some_and(|(block, _)| block == blocks) {
            control.unplug();
            break;
        }
        // The device's clock: block n starts at n periods.
        let now = period * blocks;
        callback.fill(&mut buffer, channels, Some(now), Some(now + period));
        for &sample in &buffer {
            if capture.push(sample).is_err() {
                break;
            }
        }
        blocks = blocks.saturating_add(1);
        if device.paced {
            if let Some((_, pause)) = device.stall.filter(|(block, _)| *block == blocks) {
                std::thread::sleep(pause);
            }
            let due = anchor + period * (blocks - anchored_at);
            let now = Instant::now();
            if let Some(wait) = due.checked_duration_since(now) {
                std::thread::sleep(wait);
            } else {
                control.status.xrun();
                anchor = now;
                anchored_at = blocks;
            }
        }
    }
}
