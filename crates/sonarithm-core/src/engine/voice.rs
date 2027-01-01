// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Voice providers (05 §3, ADR-0014 amendment 2026-12-07, C04-T04): engines that play the
//! instruments a spec defines in `instruments` (RFC-0004), such as AXONOTE's `SoundFont`
//! voices. Traits only, with no dependency: the render engine drives an
//! [`InstrumentVoices`] without knowing the engine, and an engine implements one without
//! depending on the renderer (02 §3).
//!
//! The life of an instrument:
//!
//! 1. **Compile** ([`VoiceProvider::check`], [`VoiceProvider::check_track`]): no I/O. The
//!    definition is checked and described as [`InstrumentInfo`]; each track that plays it is
//!    checked against the provider's limits, such as its polyphony. Nothing here reaches the
//!    Score, so Score hashes never depend on a provider (ADR-0013).
//! 2. **Prepare** ([`VoiceProvider::prepare`]): on the control thread, from the bytes the
//!    host read (ADR-0012: the host does file I/O, paths are relative). Untrusted input.
//! 3. **Voices** ([`PreparedInstrument::voices`]): allocated off the audio thread when a
//!    render graph is built.
//! 4. **Play** ([`InstrumentVoices`]): on the audio thread. Every method is real-time safe:
//!    no allocation, no lock, no I/O, no panic (AGENTS rule 2).

use std::fmt;
use std::sync::Arc;

use crate::engine::{CompileContext, CompileError, SpecFragment};
use crate::score::ScoreTrack;

/// What a provider learned about one `instruments` entry at compile time: enough to read
/// and identify its file later. The path is relative to the spec, never absolute
/// (ADR-0012).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub struct InstrumentInfo {
    /// The name tracks use, the key in `instruments`.
    pub name: String,
    /// The entry's `kind`, such as `soundfont`.
    pub kind: String,
    /// The file, relative to the spec.
    pub path: String,
    /// The bank (RFC-0004; 0 by default).
    pub bank: u16,
    /// The program (RFC-0004; 0 by default).
    pub program: u16,
}

impl InstrumentInfo {
    /// An entry `name` of `kind` reading `path`, bank and program 0.
    #[must_use]
    pub fn new(name: impl Into<String>, kind: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: kind.into(),
            path: path.into(),
            bank: 0,
            program: 0,
        }
    }

    /// The same entry with `bank` and `program`.
    #[must_use]
    pub fn with_patch(mut self, bank: u16, program: u16) -> Self {
        self.bank = bank;
        self.program = program;
        self
    }
}

/// Why a provider could not prepare an instrument from its bytes.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("instrument `{name}`: {message}")]
#[non_exhaustive]
pub struct PrepareError {
    /// The instrument's name.
    pub name: String,
    /// The diagnostic code that explains it, such as `SNR-ENG-521`.
    pub code: &'static str,
    /// What is wrong, for the user.
    pub message: String,
}

impl PrepareError {
    /// An error for instrument `name`, with `code` and `message`.
    #[must_use]
    pub fn new(name: impl Into<String>, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            code,
            message: message.into(),
        }
    }
}

/// An engine's player for one `instruments` kind, registered with
/// [`Registrar::voice_provider`](crate::engine::Registrar::voice_provider).
pub trait VoiceProvider: Send + Sync {
    /// Checks the `instruments` entry `name` (`definition` is its object) and describes it.
    /// Called once per entry at compile time, with no I/O.
    ///
    /// # Errors
    ///
    /// A [`CompileError`] when the entry cannot be played.
    fn check(
        &self,
        name: &str,
        definition: &SpecFragment,
        cx: &mut CompileContext,
    ) -> Result<InstrumentInfo, CompileError>;

    /// Whether `name` is also one of the engine's built-in presets, so the defined
    /// instrument hides it; the compiler then reports `SNR-COMP-035` (RFC-0004). The
    /// default knows no presets.
    fn is_builtin(&self, _name: &str) -> bool {
        false
    }

    /// Checks one compiled track that plays `info`, such as how many of its notes sound at
    /// once against the provider's polyphony. Reports diagnostics; never changes the Score.
    ///
    /// # Errors
    ///
    /// A [`CompileError`] when the track cannot be played as written.
    fn check_track(
        &self,
        info: &InstrumentInfo,
        track: &ScoreTrack,
        track_index: usize,
        cx: &mut CompileContext,
    ) -> Result<(), CompileError>;

    /// Builds the instrument from its file's bytes, on the control thread.
    ///
    /// # Errors
    ///
    /// A [`PrepareError`] when the bytes are not a file this provider can play, or exceed
    /// its budgets (untrusted input, 12 §6).
    fn prepare(
        &self,
        info: &InstrumentInfo,
        bytes: &[u8],
    ) -> Result<Arc<dyn PreparedInstrument>, PrepareError>;
}

/// An instrument ready to make voices: parsed once, shared by every graph that plays it.
pub trait PreparedInstrument: Send + Sync + fmt::Debug {
    /// The instrument's name.
    fn name(&self) -> &str;

    /// How many notes can sound at once on one track.
    fn polyphony(&self) -> usize;

    /// The player for one track at `sample_rate` frames per second. Allocates everything it
    /// will need: call it off the audio thread.
    fn voices(&self, sample_rate: u32) -> Box<dyn InstrumentVoices>;

    /// Whether a held note goes on sounding until it is released. `false` when it fades out
    /// or ends by itself, so a long glide would fall silent part-way.
    fn holds(&self) -> bool {
        true
    }
}

/// One track's player, driven by the render graph on the audio thread. Notes live in slots
/// `0 .. polyphony`, which the graph assigns; a slot holds one note at a time.
///
/// # Real-time safety
///
/// Every method must be RT-safe: no allocation, no lock, no I/O, no panic, bounded work
/// (06 §12). `allocation-counter` tests check each implementation.
pub trait InstrumentVoices: Send {
    /// Starts a note in `slot` at `frequency` hertz (continuous: not rounded to a key,
    /// SDR-10) with linear `gain` and `pan` in [−1, 1]. A note already in the slot ends
    /// first.
    fn note_on(&mut self, slot: usize, frequency: f64, gain: f32, pan: f32);

    /// Moves the note in `slot` to `frequency` hertz, as a glide does (SDR-10). The note goes
    /// on sounding; an instrument that cannot bend that far may start it again at the new
    /// pitch.
    fn set_frequency(&mut self, slot: usize, frequency: f64);

    /// Moves the note in `slot` to linear `gain` and `pan` in [−1, 1], without a new onset and
    /// without a click: the voices smooth the change. Does nothing for a slot with no note.
    fn set_level(&mut self, slot: usize, gain: f32, pan: f32);

    /// Releases the note in `slot`.
    fn note_off(&mut self, slot: usize);

    /// Adds the next `left.len()` frames into `left` and `right` (equal lengths).
    fn render(&mut self, left: &mut [f32], right: &mut [f32]);

    /// Silences every note at once, as after a seek.
    fn reset(&mut self);
}
