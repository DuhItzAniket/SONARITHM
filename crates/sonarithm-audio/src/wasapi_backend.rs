// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The Windows WASAPI backend (ADR-0016), on the `wasapi` crate.
//!
//! - **Shared mode with the RAW stream option by default.** RAW bypasses the OEM enhancement
//!   APOs, which on the development laptop add about 38 ms and +20.6 dB after SONARITHM's
//!   limiter (F-032). When the device refuses RAW, at any step of opening, [`WasapiBackend`]
//!   opens it again with its default processing and [`WasapiStreamInfo::raw`] says so.
//!   [`SystemBackend`](crate::SystemBackend) goes on to cpal after that.
//! - **Exclusive mode as an opt-in low-latency setting.** It takes the device away from
//!   every other application, so a screen reader speaking on the same device goes silent
//!   (ADR-0016). Callers must say so before enabling it.
//!
//! The device thread runs event-driven at the real-time priority Windows gives to audio. Underruns are detected from
//! the device clock: when the device has played every frame written so far, it ran dry.
//! When the thread is not woken for a second, it asks whether the device is still there.
//! When the default output device changes, a stream opened on the default device reports
//! itself lost, so the [`Player`](crate::Player) rebuilds it on the new default and pauses
//! (sound-design §12 HS-05). The default device for calls alone does not matter.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use sonarithm_render::Processor;
use wasapi::{
    AudioClientProperties, DeviceEnumerator, DeviceEventCallbacks, DeviceEventRegistration,
    DeviceState, Direction, Role, SampleType, StreamMode, StreamOption, WaveFormat,
};

use crate::backend::{
    AudioBackend, AudioError, DeviceInfo, OutputPath, Refused, Stream, StreamConfig, StreamStatus,
};
use crate::callback::{Callback, MAX_CHUNK};
use crate::system::Output;

/// How long the device thread waits for the device to wake it before it asks whether the
/// device is still there.
const QUIET_MS: u32 = 1_000;

/// How the WASAPI stream shares the device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum WasapiMode {
    /// Shared with other applications, RAW processing (ADR-0016 default).
    #[default]
    SharedRaw,
    /// Shared, with the device's default processing (enhancements on).
    Shared,
    /// Exclusive: lowest latency, but silences every other application on the device,
    /// including a screen reader's speech (ADR-0016). Opt-in only.
    Exclusive,
}

impl WasapiMode {
    /// The mode to try when the device API refuses this one.
    fn next(self) -> Option<Self> {
        (self == Self::SharedRaw).then_some(Self::Shared)
    }

    fn output(self) -> OutputPath {
        match self {
            Self::SharedRaw => OutputPath::Raw,
            Self::Shared => OutputPath::Normal,
            Self::Exclusive => OutputPath::Exclusive,
        }
    }
}

/// What a WASAPI stream ended up with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct WasapiStreamInfo {
    /// The mode asked for.
    pub mode: WasapiMode,
    /// Whether the RAW option is in effect.
    pub raw: bool,
    /// The device buffer in frames.
    pub buffer_frames: u32,
    /// The device period in 100 ns units (default for shared, minimum for exclusive).
    pub period_hns: i64,
}

/// The WASAPI backend.
#[derive(Debug, Default)]
pub struct WasapiBackend {
    mode: WasapiMode,
    last: Option<WasapiStreamInfo>,
}

impl WasapiBackend {
    /// A backend opening streams in `mode`.
    #[must_use]
    pub fn new(mode: WasapiMode) -> Self {
        Self { mode, last: None }
    }

    /// Details of the last stream opened.
    #[must_use]
    pub fn last_stream(&self) -> Option<WasapiStreamInfo> {
        self.last
    }
}

fn backend(error: impl std::fmt::Display) -> AudioError {
    AudioError::Backend(error.to_string())
}

