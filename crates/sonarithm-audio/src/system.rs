// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The system's output, as applications should open it (ADR-0016).
//!
//! On Windows it tries three outputs on the same device, all shared with other applications:
//! WASAPI in RAW mode, WASAPI with the device's own processing, then cpal. The first is the
//! only one that leaves the sound as SONARITHM's limiter let it out (F-032). Elsewhere it is
//! cpal alone. On Windows it never opens a device exclusively, which would silence a screen
//! reader. On Linux, ALSA lists some devices directly (`hw:` and `plughw:`), and one of those
//! can shut other programs out.
//!
//! It goes on to the next output only when the device API fails. A device that is not there,
//! or that plays at another rate, is the same for all of them. The next output can be about
//! 12 dB louder (F-032), so it never takes over from a stream that sounds: either nothing has
//! been played yet, or the [`Player`](crate::Player) has rebuilt the stream, paused.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use sonarithm_render::Processor;

#[cfg(test)]
use crate::backend::OutputPath;
use crate::backend::{
    AudioBackend, AudioError, DeviceInfo, Refused, Stream, StreamConfig, StreamStatus,
};
use crate::cpal_backend::CpalBackend;

/// A stream that is lost sooner than this after it opened, on a device that is still there,
/// did not work: that device gets the next output. A proposal (INFER).
const EARLY_LOSS: Duration = Duration::from_secs(2);

/// One way to a device.
pub(crate) trait Output {
    /// What its streams say they are.
    #[cfg(test)]
    fn path(&self) -> OutputPath;
    /// The output devices.
    fn devices(&self) -> Result<Vec<DeviceInfo>, AudioError>;
    /// The identifier of `device`, or of the default one, if it can be used now.
    fn device_id(&self, device: Option<&str>) -> Option<String>;
    /// The rate a stream on `device` will have.
    fn sample_rate(&self, device: Option<&str>) -> Result<u32, AudioError>;
    /// Opens a stream, or gives the processor back if it can.
    fn open(&mut self, config: &StreamConfig, processor: Processor) -> Result<Stream, Refused>;
}

impl Output for CpalBackend {
    #[cfg(test)]
    fn path(&self) -> OutputPath {
        OutputPath::Cpal
    }

    fn devices(&self) -> Result<Vec<DeviceInfo>, AudioError> {
        AudioBackend::devices(self)
    }

    fn device_id(&self, device: Option<&str>) -> Option<String> {
        self.id_of(device)
    }

    fn sample_rate(&self, device: Option<&str>) -> Result<u32, AudioError> {
        AudioBackend::sample_rate(self, device)
    }

    fn open(&mut self, config: &StreamConfig, processor: Processor) -> Result<Stream, Refused> {
        AudioBackend::open(self, config, processor).map_err(|error| Refused {
            error,
            processor: None,
        })
    }
}

/// What the application remembers from one stream to the next: which devices need another
/// output than the first. Give every [`SystemBackend`] of an application the same one. It is
/// not stored, so the next start tries the first output again.
#[derive(Clone, Debug, Default)]
pub struct SystemMemory(Arc<Mutex<Remembered>>);

#[derive(Debug, Default)]
struct Remembered {
    /// The first output to try, by device, where it is not 0. Past the last one, none of them
    /// has worked.
    first: BTreeMap<String, usize>,
    /// The stream opened last.
    last: Option<Opened>,
    /// The device was lost after it had worked, as when its settings are changed in Windows.
    /// More of that can follow at once, so the next stream is not judged by an early loss.
    spare: bool,
}

#[derive(Debug)]
struct Opened {
    device: String,
    /// Whether it was opened as the default device.
    default: bool,
    output: usize,
    rate: u32,
    at: Instant,
    spared: bool,
    status: Arc<StreamStatus>,
}

impl SystemMemory {
    fn lock(&self) -> MutexGuard<'_, Remembered> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The system's output devices, through the best output that works.
pub struct SystemBackend {
    /// In the order they are tried.
    outputs: Vec<Box<dyn Output>>,
    memory: SystemMemory,
    /// The device, and its output that would have opened if the plan had had its rate: where the
    /// next try on that device starts.
    again: Option<(String, usize)>,
}

impl SystemBackend {
    /// The system's devices, with what `memory` knows of them.
    #[must_use]
    pub fn new(memory: SystemMemory) -> Self {
        let outputs: Vec<Box<dyn Output>> = vec![
            #[cfg(windows)]
            Box::new(crate::wasapi_backend::SharedOutput { raw: true }),
            #[cfg(windows)]
            Box::new(crate::wasapi_backend::SharedOutput { raw: false }),
            Box::new(CpalBackend::new()),
        ];
        Self::over(outputs, memory)
    }

    fn over(outputs: Vec<Box<dyn Output>>, memory: SystemMemory) -> Self {
        Self {
            outputs,
            memory,
            again: None,
        }
    }

    /// The identifier of `device`, or of the default one.
    fn id(&self, device: Option<&str>) -> Option<String> {
        self.outputs.first()?.device_id(device)
    }

