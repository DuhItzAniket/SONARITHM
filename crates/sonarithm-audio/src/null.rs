// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A timer-driven null device (testing-strategy §9.3): a thread that calls the callback in
//! fixed blocks, paced like a real device or as fast as possible, with no audio hardware.
//! It drives the allocation soak, the real-time-path equivalence test, and tests of device
//! loss, so they run on CI machines without sound cards.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
    /// Where the paced device writes how well it kept time, for the soaks. None by default.
    pub times: Option<&'static NullTimes>,
}

/// How well a paced null device kept time (F-332). It splits the device's xruns by their
/// cause, so that a soak can tell a machine that wakes a thread late from a render that is
/// too slow. It counts on over every stream that is given it.
///
/// The counters are the device's own measurement. What an xrun is does not depend on them.
#[derive(Debug, Default)]
pub struct NullTimes {
    /// Nanoseconds of sound asked for, and the time that took.
    played: AtomicU64,
    elapsed: AtomicU64,
    late_wakes: AtomicU64,
    slow_renders: AtomicU64,
    /// The longest of all sleeps past their end, and of all renders, in nanoseconds.
    longest_wake: AtomicU64,
    longest_render: AtomicU64,
}

/// Two are equal only when they are the same one: the configuration compares by it.
impl PartialEq for NullTimes {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for NullTimes {}

/// Why a block was not ready at its deadline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Late {
    /// The thread woke too late: rendered from its due time on, the block would have been
    /// ready.
    Wake,
    /// The render took longer than a period, so that no wake would have been early enough.
    Render,
}

impl Late {
    /// The cause for a block that was `render` in the making and was not ready at its
    /// deadline.
    fn of(render: Duration, period: Duration) -> Self {
        if render > period {
            Self::Render
        } else {
            Self::Wake
        }
    }
}

impl NullTimes {
    /// Nothing counted yet. `const`, so that a program can keep it in a `static`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            played: AtomicU64::new(0),
            elapsed: AtomicU64::new(0),
            late_wakes: AtomicU64::new(0),
            slow_renders: AtomicU64::new(0),
            longest_wake: AtomicU64::new(0),
            longest_render: AtomicU64::new(0),
        }
    }

    /// Xruns whose block would have been ready if the thread had woken on time.
    #[must_use]
    pub fn late_wakes(&self) -> u64 {
        self.late_wakes.load(Ordering::Relaxed)
    }

    /// Xruns whose block took longer than a period to render.
    #[must_use]
    pub fn slow_renders(&self) -> u64 {
        self.slow_renders.load(Ordering::Relaxed)
    }

    /// The longest time a sleep went on after its end, whether an xrun followed or not.
    #[must_use]
    pub fn longest_wake(&self) -> Duration {
        Duration::from_nanos(self.longest_wake.load(Ordering::Relaxed))
    }

    /// The longest time a block took to render, whether an xrun followed or not. It includes
    /// the time in which the system ran something else.
    #[must_use]
    pub fn longest_render(&self) -> Duration {
        Duration::from_nanos(self.longest_render.load(Ordering::Relaxed))
    }

    /// The sound played as a share of the time it took: 1 in real time. None before the first
    /// block.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "a share for a report; 2^53 ns are 104 days"
    )]
    pub fn share_of_real_time(&self) -> Option<f64> {
        let elapsed = self.elapsed.load(Ordering::Relaxed);
        (elapsed > 0).then(|| self.played.load(Ordering::Relaxed) as f64 / elapsed as f64)
    }

    fn woke(&self, late: Duration) {
        self.longest_wake.fetch_max(nanos(late), Ordering::Relaxed);
    }

    fn rendered(&self, took: Duration) {
        self.longest_render
            .fetch_max(nanos(took), Ordering::Relaxed);
    }

    fn missed(&self, late: Late) {
        let count = match late {
            Late::Wake => &self.late_wakes,
            Late::Render => &self.slow_renders,
        };
        count.fetch_add(1, Ordering::Relaxed);
    }

    fn passed(&self, played: Duration, elapsed: Duration) {
        self.played.fetch_add(nanos(played), Ordering::Relaxed);
        self.elapsed.fetch_add(nanos(elapsed), Ordering::Relaxed);
    }
}