fn device(enumerator: &DeviceEnumerator, id: Option<&str>) -> Result<wasapi::Device, AudioError> {
    match id {
        None => enumerator
            .get_default_device(&Direction::Render)
            .map_err(|_| AudioError::NoDevice),
        // Windows still knows a device that is unplugged or switched off.
        Some(id) => enumerator
            .get_device(id)
            .ok()
            .filter(|device| usable(device.get_state().ok()))
            .ok_or(AudioError::DeviceNotFound),
    }
}

/// Whether a device in `state` can play.
fn usable(state: Option<DeviceState>) -> bool {
    state == Some(DeviceState::Active)
}

/// The device's client, with the RAW option set for that mode.
fn client(device: &wasapi::Device, mode: WasapiMode) -> Result<wasapi::AudioClient, AudioError> {
    let client = device.get_iaudioclient().map_err(backend)?;
    if mode == WasapiMode::SharedRaw {
        let properties = AudioClientProperties::new().set_option(StreamOption::Raw);
        client.set_properties(properties).map_err(backend)?;
    }
    Ok(client)
}

/// The rate of the device's mix format in `mode`.
fn rate_in(mode: WasapiMode, device_id: Option<&str>) -> Result<u32, AudioError> {
    com();
    let enumerator = DeviceEnumerator::new().map_err(backend)?;
    let client = client(&device(&enumerator, device_id)?, mode)?;
    Ok(client.get_mixformat().map_err(backend)?.get_samplespersec())
}

/// COM must be initialized on every thread that calls WASAPI. Repeated calls are harmless.
fn com() {
    let _ = wasapi::initialize_mta();
}

impl AudioBackend for WasapiBackend {
    fn name(&self) -> &'static str {
        "wasapi"
    }

    fn devices(&self) -> Result<Vec<DeviceInfo>, AudioError> {
        com();
        let enumerator = DeviceEnumerator::new().map_err(backend)?;
        let default = enumerator
            .get_default_device(&Direction::Render)
            .and_then(|d| d.get_id())
            .ok();
        let collection = enumerator
            .get_device_collection(&Direction::Render)
            .map_err(backend)?;
        let count = collection.get_nbr_devices().map_err(backend)?;
        let mut devices = Vec::new();
        for index in 0..count {
            let Ok(device) = collection.get_device_at_index(index) else {
                continue;
            };
            let Ok(id) = device.get_id() else { continue };
            let format = device
                .get_iaudioclient()
                .and_then(|c| c.get_mixformat())
                .ok();
            devices.push(DeviceInfo {
                is_default: default.as_deref() == Some(id.as_str()),
                name: device.get_friendlyname().unwrap_or_else(|_| id.clone()),
                sample_rate: format.as_ref().map(WaveFormat::get_samplespersec),
                channels: format.as_ref().map(WaveFormat::get_nchannels),
                id,
            });
        }
        Ok(devices)
    }

    fn sample_rate(&self, device_id: Option<&str>) -> Result<u32, AudioError> {
        match (rate_in(self.mode, device_id), self.mode.next()) {
            (Err(AudioError::Backend(_)), Some(next)) => rate_in(next, device_id),
            (rate, _) => rate,
        }
    }

    fn open(&mut self, config: &StreamConfig, processor: Processor) -> Result<Stream, AudioError> {
        let opened = match (open_in(self.mode, config, processor), self.mode.next()) {
            (
                Err(Refused {
                    error: AudioError::Backend(_),
                    processor: Some(processor),
                }),
                Some(next),
            ) => open_in(next, config, *processor),
            (opened, _) => opened,
        };
        let (stream, info) = opened.map_err(|refused| refused.error)?;
        self.last = Some(WasapiStreamInfo {
            mode: self.mode,
            ..info
        });
        Ok(stream)
    }
}

/// One shared mode of WASAPI and no other: what [`SystemBackend`](crate::SystemBackend) goes
/// through. It cannot be exclusive.
pub(crate) struct SharedOutput {
    pub(crate) raw: bool,
}

