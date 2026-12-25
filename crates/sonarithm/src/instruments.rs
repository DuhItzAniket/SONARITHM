// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The host side of user-supplied instruments (C04-T04, 05 §3, ADR-0014 amendment): read
//! each `instruments` file the compile names, relative to the spec, hash it, and have its
//! provider prepare it on the control thread, before any audio runs. Nothing is bundled
//! (OD-22); the user supplies the files.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use sonarithm_axonote::soundfont::{KIND, SoundFontProvider};
use sonarithm_core::Sha256Digest;
use sonarithm_core::engine::{PreparedInstrument, VoiceProvider};
use sonarithm_export::InstrumentFile;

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
    /// to read it from (an unsaved app session); their tracks play the mallet. By name.
    pub unresolved: Vec<String>,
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
/// working directory: it is listed in [`PreparedInstruments::unresolved`] and its tracks
/// play the mallet.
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