/// One line for a soak's report.
impl std::fmt::Display for NullTimes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ms = |time: Duration| time.as_secs_f64() * 1_000.0;
        match self.share_of_real_time() {
            Some(share) => write!(f, "{:.1} % of real time", share * 100.0)?,
            None => write!(f, "nothing played")?,
        }
        write!(
            f,
            "; xruns after a late wake {}, after a slow render {}; longest late wake {:.1} ms, \
             longest render {:.1} ms",
            self.late_wakes(),
            self.slow_renders(),
            ms(self.longest_wake()),
            ms(self.longest_render()),
        )
    }
}

/// Whole nanoseconds, at most what fits.
fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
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
            times: None,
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
    // render and not the scheduler's treatment of a normal thread. Elsewhere than on Windows
    // they measure both, and `NullTimes` tells them apart (F-332).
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
    // When this block's render began: the end of the last sleep, or the last missed deadline.
    let mut began = anchor;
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
            let render = now.duration_since(began);
            let next = if let Some(wait) = due.checked_duration_since(now) {
                std::thread::sleep(wait);
                Instant::now()
            } else {
                control.status.xrun();
                anchor = now;
                anchored_at = blocks;
                now
            };
            if let Some(times) = device.times {
                times.rendered(render);
                if anchored_at == blocks {
                    times.missed(Late::of(render, period));
                } else {
                    times.woke(next.saturating_duration_since(due));
                }
                times.passed(period, next.duration_since(began));
            }
            began = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use sonarithm_core::SampleRate;
    use sonarithm_render::fixtures::{BENCHMARK_SEED, benchmark_score};
    use sonarithm_render::{Graph, GraphConfig, PlanConfig, RenderPlan, realtime};

    use super::*;

    /// Runs the device on this thread for `blocks` blocks, and answers its xruns.
    fn run_blocks(mut device: NullConfig, blocks: u32) -> u64 {
        let plan = RenderPlan::build(
            &benchmark_score(1.0, BENCHMARK_SEED),
            &PlanConfig::new(SampleRate::HZ_48000),
        )
        .unwrap()
        .plan;
        let (_control, processor) = realtime(Graph::new(plan, GraphConfig::new(256)));
        let status = Arc::new(StreamStatus::default());
        let control = NullControl {
            stop: AtomicBool::new(false),
            status: Arc::clone(&status),
        };
        device.replaced = Some((blocks, device.sample_rate));
        let (capture, _captured) = RingBuffer::new(1);
        run(
            Callback::new(processor, Arc::clone(&status)),
            device,
            capture,
            &control,
        );
        status.xruns()
    }

    /// F-332: a render longer than a period misses its deadline whenever the thread wakes. A
    /// shorter one misses it only after a late wake.
    #[test]
    fn f_332_a_miss_is_a_slow_render_only_when_no_wake_was_early_enough() {
        let period = Duration::from_millis(5);
        for (render_ms, late) in [
            (0, Late::Wake),
            (4, Late::Wake),
            (5, Late::Wake),
            (6, Late::Render),
            (50, Late::Render),
        ] {
            assert_eq!(Late::of(Duration::from_millis(render_ms), period), late);
        }
    }

    /// F-332: every xrun of the device is counted once, under one of the two causes, and a
    /// device that stops for 50 ms is counted as a slow render and plays less than real time.
    #[test]
    fn f_332_every_xrun_has_one_cause() {
        static TIMES: NullTimes = NullTimes::new();
        let mut device = NullConfig::new(48_000, 256);
        device.times = Some(&TIMES);
        device.stall = Some((5, Duration::from_millis(50)));
        assert_eq!(TIMES.share_of_real_time(), None);
        let xruns = run_blocks(device, 20);
        assert_eq!(TIMES.late_wakes() + TIMES.slow_renders(), xruns);
        assert!(TIMES.slow_renders() >= 1, "{TIMES}");
        assert!(TIMES.longest_render() >= Duration::from_millis(50));
        // 20 blocks are 107 ms of sound, and the stop is at most one period of them.
        let share = TIMES.share_of_real_time().unwrap();
        assert!(share > 0.0 && share < 0.8, "{TIMES}");
    }

    /// F-332: a device that runs as fast as possible has no deadline, so it counts nothing.
    #[test]
    fn f_332_an_unpaced_device_counts_no_times() {
        static TIMES: NullTimes = NullTimes::new();
        let mut device = NullConfig::new(48_000, 256);
        device.times = Some(&TIMES);
        device.paced = false;
        assert_eq!(run_blocks(device, 20), 0);
        assert_eq!(TIMES.share_of_real_time(), None);
        assert_eq!(TIMES.longest_render(), Duration::ZERO);
    }
}