impl SharedOutput {
    fn mode(&self) -> WasapiMode {
        if self.raw {
            WasapiMode::SharedRaw
        } else {
            WasapiMode::Shared
        }
    }
}

impl Output for SharedOutput {
    #[cfg(test)]
    fn path(&self) -> OutputPath {
        self.mode().output()
    }

    fn devices(&self) -> Result<Vec<DeviceInfo>, AudioError> {
        WasapiBackend::new(self.mode()).devices()
    }

    fn device_id(&self, device_id: Option<&str>) -> Option<String> {
        com();
        let enumerator = DeviceEnumerator::new().ok()?;
        device(&enumerator, device_id).ok()?.get_id().ok()
    }

    fn sample_rate(&self, device_id: Option<&str>) -> Result<u32, AudioError> {
        rate_in(self.mode(), device_id)
    }

    fn open(&mut self, config: &StreamConfig, processor: Processor) -> Result<Stream, Refused> {
        open_in(self.mode(), config, processor).map(|(stream, _)| stream)
    }
}

/// Opens a stream in `mode`, or gives the processor back.
fn open_in(
    mode: WasapiMode,
    config: &StreamConfig,
    processor: Processor,
) -> Result<(Stream, WasapiStreamInfo), Refused> {
    com();
    let wanted = Wanted::new(mode, config, processor.sample_rate().get());
    let rate = wanted.rate;
    let status = Arc::new(StreamStatus::default());
    let stop = Arc::new(AtomicBool::new(false));
    let callback = Callback::new(processor, Arc::clone(&status));
    let (ready_tx, ready) = mpsc::channel();
    let (thread_status, thread_stop) = (Arc::clone(&status), Arc::clone(&stop));
    let kept = |error| Refused {
        error,
        processor: None,
    };
    let thread = std::thread::Builder::new()
        .name("sonarithm-wasapi".to_owned())
        .spawn(move || {
            let refuse = |error, callback: Callback| {
                let refused = Refused::unplayed(error, callback.into_processor());
                let _ = ready_tx.send(Err(refused));
            };
            let device = match prepare(&wanted) {
                Ok(device) => device,
                Err(error) => return refuse(error, callback),
            };
            // Whatever can take a while comes before the start, or the device runs dry.
            // Real-time priority: cpal does the same through its `realtime` feature. Failure
            // only costs robustness, so it is not an error.
            let _priority = audio_thread_priority::promote_current_thread_to_real_time(
                device.info.buffer_frames,
                device.rate,
            );
            let feed = Feed::new(&device);
            let opened = (
                device.info,
                device.id.clone(),
                device.name.clone(),
                device.channels,
            );
            if let Err(error) = device.start() {
                return refuse(error, callback);
            }
            let _ = ready_tx.send(Ok(opened));
            let mut playing = Playing {
                device: &device,
                callback,
                status: &thread_status,
                feed,
            };
            serve(&mut playing, &thread_status, &thread_stop);
            let _ = device.client.stop_stream();
        })
        .map_err(|error| kept(backend(error)))?;
    let (info, id, name, channels) = ready
        .recv()
        .map_err(|_| kept(AudioError::Backend("the WASAPI thread ended".to_owned())))??;
    let notifications = config
        .device
        .is_none()
        .then(|| follow_default(&status, &id))
        .flatten();
    let stream = Stream {
        status,
        buffer_frames: Some(info.buffer_frames),
        device: name,
        sample_rate: rate,
        channels,
        device_id: Some(id),
        output: mode.output(),
        _keep: Box::new(WasapiStream {
            stop,
            thread: Some(thread),
            _notifications: notifications,
        }),
    };
    Ok((stream, info))
}

