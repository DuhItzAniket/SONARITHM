// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! AXONOTE as a compile engine: the `Quantize` shaper for the spec's `music.quantize`, and
//! the voice provider for the spec's `soundfont` instruments (C04-T04).
//!
//! A shaper receives the Score but not the spec (ADR-0014), so the engine is built for one
//! spec with [`Axonote::for_spec`], holding its scale, and the host registers it only for
//! the compiles whose spec uses `music.quantize` or defines `instruments` ([`is_used_by`]),
//! as it does CURVASONA and ECHOMETRIC. Registered for every spec, it would record a
//! Quantize stage in every Presentation Score's header and change hashes of Scores it does
//! not touch (05 §4, #434). The `SoundFont` provider is registered whenever the engine is:
//! it never changes the Score, and the compiler records AXONOTE in the header only when an
//! `instruments` entry uses it. The engine is generic over the compiler's data type,
//! because neither capability reads the data.

use std::sync::Arc;

use serde_json::Value;
use sonarithm_core::engine::{Engine, EngineManifest, Registrar, RegistryError};
use sonarithm_core::ids::EngineId;
use sonarithm_core::score::{EngineVersion, ShaperStage};

use crate::quantize::Quantize;
use crate::scales::Scale;
use crate::soundfont::{self, SoundFontProvider};

/// The engine ID.
pub const ENGINE: EngineId = EngineId::from_static("axonote");

/// Whether `spec` (as JSON) has a `music.quantize` section or a non-empty `instruments`
/// object (C04-T04). The facade adds AXONOTE only to such compiles. Mode is not checked
/// here: validation refuses `music` outside Presentation (`SNR-SPEC-040`), the compiler
/// skips the Quantize stage there, and the shaper's own guard refuses it (SDR-10).
#[must_use]
pub fn is_used_by(spec: &Value) -> bool {
    spec.pointer("/music/quantize").is_some()
        || spec
            .get("instruments")
            .and_then(Value::as_object)
            .is_some_and(|instruments| !instruments.is_empty())
}

/// AXONOTE, built for one spec. Every engine registers the [`SoundFontProvider`] for the
/// `soundfont` instrument kind; [`Axonote::new`] registers no Quantize shaper.
#[derive(Clone, Debug, Default)]
pub struct Axonote {
    quantize: Option<Arc<Quantize>>,
}

impl Axonote {
    /// An engine with no Quantize shaper: only the `SoundFont` voice provider.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An engine whose Quantize shaper snaps to `scale`.
    #[must_use]
    pub fn with_scale(scale: Scale) -> Self {
        Self {
            quantize: Some(Arc::new(Quantize::new(scale))),
        }
    }

    /// The engine for `spec` (as JSON): with a Quantize shaper when the spec has
    /// `music.quantize`, otherwise none. A section that cannot be read still gets a shaper,
    /// which reports `SNR-ENG-503` if it ever runs, so an unknown scale is never skipped
    /// silently; validation refuses such a spec first (`SNR-SPEC-043`, `SNR-SPEC-044`).
    #[must_use]
    pub fn for_spec(spec: &Value) -> Self {
        let Some(section) = spec.pointer("/music/quantize") else {
            return Self::new();
        };
        let scale = section
            .get("scale")
            .map_or(Err(crate::ScaleError::UnknownScale), |scale| {
                Scale::from_spec(scale, section.get("tuning"))
            });
        let quantize = match scale {
            Ok(scale) => Quantize::new(scale),
            Err(error) => Quantize::unreadable(error),
        };
        Self {
            quantize: Some(Arc::new(quantize)),
        }
    }

    /// The Quantize shaper this engine registers, if any.
    #[must_use]
    pub fn quantize(&self) -> Option<&Quantize> {
        self.quantize.as_deref()
    }

    /// The engine's manifest.
    #[must_use]
    pub fn manifest() -> EngineManifest {
        let mut manifest = EngineManifest::new(
            ENGINE,
            "AXONOTE",
            EngineVersion(env!("CARGO_PKG_VERSION").to_owned()),
        );
        manifest.spec_keys = vec!["music".to_owned(), "instruments".to_owned()];
        manifest
    }
}

impl<D> Engine<D> for Axonote {
    fn manifest(&self) -> EngineManifest {
        Self::manifest()
    }

    fn register(&self, registrar: &mut Registrar<'_, D>) -> Result<(), RegistryError> {
        if let Some(quantize) = &self.quantize {
            registrar.shaper(ShaperStage::Quantize, Arc::clone(quantize) as _)?;
        }
        registrar.voice_provider(soundfont::KIND, Arc::new(SoundFontProvider::new()))?;
        Ok(())
    }
}
