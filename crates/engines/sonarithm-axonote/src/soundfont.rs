// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `SoundFont` playback (C04-T04, RFC-0004 §3): the voice provider for the spec's
//! `instruments` entries of kind `soundfont`, through rustysynth.
//!
//! - **Compile** ([`SoundFontProvider`]'s `check` and `check_track`): no I/O. An entry
//!   becomes an [`InstrumentInfo`] (validation already warns about an absolute `path`,
//!   RFC-0004 §10, so it is not repeated here). A track that plays it may have at most
//!   [`POLYPHONY`] notes and glides sounding at once (`SNR-ENG-520`). Nothing here reaches
//!   the Score, so Score hashes never depend on a `SoundFont` (ADR-0013).
//! - **Prepare** (`prepare`): the bytes the host read are untrusted input (12 §6). They pass
//!   a structure check (the private `scan` module) under the [`Budgets`] before
//!   rustysynth parses them (`SNR-ENG-521`, `SNR-ENG-522`), and the bank and program must
//!   name a preset of the file (`SNR-ENG-524`), because rustysynth would otherwise fall
//!   back silently to another one. How far the preset can bend safely, and whether a held
//!   note goes on sounding, are found here too.
//! - **Play** ([`SoundFontVoices`]): one rustysynth synthesizer per track, every note on a
//!   MIDI channel of its own so its pitch stays continuous (SDR-10). A glide is one held note
//!   that bends (C04-T11). On a preset that fades out by itself it can fall silent part-way,
//!   which the host warns about ([`fading_glides`], `SNR-ENG-525`).
//!
//! **Determinism.** On one platform the same Score, sample rate and file give the same
//! samples, for any render block size. rustysynth computes with the `std` float functions
//! (`powf`, `exp`, `sin`), so `SoundFont` audio can differ across platforms in its lowest
//! bits: golden cases compare it with the audio tolerance, never byte for byte
//! (ADR-0013 §2). No `SoundFont` is bundled (OD-22); tests write one with [`crate::sf2`].

mod regions;
mod scan;
mod voices;

pub use regions::MIN_OUTPUT_RATE;

use std::fmt;
use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use rustysynth::SoundFont;
use sonarithm_core::codes::CodeInfo;
use sonarithm_core::diagnostic::{Diagnostic, SpecPointer};
use sonarithm_core::engine::{
    CompileContext, CompileError, InstrumentInfo, InstrumentVoices, PrepareError,
    PreparedInstrument, SpecFragment, VoiceProvider,
};
use sonarithm_core::score::{ScoreEvent, ScoreTrack};
use sonarithm_spec::v02::Instrument;

pub use crate::mpe::{BEND_RANGE_SEMITONES, MAX_GLIDE_BEND_SEMITONES, VELOCITY};
pub use voices::SoundFontVoices;

use crate::codes;
use scan::ScanError;

/// The `instruments` kind this provider plays.
pub const KIND: &str = "soundfont";

/// How many notes one `SoundFont` track can sound at once, a glide counting as one: one MIDI
/// channel per note, so each can bend on its own (SDR-10), out of 16 with channel 10 (index
/// 9) left out because General MIDI reserves it for percussion. More is a compile error
/// (`SNR-ENG-520`), never a silent drop or steal.
pub const POLYPHONY: usize = 15;

/// Limits on a `SoundFont` file before it is parsed (12 §6). Provisional engineering
/// limits that bound memory and work on untrusted input, not research values:
/// TODO(verify) against real General MIDI banks before C04 closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Budgets {
    /// The largest file, in bytes.
    pub max_file_bytes: usize,
    /// The most presets.
    pub max_presets: usize,
    /// The most instruments.
    pub max_instruments: usize,
    /// The most zones in the preset or the instrument bag list.
    pub max_zones: usize,
    /// The most generators in the preset or the instrument generator list.
    pub max_generators: usize,
    /// The most sample headers.
    pub max_samples: usize,
}

impl Budgets {
    /// The default budgets: 64 MiB, 16 384 presets and instruments, 262 144 zones,
    /// 1 048 576 generators and 65 536 samples (TODO(verify): provisional).
    pub const DEFAULT: Self = Self {
        max_file_bytes: 64 * 1024 * 1024,
        max_presets: 16_384,
        max_instruments: 16_384,
        max_zones: 262_144,
        max_generators: 1_048_576,
        max_samples: 65_536,
    };
}

impl Default for Budgets {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// AXONOTE's voice provider for `soundfont` instruments (C04-T04). Registered by
/// [`Axonote`](crate::Axonote) for the kind [`KIND`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundFontProvider {
    budgets: Budgets,
}

impl SoundFontProvider {
    /// A provider with the default [`Budgets`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            budgets: Budgets::DEFAULT,
        }
    }

    /// A provider that loads files under `budgets`.
    #[must_use]
    pub const fn with_budgets(budgets: Budgets) -> Self {
        Self { budgets }
    }

    /// The budgets files are loaded under.
    #[must_use]
    pub const fn budgets(&self) -> Budgets {
        self.budgets
    }
}