/// Makes a stream on the default device follow the default: when it is no longer `opened`,
/// the stream reports itself lost, so that the player rebuilds it on the new default (06 §11).
fn follow_default(status: &Arc<StreamStatus>, opened: &str) -> Option<DeviceEventRegistration> {
    let enumerator = DeviceEnumerator::new().ok()?;
    let (told, id) = (Arc::clone(status), opened.to_owned());
    let mut callbacks = DeviceEventCallbacks::new();
    callbacks.set_default_device_callback(move |direction, role, default| {
        new_default(&told, &id, direction, role, default.as_deref());
    });
    let registration = enumerator.register_notification_callback(callbacks).ok();
    // It may have changed after the stream opened and before Windows was asked to tell.
    let default = enumerator
        .get_default_device(&Direction::Render)
        .and_then(|device| device.get_id());
    if let Ok(default) = default {
        new_default(
            status,
            opened,
            Direction::Render,
            Role::Console,
            Some(&default),
        );
    }
    registration
}

/// Windows names a new default device. A stream on `opened` moves there if it is the default
/// output for sound in general: the default for calls, or for recording, does not matter.
/// Neither does a change that led to the device already open, such as one that the player has
/// just followed. `None` when there is no default any more.
fn new_default(
    status: &StreamStatus,
    opened: &str,
    direction: Direction,
    role: Role,
    default: Option<&str>,
) {
    if direction == Direction::Render && role == Role::Console && default != Some(opened) {
        status.lose_to_another_default();
    }
}

/// Stops the device thread when the stream is dropped.
struct WasapiStream {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    _notifications: Option<DeviceEventRegistration>,
}

impl Drop for WasapiStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// How samples are stored in the device buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Encoding {
    F32,
    /// 32-bit container, left-justified (24 or 32 valid bits).
    I32,
    /// Packed 24-bit.
    I24,
    I16,
}

/// What to open.
struct Wanted {
    device: Option<String>,
    mode: WasapiMode,
    rate: u32,
    buffer_frames: Option<u32>,
}

impl Wanted {
    fn new(mode: WasapiMode, config: &StreamConfig, rate: u32) -> Self {
        Self {
            device: config.device.clone(),
            mode,
            rate,
            buffer_frames: config.buffer_frames,
        }
    }

    /// How to open it in shared mode, on a device with this period.
    fn shared(&self, period_hns: i64) -> StreamMode {
        StreamMode::EventsShared {
            autoconvert: false,
            buffer_duration_hns: buffer_hns(self.buffer_frames, self.rate, period_hns),
        }
    }
}

/// A device ready to start.
struct Prepared {
    client: wasapi::AudioClient,
    render: wasapi::AudioRenderClient,
    clock: wasapi::AudioClock,
    event: wasapi::Handle,
    info: WasapiStreamInfo,
    id: String,
    name: String,
    channels: u16,
    encoding: Encoding,
    block_align: usize,
    rate: u32,
}

fn encoding_of(format: &WaveFormat) -> Option<Encoding> {
    match (format.get_subformat().ok()?, format.get_bitspersample()) {
        (SampleType::Float, 32) => Some(Encoding::F32),
        (SampleType::Int, 32) => Some(Encoding::I32),
        (SampleType::Int, 24) => Some(Encoding::I24),
        (SampleType::Int, 16) => Some(Encoding::I16),
        _ => None,
    }
}

/// The buffer to ask for in 100 ns units: at least one device period. Drivers may give another
/// (F-030).
fn buffer_hns(frames: Option<u32>, rate: u32, period_hns: i64) -> i64 {
    let wanted = u64::from(frames.unwrap_or(0)) * 10_000_000 / u64::from(rate.max(1));
    i64::try_from(wanted).unwrap_or(i64::MAX).max(period_hns)
}

