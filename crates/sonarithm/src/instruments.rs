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
}

/// Reads and prepares every instrument `compiled` names. A compile without `instruments`
/// returns an empty set and reads nothing.
///
/// # Errors
///
/// [`Error::Render`] when a file cannot be read, or its provider refuses it (with the
/// provider's code, such as `SNR-ENG-521`).
pub fn prepare_instruments(compiled: &Compiled) -> Result<PreparedInstruments, Error> {
    let mut prepared = PreparedInstruments::default();
    let provider = SoundFontProvider::new();
    for info in compiled.instruments() {
        if info.kind != KIND {
            continue;
        }
        let path = match compiled.base_dir() {
            Some(dir) => dir.join(&info.path),
            None => Path::new(&info.path).to_path_buf(),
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