/// The most notes and glides of `track` that sound at once, and when that count is first
/// reached. A note sounds over `[t, t + dur)`: at equal times, ends come before starts, so a
/// note that starts as another ends does not overlap it.
fn peak_notes(track: &ScoreTrack) -> (usize, f64) {
    let mut edges: Vec<(f64, i8)> = Vec::new();
    for event in &track.events {
        let (start, end) = match event {
            // A note with its own preset plays that built-in preset and takes no slot.
            ScoreEvent::Note(note) if note.timbre.preset.is_none() => {
                (note.t.0, note.t.0 + note.dur.0)
            }
            // One without breakpoints is silent.
            ScoreEvent::Glide(glide) if !glide.curve.is_empty() => (glide.t0.0, glide.t1.0),
            _ => continue,
        };
        edges.push((start, 1));
        edges.push((end, -1));
    }
    edges.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let (mut current, mut peak, mut at) = (0_i64, 0_i64, 0.0);
    for (t, step) in edges {
        current += i64::from(step);
        if current > peak {
            peak = current;
            at = t;
        }
    }
    (usize::try_from(peak).unwrap_or(0), at)
}

/// Where an instrument's diagnostics point: its `instruments` entry.
fn pointer(info: &InstrumentInfo) -> SpecPointer {
    SpecPointer::root().key("instruments").key(&info.name)
}

/// The warning for `track`, played by `instrument`, which `info` describes: `SNR-ENG-525`
/// when the track has glides and the instrument fades out by itself, so that a long glide can
/// fall silent before it ends (C04-T11). `None` otherwise. Only the prepared file tells, so a
/// host reports it where it prepares the instruments, not the compile.
#[must_use]
pub fn fading_glides(
    info: &InstrumentInfo,
    track: &ScoreTrack,
    instrument: &dyn PreparedInstrument,
) -> Option<Diagnostic> {
    let glides = track
        .events
        .iter()
        .any(|event| matches!(event, ScoreEvent::Glide(glide) if !glide.curve.is_empty()));
    (glides && !instrument.holds()).then(|| {
        Diagnostic::new(
            &codes::SOUNDFONT_GLIDE_FADES,
            format!(
                "Track `{}` has glides, and its SoundFont instrument `{}` fades out by itself, so a long glide can fall silent before it ends.",
                track.id, info.name
            ),
        )
        .at(pointer(info))
    })
}

impl VoiceProvider for SoundFontProvider {
    fn check(
        &self,
        name: &str,
        definition: &SpecFragment,
        _cx: &mut CompileContext,
    ) -> Result<InstrumentInfo, CompileError> {
        let Instrument::Soundfont {
            path,
            bank,
            program,
        } = definition.parse::<Instrument>()?
        else {
            return Err(CompileError::Fragment {
                pointer: definition.pointer().clone(),
                message: format!("`{name}` is not a `{KIND}` instrument"),
            });
        };
        Ok(InstrumentInfo::new(name, KIND, path)
            .with_patch(bank.unwrap_or(0), u16::from(program.unwrap_or(0))))
    }

    fn is_builtin(&self, name: &str) -> bool {
        crate::instruments::preset(name).is_some()
    }

    /// Fails with `SNR-ENG-520` when more than [`POLYPHONY`] notes and glides sound at once
    /// (SDR-10: each keeps its own channel, so none is dropped or stolen).
    fn check_track(
        &self,
        info: &InstrumentInfo,
        track: &ScoreTrack,
        track_index: usize,
        _cx: &mut CompileContext,
    ) -> Result<(), CompileError> {
        let (peak, at) = peak_notes(track);
        if peak > POLYPHONY {
            return Err(Diagnostic::new(
                &codes::SOUNDFONT_POLYPHONY,
                format!(
                    "Track `{}` (Score track {track_index}) has {peak} notes sounding at once at {at:.3} s on the SoundFont instrument `{}`, which plays at most {POLYPHONY}.",
                    track.id, info.name
                ),
            )
            .at(pointer(info))
            .into());
        }
        Ok(())
    }