/// Opens the device in one mode, on the device thread.
fn prepare(wanted: &Wanted) -> Result<Prepared, AudioError> {
    com();
    let &Wanted { mode, rate, .. } = wanted;
    let enumerator = DeviceEnumerator::new().map_err(backend)?;
    let device = device(&enumerator, wanted.device.as_deref())?;
    let id = device.get_id().map_err(backend)?;
    let name = device
        .get_friendlyname()
        .unwrap_or_else(|_| "WASAPI device".to_owned());
    let mut client = client(&device, mode)?;
    let (default_period, min_period) = client.get_device_period().map_err(backend)?;
    let (format, stream_mode, period_hns) = if mode == WasapiMode::Exclusive {
        let format = exclusive_format(&client, rate)?;
        let period = client
            .calculate_aligned_period_near(min_period, Some(128), &format)
            .unwrap_or(min_period);
        (
            format,
            StreamMode::EventsExclusive { period_hns: period },
            period,
        )
    } else {
        let format = client.get_mixformat().map_err(backend)?;
        (format, wanted.shared(default_period), default_period)
    };
    if format.get_samplespersec() != rate {
        return Err(AudioError::SampleRate {
            plan_rate: sonarithm_core::SampleRate::new(rate)
                .unwrap_or(sonarithm_core::SampleRate::HZ_48000),
            device_rate: format.get_samplespersec(),
        });
    }
    let encoding = encoding_of(&format).ok_or_else(|| {
        AudioError::Backend("the device's sample format is not supported".to_owned())
    })?;
    client
        .initialize_client(&format, &Direction::Render, &stream_mode)
        .map_err(backend)?;
    let event = client.set_get_eventhandle().map_err(backend)?;
    let render = client.get_audiorenderclient().map_err(backend)?;
    let clock = client.get_audioclock().map_err(backend)?;
    let buffer_frames = client.get_buffer_size().map_err(backend)?;
    Ok(Prepared {
        client,
        render,
        clock,
        event,
        info: WasapiStreamInfo {
            mode,
            raw: mode == WasapiMode::SharedRaw,
            buffer_frames,
            period_hns,
        },
        id,
        name,
        channels: format.get_nchannels(),
        encoding,
        block_align: format.get_blockalign() as usize,
        rate,
    })
}

impl Prepared {
    /// Starts the device with a buffer of silence: WASAPI wants it filled before the start
    /// ("Rendering a Stream"), and the processor has not played yet if this fails.
    fn start(&self) -> Result<(), AudioError> {
        let frames = self.info.buffer_frames as usize;
        // Zeros are silence in every encoding.
        let silence = vec![0_u8; frames * self.block_align];
        self.render
            .write_to_device(frames, &silence, None)
            .map_err(backend)?;
        self.client.start_stream().map_err(backend)
    }
}

/// The first exclusive format the device accepts at `rate`, in order of preference.
fn exclusive_format(client: &wasapi::AudioClient, rate: u32) -> Result<WaveFormat, AudioError> {
    let candidates = [
        (32, 32, SampleType::Float),
        (32, 24, SampleType::Int),
        (24, 24, SampleType::Int),
        (16, 16, SampleType::Int),
    ];
    candidates
        .iter()
        .find_map(|(store, valid, kind)| {
            let format = WaveFormat::new(*store, *valid, kind, rate as usize, 2, None);
            client.is_supported_exclusive_with_quirks(&format).ok()
        })
        .ok_or_else(|| AudioError::Backend("no exclusive-mode format at this rate".to_owned()))
}

/// What the device loop does with a device.
trait Serve {
    /// Waits until the device wants more, or for [`QUIET_MS`]; whether it does.
    fn wait(&mut self) -> bool;
    /// Gives it more; whether that worked.
    fn feed(&mut self) -> bool;
    /// Whether the device still answers.
    fn answers(&mut self) -> bool;
}