    /// The same, where another output could be tried, so that it matters.
    fn id_of_several(&self, device: Option<&str>) -> Option<String> {
        (self.outputs.len() > 1).then(|| self.id(device)).flatten()
    }

    /// Whether `last` was lost although nothing happened to its device: it is there, it has
    /// its rate, and it is still the default one if it was opened as that.
    fn by_itself(&self, last: &Opened) -> bool {
        let there = |device| self.id(device).as_ref() == Some(&last.device);
        let rate = self
            .outputs
            .get(last.output)
            .and_then(|output| output.sample_rate(Some(&last.device)).ok());
        !last.status.replaced()
            && there(Some(&last.device))
            && (!last.default || there(None))
            && rate == Some(last.rate)
    }

    /// The first output to try on `device`. If the last stream was lost at once, its device
    /// has moved on to the next one.
    ///
    /// # Errors
    ///
    /// Once, when that was the last output: nothing is gained by opening it again and again.
    fn first(&self, device: Option<&str>) -> Result<usize, AudioError> {
        let mut memory = self.memory.lock();
        if let Some(last) = memory.last.take_if(|last| last.status.device_lost()) {
            let lived = last
                .status
                .lost_at()
                .map(|lost| lost.saturating_duration_since(last.at));
            let early = lived.is_some_and(|lived| lived < EARLY_LOSS);
            let by_itself = self.by_itself(&last);
            memory.spare = by_itself && !early;
            if by_itself && early && !last.spared {
                memory.first.insert(last.device, last.output + 1);
            }
        }
        if memory.first.is_empty() {
            return Ok(0);
        }
        let Some(first) = self.id(device).and_then(|id| memory.first.get_mut(&id)) else {
            return Ok(0);
        };
        if *first >= self.outputs.len() {
            *first = self.outputs.len().saturating_sub(1);
            return Err(AudioError::Backend(
                "it stopped as soon as it was opened".to_owned(),
            ));
        }
        Ok(*first)
    }

    /// Keeps what is needed to judge an early loss of `stream`.
    fn remember(&self, output: usize, default: bool, stream: &Stream) {
        let mut memory = self.memory.lock();
        let spared = std::mem::take(&mut memory.spare);
        memory.last = stream.device_id().map(|device| Opened {
            device: device.to_owned(),
            default,
            output,
            rate: stream.sample_rate(),
            at: Instant::now(),
            spared,
            status: Arc::clone(&stream.status),
        });
    }

    /// Where to start on `device`.
    fn start(&self, device: Option<&str>) -> Result<usize, AudioError> {
        match &self.again {
            Some((id, output)) if self.id_of_several(device).as_ref() == Some(id) => Ok(*output),
            _ => self.first(device),
        }
    }
}

impl AudioBackend for SystemBackend {
    fn name(&self) -> &'static str {
        "system"
    }

    fn devices(&self) -> Result<Vec<DeviceInfo>, AudioError> {
        first_that_works(&self.outputs, 0, |output| output.devices())
    }

    fn sample_rate(&self, device: Option<&str>) -> Result<u32, AudioError> {
        let first = self.start(device)?;
        first_that_works(&self.outputs, first, |output| output.sample_rate(device))
    }

    fn open(
        &mut self,
        config: &StreamConfig,
        mut processor: Processor,
    ) -> Result<Stream, AudioError> {
        let device = config.device.as_deref();
        let mut index = self.start(device)?;
        let mut id = self.id_of_several(device);
        self.again = None;
        let mut moved = false;
        let mut error = AudioError::NoDevice;
        while let Some(output) = self.outputs.get_mut(index) {
            let refused = match output.open(config, processor) {
                Ok(stream) => {
                    self.remember(index, device.is_none(), &stream);
                    return Ok(stream);
                }
                Err(refused) => refused,
            };
            if matches!(refused.error, AudioError::SampleRate { .. }) {
                self.again = id.map(|id| (id, index));
                return Err(refused.error);
            }
            match (refused.error, refused.processor) {
                (failed @ AudioError::Backend(_), Some(unplayed)) => {
                    error = failed;
                    processor = *unplayed;
                }
                (failed, _) => return Err(failed),
            }
            index += 1;
            // Another device is the default now: the failure says nothing about that one.
            let now = self.id_of_several(device);
            if now != id && !moved {
                moved = true;
                id = now;
                index = self.first(device)?;
            }
        }
        Err(error)
    }
}

/// The answer of the first output, from `first` on, whose device API does not fail; else the
/// failure of the last.
fn first_that_works<T>(
    outputs: &[Box<dyn Output>],
    first: usize,
    ask: impl Fn(&dyn Output) -> Result<T, AudioError>,
) -> Result<T, AudioError> {
    let mut error = AudioError::NoDevice;
    for output in outputs.iter().skip(first) {
        match ask(output.as_ref()) {
            Err(failed @ AudioError::Backend(_)) => error = failed,
            answer => return answer,
        }
    }
    Err(error)
}

#[cfg(test)]
mod tests;