    fn prepare(
        &self,
        info: &InstrumentInfo,
        bytes: &[u8],
    ) -> Result<Arc<dyn PreparedInstrument>, PrepareError> {
        let error =
            |code: &CodeInfo, message: String| PrepareError::new(&info.name, code.code, message);
        let unreadable = |reason: &str| {
            error(
                &codes::SOUNDFONT_UNREADABLE,
                format!("`{}` cannot be read as an SF2 file: {reason}.", info.path),
            )
        };
        match scan::scan(bytes, &self.budgets) {
            Ok(()) => {}
            Err(ScanError::Malformed(reason)) => return Err(unreadable(&reason)),
            Err(ScanError::Budget(reason)) => {
                return Err(error(
                    &codes::SOUNDFONT_BUDGET,
                    format!("`{}` is too large to load: {reason}.", info.path),
                ));
            }
        }
        // The structure check rules out the malformed input known to panic rustysynth 1.3.8;
        // `catch_unwind` contains anything it missed (as sonarithm-data does for its
        // decoders). With `panic = "abort"` (wasm32) a reader panic still aborts, which the
        // `sf2_prepare` fuzz target guards against.
        let parsed = catch_unwind(AssertUnwindSafe(|| SoundFont::new(&mut Cursor::new(bytes))));
        let font = match parsed {
            Ok(Ok(font)) => font,
            Ok(Err(reason)) => return Err(unreadable(&reason.to_string())),
            Err(_) => return Err(unreadable("the SF2 reader rejected malformed data")),
        };
        let (bank, program) = (i32::from(info.bank), i32::from(info.program));
        let found = font
            .get_presets()
            .iter()
            .any(|preset| preset.get_bank_number() == bank && preset.get_patch_number() == program);
        if !found {
            let mut available: Vec<(i32, i32)> = font
                .get_presets()
                .iter()
                .map(|preset| (preset.get_bank_number(), preset.get_patch_number()))
                .collect();
            available.sort_unstable();
            available.dedup();
            let listed: Vec<String> = available
                .iter()
                .take(8)
                .map(|(bank, program)| format!("{bank}:{program}"))
                .collect();
            return Err(error(
                &codes::SOUNDFONT_NO_PRESET,
                format!(
                    "`{}` has no preset at bank {bank}, program {program}; it has (bank:program) {}{}.",
                    info.path,
                    listed.join(", "),
                    if available.len() > listed.len() {
                        ", …"
                    } else {
                        ""
                    }
                ),
            ));
        }
        // F-284: every region the preset plays must keep the oscillator inside the data.
        // rustysynth's getters add offsets in i32, which a crafted header can overflow (a
        // panic in debug builds), so the check runs under the same `catch_unwind`.
        let checked = catch_unwind(AssertUnwindSafe(|| regions::check(&font, bank, program)));
        let playable = match checked {
            Ok(Ok(playable)) => playable,
            Ok(Err(reason)) => return Err(unreadable(&reason)),
            Err(_) => return Err(unreadable("a zone's sample offsets overflow")),
        };
        Ok(Arc::new(PreparedSoundFont {
            name: info.name.clone(),
            font: Arc::new(font),
            bank: info.bank,
            program: info.program,
            playable,
        }))
    }
}

/// A parsed `SoundFont` and the preset an instrument plays, shared by every graph that
/// plays it. Made by [`SoundFontProvider`]'s `prepare`.
pub struct PreparedSoundFont {
    name: String,
    font: Arc<SoundFont>,
    bank: u16,
    program: u16,
    playable: regions::Playable,
}

impl PreparedSoundFont {
    /// The preset's bank.
    #[must_use]
    pub fn bank(&self) -> u16 {
        self.bank
    }

    /// The preset's program.
    #[must_use]
    pub fn program(&self) -> u16 {
        self.program
    }
}

impl fmt::Debug for PreparedSoundFont {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreparedSoundFont")
            .field("name", &self.name)
            .field("bank", &self.bank)
            .field("program", &self.program)
            .field("presets", &self.font.get_presets().len())
            .field("playable", &self.playable)
            .finish_non_exhaustive()
    }
}

impl PreparedInstrument for PreparedSoundFont {
    fn name(&self) -> &str {
        &self.name
    }

    fn polyphony(&self) -> usize {
        POLYPHONY
    }

    fn voices(&self, sample_rate: u32) -> Box<dyn InstrumentVoices> {
        Box::new(SoundFontVoices::new(
            &self.font,
            sample_rate,
            (self.bank, self.program),
            self.playable.bend,
        ))
    }

    /// Whether every key the preset plays has a region that loops and does not decay to
    /// silence. A piano-like preset does not hold, nor does a sample without a loop.
    fn holds(&self) -> bool {
        self.playable.holds
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonarithm_core::ids::{EngineId, TrackId};
    use sonarithm_core::score::{InstrumentRef, Note, TrackRole};
    use sonarithm_core::{Cents, Seconds};

    fn track(notes: &[(f64, f64)]) -> ScoreTrack {
        let mut track = ScoreTrack::new(
            TrackId::new("v"),
            TrackRole::Data,
            EngineId::new("numisona"),
            InstrumentRef("piano".to_owned()),
        );
        for &(t, dur) in notes {
            track.events.push(ScoreEvent::Note(Note::new(
                Seconds(t),
                Seconds(dur),
                Cents(0.0),
            )));
        }
        track
    }

    #[test]
    fn sdr_10_back_to_back_notes_do_not_overlap() {
        let notes: Vec<_> = (0..100).map(|i| (f64::from(i) * 0.5, 0.5)).collect();
        assert_eq!(peak_notes(&track(&notes)).0, 1);
    }

    #[test]
    fn sdr_10_the_peak_and_its_time_are_found() {
        let (peak, at) = peak_notes(&track(&[(0.0, 1.0), (0.5, 1.0), (0.75, 0.1), (2.0, 1.0)]));
        assert_eq!(peak, 3);
        assert!((at - 0.75).abs() < 1e-12);
    }
}