/// Serves the device until `stop`. Any error, such as that of a device that is gone, ends it
/// and flags the stream lost, so that the control thread rebuilds it. Windows need not wake
/// the thread for a device that is gone, so a quiet one is asked. After a sleep of the
/// computer a device that is still there goes on.
fn serve(device: &mut impl Serve, status: &StreamStatus, stop: &AtomicBool) {
    while !stop.load(Ordering::Acquire) {
        let (well, quiet) = if device.wait() {
            (device.feed(), Duration::ZERO)
        } else {
            (device.answers(), Duration::from_millis(QUIET_MS.into()))
        };
        if !well {
            status.lose_device_after(quiet);
            return;
        }
    }
}

/// A device that plays.
struct Playing<'a> {
    device: &'a Prepared,
    callback: Callback,
    status: &'a StreamStatus,
    feed: Feed,
}

impl Serve for Playing<'_> {
    fn wait(&mut self) -> bool {
        self.device.event.wait_for_event(QUIET_MS).is_ok()
    }

    fn feed(&mut self) -> bool {
        self.feed
            .service(self.device, &mut self.callback, self.status)
            .is_ok()
    }

    fn answers(&mut self) -> bool {
        self.device.client.get_current_padding().is_ok()
    }
}

/// The device-side buffers and counters of the loop.
struct Feed {
    samples: Vec<f32>,
    bytes: Vec<u8>,
    channels: usize,
    capacity: usize,
    frequency: u64,
    written: u64,
    underrun_at: u64,
}

impl Feed {
    fn new(device: &Prepared) -> Self {
        let channels = usize::from(device.channels);
        let capacity = device.info.buffer_frames as usize;
        let frames = capacity.max(MAX_CHUNK);
        Self {
            samples: vec![0.0; frames * channels],
            bytes: vec![0; frames * device.block_align],
            channels,
            capacity,
            frequency: device.clock.get_frequency().unwrap_or(1).max(1),
            // The silence it starts with.
            written: u64::from(device.info.buffer_frames),
            underrun_at: u64::MAX,
        }
    }

    /// Renders and writes as many frames as the device has room for.
    fn service(
        &mut self,
        device: &Prepared,
        callback: &mut Callback,
        status: &StreamStatus,
    ) -> Result<(), wasapi::WasapiError> {
        let available = device.client.get_available_space_in_frames()?;
        let (position, qpc) = device.clock.get_position()?;
        // Frames the device has played, from its clock.
        let played = u64::try_from(
            u128::from(position) * u128::from(device.rate) / u128::from(self.frequency),
        )
        .unwrap_or(u64::MAX);
        // An underrun: the device has played everything written (exclusive), or the shared
        // buffer is empty when the engine asks for more.
        let dry = if device.info.mode == WasapiMode::Exclusive {
            played >= self.written
        } else {
            available >= device.info.buffer_frames
        };
        if dry && self.underrun_at != self.written {
            status.xrun();
            self.underrun_at = self.written;
        }
        let frames = (available as usize).min(self.capacity);
        if frames == 0 {
            return Ok(());
        }
        // Frames queued ahead of the device: in shared mode the buffer's padding; in exclusive
        // mode the device clock, because some drivers (HW-01's Realtek) signal several events
        // per hardware period and take more than one buffer (F-051).
        let queued = if device.info.mode == WasapiMode::Exclusive {
            self.written.saturating_sub(played)
        } else {
            u64::from(device.info.buffer_frames.saturating_sub(available))
        };
        let now = Duration::from_nanos(qpc.saturating_mul(100));
        let ahead = queued.saturating_mul(1_000_000_000) / u64::from(device.rate.max(1));
        let heard = now + Duration::from_nanos(ahead);
        let (Some(out), Some(raw)) = (
            self.samples.get_mut(..frames * self.channels),
            self.bytes.get_mut(..frames * device.block_align),
        ) else {
            return Ok(());
        };
        callback.fill(out, self.channels, Some(now), Some(heard));
        encode(out, raw, device.encoding);
        device.render.write_to_device(frames, raw, None)?;
        self.written += frames as u64;
        Ok(())
    }
}

