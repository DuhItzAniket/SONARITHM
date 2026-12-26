// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The host side of user-supplied instruments (C04-T04, 05 §3, ADR-0014 amendment): read
//! each `instruments` file the compile names, relative to the spec, hash it, and have its
//! provider prepare it on the control thread, before any audio runs. Nothing is bundled
//! (OD-22); the user supplies the files.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use sonarithm_axonote::soundfont::{KIND, SoundFontProvider, glide_refusal};
use sonarithm_core::engine::{PreparedInstrument, VoiceProvider};
use sonarithm_core::{Diagnostic, Diagnostics, Sha256Digest, SpecPointer};
use sonarithm_export::InstrumentFile;
use sonarithm_render::codes::INSTRUMENT_NO_FOLDER;

use crate::compiled::Compiled;
use crate::error::Error;

/// The instruments a compile's tracks play, ready for a render plan: the table for
/// `PlanConfig::with_instruments` and the files for the render manifest.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct PreparedInstruments {
    /// Each instrument by name, prepared.
    pub table: BTreeMap<String, Arc<dyn PreparedInstrument>>,
    /// Each instrument's file with its relative path and SHA-256, for the manifest.
    pub files: Vec<InstrumentFile>,
    /// The instruments not read because their path is relative and there was no folder
    /// to read it from (a spec built from text, an unsaved app session). By name. A plan
    /// made without them plays the mallet, so a host refuses them
    /// ([`PreparedInstruments::require_resolved`]), as every render here does, or tells the
    /// listener, as the app's live playback does (`SNR-APP-099`).
    pub unresolved: Vec<String>,
}

impl PreparedInstruments {
    /// These instruments when every one was read and every other name in the Score is a
    /// built-in preset: sound must never come from another instrument than the spec names
    /// without the caller choosing that.
    ///
    /// # Errors
    ///
    /// [`Error::Instruments`] with one `SNR-RENDER-002` diagnostic per unresolved
    /// instrument of `compiled`, naming it and its relative path as the spec writes it.
    /// Otherwise [`Error::UnknownInstruments`] with one `SNR-RENDER-001` diagnostic per
    /// track and name that does not exist, with the closest names that do.
    pub fn require_resolved(self, compiled: &Compiled) -> Result<Self, Error> {
        if self.unresolved.is_empty() {
            let unknown =
                sonarithm_render::unknown_instruments(compiled.score(), &self.table.clone().into());
            if unknown.is_empty() {
                return Ok(self);
            }
            let mut diagnostics = Diagnostics::new();
            for instrument in &unknown {
                diagnostics.push(instrument.refusal());
            }
            return Err(Error::UnknownInstruments(diagnostics));
        }
        let mut diagnostics = Diagnostics::new();
        for info in compiled.instruments() {
            if self.unresolved.contains(&info.name) {
                diagnostics.push(
                    Diagnostic::new(
                        &INSTRUMENT_NO_FOLDER,
                        format!(
                            "Instrument `{}` was not read: its path `{}` is relative, and the \
                             spec has no folder to read it from. Give the spec a base folder, \
                             or load it from its file.",
                            info.name,
                            written_path(&info.path)
                        ),
                    )
                    .at(SpecPointer::root().key("instruments").key(&info.name)),
                );
            }
        }
        Err(Error::Instruments(diagnostics))
    }
}

/// Refuses glides on the tracks a `SoundFont` plays: it cannot play them yet, and a plan
/// plays them with the mallet. For renders only; live playback plays them that way, with
/// the compile's warning (ADR-0014 amendment 2026-12-26).
///
/// # Errors
///
/// [`Error::InstrumentGlides`] with one `SNR-ENG-523` diagnostic per track.
pub(crate) fn refuse_glides(compiled: &Compiled) -> Result<(), Error> {
    let mut diagnostics = Diagnostics::new();
    for track in &compiled.score().tracks {
        let refusal = compiled
            .instruments()
            .iter()
            .find(|info| info.kind == KIND && info.name == track.instrument.0)
            .and_then(|info| glide_refusal(info, track));
        if let Some(refusal) = refusal {
            diagnostics.push(refusal);
        }
    }
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(Error::InstrumentGlides(diagnostics))
    }
}

/// A path for a message: as written when it is relative, and its file name alone when it
/// starts at a root, a drive or a home folder (ADR-0012). Windows does not count `/x` as
/// absolute, so such a path can be unresolved there.
fn written_path(path: &str) -> &str {
    let rooted = path.starts_with(['/', '\\', '~']) || path.as_bytes().get(1) == Some(&b':');
    if rooted {
        path.rsplit(['/', '\\', ':']).next().unwrap_or(path)
    } else {
        path
    }
}

/// Reads and prepares every instrument `compiled` names, relative to the spec's own
/// folder ([`Compiled::base_dir`]). A compile without `instruments` returns an empty set
/// and reads nothing.
///
/// # Errors
///
/// As [`prepare_instruments_in`].
pub fn prepare_instruments(compiled: &Compiled) -> Result<PreparedInstruments, Error> {
    prepare_instruments_in(compiled, compiled.base_dir())
}

/// Reads and prepares every instrument `compiled` names, with relative paths read from
/// `base` (C04-T04): the spec's folder for a spec file, the saved project's folder in the
/// app. An absolute path is read as written: the spec's author chose it (it warns,
/// `SNR-SPEC-052`). A relative path with no `base` is never read from the process's
/// working directory: it is listed in [`PreparedInstruments::unresolved`], which a host
/// that makes sound must refuse or report.
///
/// # Errors
///
/// [`Error::Render`] when a file cannot be read, or its provider refuses it (with the
/// provider's code, such as `SNR-ENG-521`). Messages name the file alone (ADR-0012).
pub fn prepare_instruments_in(
    compiled: &Compiled,
    base: Option<&Path>,
) -> Result<PreparedInstruments, Error> {
    let mut prepared = PreparedInstruments::default();
    let provider = SoundFontProvider::new();
    for info in compiled.instruments() {
        if info.kind != KIND {
            continue;
        }
        let written = Path::new(&info.path);
        let path = if written.is_absolute() {
            written.to_path_buf()
        } else if let Some(dir) = base {
            dir.join(written)
        } else {
            prepared.unresolved.push(info.name.clone());
            continue;
        };
        let bytes = std::fs::read(&path).map_err(|err| {
            Error::Render(format!(
                "instrument `{}`: `{}` cannot be read ({err})",
                info.name,
                crate::error::file_name(&path)
            ))
        })?;
        let digest = format!("sha256:{}", Sha256Digest::of(&bytes));
        let instrument = provider
            .prepare(info, &bytes)
            .map_err(|err| Error::Render(format!("{} ({})", err, err.code)))?;
        prepared.table.insert(info.name.clone(), instrument);
        prepared
            .files
            .push(InstrumentFile::new(info.name.clone(), &info.path, digest));
    }
    Ok(prepared)
}