/// Writes f32 samples into the device's encoding, little-endian, clamped.
fn encode(samples: &[f32], bytes: &mut [u8], encoding: Encoding) {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "samples are clamped to [−1, 1] before scaling"
    )]
    match encoding {
        Encoding::F32 => {
            for (s, b) in samples.iter().zip(bytes.as_chunks_mut::<4>().0) {
                b.copy_from_slice(&s.to_le_bytes());
            }
        }
        Encoding::I32 => {
            for (s, b) in samples.iter().zip(bytes.as_chunks_mut::<4>().0) {
                let v = (f64::from(s.clamp(-1.0, 1.0)) * 2_147_483_647.0) as i32;
                b.copy_from_slice(&v.to_le_bytes());
            }
        }
        Encoding::I24 => {
            for (s, b) in samples.iter().zip(bytes.as_chunks_mut::<3>().0) {
                let v = (f64::from(s.clamp(-1.0, 1.0)) * 8_388_607.0) as i32;
                if let Some(low) = v.to_le_bytes().get(..3) {
                    b.copy_from_slice(low);
                }
            }
        }
        Encoding::I16 => {
            for (s, b) in samples.iter().zip(bytes.as_chunks_mut::<2>().0) {
                let v = (s.clamp(-1.0, 1.0) * 32_767.0) as i16;
                b.copy_from_slice(&v.to_le_bytes());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device that says what it does: `w`akes and is fed, is `q`uiet and answers, or is
    /// `g`one without a word.
    struct Told {
        says: std::vec::IntoIter<char>,
        now: char,
        fed: usize,
        stop: Arc<AtomicBool>,
    }

    impl Serve for Told {
        fn wait(&mut self) -> bool {
            self.now = self.says.next().unwrap_or_else(|| {
                self.stop.store(true, Ordering::Release);
                'q'
            });
            self.now == 'w' || self.now == 'e'
        }

        fn feed(&mut self) -> bool {
            self.fed += 1;
            self.now == 'w'
        }

        fn answers(&mut self) -> bool {
            self.now == 'q'
        }
    }

    /// 06 §11: Windows need not wake the thread of a device that is gone, and a computer that
    /// slept is no loss.
    #[test]
    fn a_quiet_device_is_lost_only_when_it_does_not_answer() {
        for (says, fed, lost) in [
            ("www", 3, false),
            ("wqqqw", 2, false),
            ("wqg", 1, true),
            // An error when it is fed.
            ("wew", 2, true),
        ] {
            let stop = Arc::new(AtomicBool::new(false));
            let mut device = Told {
                says: says.chars().collect::<Vec<_>>().into_iter(),
                now: 'q',
                fed: 0,
                stop: Arc::clone(&stop),
            };
            let status = StreamStatus::default();
            serve(&mut device, &status, &stop);
            assert_eq!((device.fed, status.device_lost()), (fed, lost), "{says}");
            // What it was silent for does not count as time that it worked.
            let quiet = status.lost_at().map_or(Duration::ZERO, |at| at.elapsed());
            assert_eq!(quiet >= Duration::from_secs(1), says == "wqg", "{says}");
        }
    }

    /// HS-05: only a new default output for sound in general moves the stream, and not when the
    /// stream is already there.
    #[test]
    fn only_another_default_output_moves_the_stream() {
        use Direction::{Capture, Render};
        use Role::{Communications, Console, Multimedia};
        for (direction, role, default, moves) in [
            (Render, Console, Some("headset"), true),
            (Render, Console, None, true),
            (Render, Console, Some("speakers"), false),
            (Render, Communications, Some("headset"), false),
            (Render, Multimedia, Some("headset"), false),
            (Capture, Console, Some("microphone"), false),
        ] {
            let status = StreamStatus::default();
            new_default(&status, "speakers", direction, role, default);
            let told = (status.device_lost(), status.replaced());
            assert_eq!(told, (moves, moves), "{direction:?} {role:?} {default:?}");
            assert!(!status.take_device_changed(), "one message, not two");
        }
    }

    /// Windows still knows a device that is unplugged, and it must not count as there.
    #[test]
    fn only_an_active_device_can_play() {
        assert!(usable(Some(DeviceState::Active)));
        for state in [
            Some(DeviceState::Disabled),
            Some(DeviceState::NotPresent),
            Some(DeviceState::Unplugged),
            None,
        ] {
            assert!(!usable(state), "{state:?}");
        }
        assert_eq!(
            SharedOutput { raw: true }.device_id(Some("none such")),
            None
        );
    }

    /// ADR-0016: an open that fails gives the sound back, so that the next output can play it.
    /// It opens no device: there is none of that name.
    #[test]
    fn a_failed_open_gives_the_processor_back() {
        use sonarithm_render::fixtures::{BENCHMARK_SEED, benchmark_score};
        use sonarithm_render::{Graph, GraphConfig, PlanConfig, RenderPlan, realtime};
        let config = StreamConfig::default().on_device("none such");
        for mode in [WasapiMode::SharedRaw, WasapiMode::Shared] {
            let score = benchmark_score(1.0, BENCHMARK_SEED);
            let plan = PlanConfig::new(sonarithm_core::SampleRate::HZ_48000);
            let plan = RenderPlan::build(&score, &plan).unwrap().plan;
            let (_control, processor) = realtime(Graph::new(plan, GraphConfig::new(256)));
            let refused = open_in(mode, &config, processor).err().unwrap();
            let processor = refused.processor.unwrap();
            assert_eq!(processor.sample_rate().get(), 48_000, "{mode:?}");
        }
    }

    /// ADR-0016: RAW, then the device's own processing; exclusive mode only when asked for.
    #[test]
    fn only_raw_has_another_mode_after_it() {
        assert_eq!(WasapiMode::default(), WasapiMode::SharedRaw);
        assert_eq!(WasapiMode::SharedRaw.next(), Some(WasapiMode::Shared));
        assert_eq!(WasapiMode::Shared.next(), None);
        assert_eq!(WasapiMode::Exclusive.next(), None);
        assert_eq!(SharedOutput { raw: true }.mode(), WasapiMode::SharedRaw);
        assert_eq!(SharedOutput { raw: false }.mode(), WasapiMode::Shared);
    }

    #[test]
    fn a_buffer_is_at_least_one_period() {
        // From the setting to what Windows is asked for.
        let config = StreamConfig::default().with_buffer(960);
        let wanted = Wanted::new(WasapiMode::SharedRaw, &config, 48_000);
        assert!(matches!(
            wanted.shared(100_000),
            StreamMode::EventsShared {
                autoconvert: false,
                buffer_duration_hns: 200_000
            }
        ));
        assert_eq!(buffer_hns(None, 48_000, 100_000), 100_000);
        assert_eq!(buffer_hns(Some(256), 48_000, 100_000), 100_000);
        assert_eq!(buffer_hns(Some(960), 48_000, 100_000), 200_000);
        assert_eq!(
            buffer_hns(Some(u32::MAX), 0, 100_000),
            42_949_672_950_000_000
        );
    }

    #[test]
    fn samples_encode_little_endian_and_clamped() {
        let samples = [0.5_f32, -2.0];
        let mut bytes = [0_u8; 8];
        encode(&samples, &mut bytes, Encoding::F32);
        assert_eq!(&bytes[..4], &0.5_f32.to_le_bytes());
        let mut bytes = [0_u8; 4];
        encode(&samples, &mut bytes, Encoding::I16);
        assert_eq!(bytes, [0xff, 0x3f, 0x01, 0x80]);
        let mut bytes = [0_u8; 6];
        encode(&samples, &mut bytes, Encoding::I24);
        assert_eq!(bytes, [0xff, 0xff, 0x3f, 0x01, 0x00, 0x80]);
    }
}
