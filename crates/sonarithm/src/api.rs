// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! [`Sonarithm`], its [`Builder`] and the host [`Datasets`].

use std::collections::BTreeMap;

use sonarithm_audaxis::Audaxis;
use sonarithm_axonote::Axonote;
use sonarithm_compiler::{Compiler, Failure, Platform};
use sonarithm_core::engine::{CancelToken, Engine, EngineManifest};
use sonarithm_curvasona::Curvasona;
use sonarithm_data::{DataBundle, Snapshot};
use sonarithm_echometric::Echometric;
use sonarithm_numisona::Numisona;
use sonarithm_numisona::polarity::PolarityProfile;
use sonarithm_plotsona::Plotsona;
use sonarithm_sonotrace::Sonotrace;

use crate::compiled::Compiled;
use crate::error::Error;
use crate::quick::Quick;
use crate::spec::Spec;

/// The SONARITHM compiler with its engines: the entry point of the facade.
///
/// It holds no data and no state between calls, so one instance can compile any number of
/// specs, from any thread.
///
/// ```
/// use sonarithm::{Sonarithm, Spec};
///
/// let snr = Sonarithm::builder().with_default_engines().build()?;
/// let spec = Spec::from_json_str(r#"{ "specVersion": "0.1",
///     "data": { "source": { "kind": "inline", "values": [
///         { "day": 1, "temp": 8.5 }, { "day": 2, "temp": 9.25 }, { "day": 3, "temp": 7.0 } ] } },
///     "substrate": { "time": { "field": "day" } },
///     "tracks": [{ "id": "temps", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }] }"#)?;
/// let compiled = snr.compile(&spec)?;
/// assert_eq!(compiled.score().tracks[0].events.len(), 3);
/// for d in compiled.diagnostics().iter() {
///     println!("{d}"); // every applied default, with its rule ID
/// }
/// # Ok::<(), sonarithm::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct Sonarithm {
    numisona: Option<Numisona>,
    audaxis: Option<Audaxis>,
    /// Whether compiles drop their data ([`Builder::without_data`]).
    without_data: bool,
}

impl Default for Sonarithm {
    /// [`Sonarithm::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl Sonarithm {
    /// SONARITHM with the default engines (the data platform, NUMISONA, PLOTSONA and
    /// CURVASONA).
    #[must_use]
    pub fn new() -> Self {
        Self {
            numisona: Some(Numisona::new()),
            audaxis: None,
            without_data: false,
        }
    }

    /// A builder, to choose the engines and the listener's polarity profile.
    pub fn builder() -> Builder {
        Builder::default()
    }

    /// The engines a compile uses, in registration order: the data platform first.
    #[must_use]
    pub fn engines(&self) -> Vec<EngineManifest> {
        let mut engines = vec![Platform::new().manifest()];
        if let Some(numisona) = &self.numisona {
            engines.push(Engine::<DataBundle>::manifest(numisona));
            engines.push(Plotsona::manifest());
            engines.push(Curvasona::manifest());
            engines.push(Echometric::manifest());
            engines.push(Axonote::manifest());
        }
        if let Some(audaxis) = &self.audaxis {
            engines.push(Engine::<DataBundle>::manifest(audaxis));
        }
        engines
    }

    /// Compiles a spec whose data comes from its own source (`inline` records, `function`
    /// expressions, or `file` and `chart` sources relative to [`Spec::base_dir`]).
    ///
    /// # Errors
    ///
    /// [`Error::Spec`] with every diagnostic when the spec or an engine reports an error.
    pub fn compile(&self, spec: &Spec) -> Result<Compiled, Error> {
        self.compile_with(spec, &Datasets::new())
    }

    /// Compiles a spec whose `dataset` sources name data the caller already holds, such as
    /// a table built in memory: `{"kind": "dataset", "id": "main"}` reads
    /// `datasets.get("main")`.
    ///
    /// # Errors
    ///
    /// As [`Sonarithm::compile`]; an unknown dataset ID is `SNR-COMP-026`.
    pub fn compile_with(&self, spec: &Spec, datasets: &Datasets) -> Result<Compiled, Error> {
        self.compile_cancellable(spec, datasets, &CancelToken::new())
    }

    /// [`Sonarithm::compile_with`] that stops between stages once `cancel` is cancelled.
    ///
    /// # Errors
    ///
    /// As [`Sonarithm::compile_with`], and [`Error::Cancelled`].
    pub fn compile_cancellable(
        &self,
        spec: &Spec,
        datasets: &Datasets,
        cancel: &CancelToken,
    ) -> Result<Compiled, Error> {
        self.compile_engines(spec, datasets, cancel, None)
    }

    /// [`Sonarithm::compile_with`] for a spec whose source is a live stream
    /// (`{"kind": "stream", …}`): SONOTRACE reads `window`, a snapshot of the stream's rows
    /// ([`StreamTable::snapshot`](sonarithm_data::StreamTable::snapshot)), so the stream keeps receiving while this compiles
    /// (B06-T07). Each call compiles one window; live monitoring calls it as rows arrive.
    ///
    /// # Errors
    ///
    /// As [`Sonarithm::compile_with`]; `SNR-ENG-200` never, since the window is given.
    pub fn compile_stream(
        &self,
        spec: &Spec,
        datasets: &Datasets,
        window: &Snapshot,
    ) -> Result<Compiled, Error> {
        let sonotrace = Sonotrace::with_snapshot(window).map_err(|err| {
            let mut one = sonarithm_core::Diagnostics::new();
            one.push(err.to_diagnostic());
            Error::Spec(one)
        })?;
        self.compile_engines(spec, datasets, &CancelToken::new(), Some(&sonotrace))
    }

    /// The mapping suggestions for a spec (C05-T09, FR-132): what the design rules propose
    /// for its data, each with its rule IDs and a JSON Patch to apply when a person says so.
    /// Nothing is changed. The spec may still lack tracks.
    ///
    /// ```
    /// use sonarithm::{Datasets, Sonarithm, Spec};
    ///
    /// let spec = Spec::from_json_str(r#"{ "specVersion": "0.1",
    ///     "data": { "source": { "kind": "inline", "values": [
    ///         { "day": 1, "rain": 3 }, { "day": 2, "rain": 0 }, { "day": 3, "rain": 2 } ] } } }"#)?;
    /// let found = Sonarithm::new().suggest(&spec, &Datasets::new())?;
    /// assert_eq!(found.list[0].rules[0].as_str(), "SDR-07");
    /// # Ok::<(), sonarithm::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::Spec`] when the spec or its data cannot be read.
    pub fn suggest(
        &self,
        spec: &Spec,
        datasets: &Datasets,
    ) -> Result<crate::suggest::Suggestions, Error> {
        let Some(numisona) = &self.numisona else {
            return Ok(crate::suggest::Suggestions::default());
        };
        let data = self.with_compiler(spec, datasets, None, |compiler| {
            compiler.read_data(spec.text(), &CancelToken::new())
        })?;
        // `read_data` has parsed the text, so this cannot fail.
        let written = serde_json::from_str(spec.text()).unwrap_or_default();
        numisona.suggest(&written, &data).map_err(|err| match err {
            crate::suggest::SuggestError::Spec(diagnostics) => Error::Spec(diagnostics),
            _ => Error::Spec(sonarithm_core::Diagnostics::new()),
        })
    }

    fn compile_engines(
        &self,
        spec: &Spec,
        datasets: &Datasets,
        cancel: &CancelToken,
        stream: Option<&Sonotrace>,
    ) -> Result<Compiled, Error> {
        // A live window is compiled again and again and never described, and a host can say
        // that it does not describe either: neither keeps its data (C05-T05, PB-10).
        let (output, inputs) = self.with_compiler(spec, datasets, stream, |compiler| {
            if self.without_data || stream.is_some() {
                compiler
                    .compile(spec.text(), cancel)
                    .map(|output| (output, None))
            } else {
                compiler
                    .compile_with_inputs(spec.text(), cancel)
                    .map(|(output, inputs)| (output, Some(inputs)))
            }
        })?;
        Ok(Compiled::new(output, spec.name(), spec.base_dir(), inputs))
    }

    /// Calls `run` with a compiler that has this instance's engines, set up for `spec`.
    fn with_compiler<T>(
        &self,
        spec: &Spec,
        datasets: &Datasets,
        stream: Option<&Sonotrace>,
        run: impl FnOnce(&Compiler<DataBundle>) -> Result<T, Failure>,
    ) -> Result<T, Error> {
        let mut platform = spec
            .base_dir()
            .map_or_else(Platform::new, Platform::with_base_dir);
        for (id, bundle) in &datasets.0 {
            platform = platform.with_dataset(id.clone(), bundle.clone());
        }
        let plotsona = spec
            .base_dir()
            .map_or_else(Plotsona::new, Plotsona::with_base_dir);
        let curvasona = Curvasona::new();
        let echometric = Echometric;
        let parsed = serde_json::from_str::<serde_json::Value>(spec.text()).ok();
        // Built for this spec: a shaper does not see the spec, so AXONOTE holds its scale.
        let axonote = parsed
            .as_ref()
            .filter(|value| sonarithm_axonote::is_used_by(value))
            .map(Axonote::for_spec);
        let mut engines: Vec<&dyn Engine<DataBundle>> = vec![&platform];
        // Before ECHOMETRIC, whose insight cues leave out the insights the monitoring
        // soundscape already sounds (RFC-0009 §3 amendment 2026-12-26). In the other order
        // both would sound, but nothing would be silent.
        if let Some(sonotrace) = stream {
            engines.push(sonotrace);
        }
        if let Some(numisona) = &self.numisona {
            engines.push(numisona);
            engines.push(&plotsona);
            if parsed.as_ref().is_some_and(sonarithm_curvasona::is_used_by) {
                engines.push(&curvasona);
            }
            // Always: ECHOMETRIC's lint pass checks every compile's tracks (C05-T07,
            // ADR-0032). It records nothing in the Score, and its analyzers still run only
            // for the detectors a spec names, so a Score is the same with or without it.
            engines.push(&echometric);
            if let Some(axonote) = &axonote {
                engines.push(axonote);
            }
        }
        if let Some(audaxis) = &self.audaxis {
            engines.push(audaxis);
        }
        let compiler = Compiler::new(&engines).map_err(|diagnostic| {
            let mut one = sonarithm_core::Diagnostics::new();
            one.push(*diagnostic);
            Error::Spec(one)
        })?;
        run(&compiler).map_err(|failure| match failure {
            Failure::Invalid(diagnostics) => Error::Spec(diagnostics),
            Failure::Cancelled => Error::Cancelled,
            _ => Error::Spec(sonarithm_core::Diagnostics::new()),
        })
    }

    /// A quick sonification of one dataset with the `line-overview` template: x along
    /// time, y as pitch, every default from the evidence (11 §1).
    pub fn quick(&self) -> Quick {
        Quick::new(self.clone())
    }
}

/// Builds a [`Sonarithm`].
#[derive(Clone, Debug, Default)]
#[must_use]
pub struct Builder {
    default_engines: bool,
    navigation: bool,
    without_data: bool,
    profile: Option<PolarityProfile>,
}

impl Builder {
    /// Registers the default engines: NUMISONA (parameter mapping and its templates),
    /// PLOTSONA (`chart` sources and chart-type templates, C01) and CURVASONA (`function`
    /// sources, critical-point cues and the `audify` mark, C03). The data platform
    /// (`inline`, `file` and `dataset` sources) is always registered.
    ///
    /// CURVASONA joins only the compiles whose spec uses it, because it also provides
    /// context tracks: registered for every spec, it would be recorded in every Score's
    /// header and hide the warning that context cues need AUDAXIS (`SNR-COMP-023`).
    /// AXONOTE (C04) likewise joins only the compiles whose spec has `music.quantize`, and
    /// quantizes only in Presentation mode (SDR-10).
    pub fn with_default_engines(mut self) -> Self {
        self.default_engines = true;
        self
    }

    /// Registers AUDAXIS (B03): compiles also build the navigation tree beside the Score
    /// ([`Compiled::nav`], 05 §8), AUDAXIS shapes the Score (stereo placement, A11Y-14) and
    /// records itself in the header, and the spec's `context` cues come from it. The app
    /// core uses this; the CLI and Python bindings do not yet, so their Scores differ from
    /// the app's by AUDAXIS's shaping until B03 makes it a default engine.
    pub fn with_navigation(mut self) -> Self {
        self.navigation = true;
        self
    }

    /// Drops the data at the end of each compile, for a host that plays Scores and never
    /// calls [`Compiled::describe`] for L2: the desktop app, whose memory is budgeted
    /// (PB-10). Otherwise a [`Compiled`] keeps the tables its transforms made.
    pub fn without_data(mut self) -> Self {
        self.without_data = true;
        self
    }

    /// Uses a listener's polarity profile in NUMISONA (SDR-15).
    pub fn with_polarity_profile(mut self, profile: PolarityProfile) -> Self {
        self.profile = Some(profile);
        self
    }

    /// The configured [`Sonarithm`].
    ///
    /// # Errors
    ///
    /// [`Error::Spec`] with the registration conflict (`SNR-COMP-011` … `015`), which
    /// only a misconfigured build can cause.
    pub fn build(self) -> Result<Sonarithm, Error> {
        let numisona = self.default_engines.then(|| match self.profile {
            Some(profile) => Numisona::with_profile(profile),
            None => Numisona::new(),
        });
        let audaxis = self.navigation.then(Audaxis::new);
        let snr = Sonarithm {
            numisona,
            audaxis,
            without_data: self.without_data,
        };
        // Registering once here surfaces conflicts at build time, not at the first compile.
        let platform = Platform::new();
        let plotsona = Plotsona::new();
        let curvasona = Curvasona::new();
        let echometric = Echometric;
        // A chromatic scale stands in for a spec's, so a conflict over the Quantize slot
        // shows here too.
        let axonote = Axonote::for_spec(&serde_json::json!({
            "music": { "quantize": { "scale": "C chromatic" } }
        }));
        let mut engines: Vec<&dyn Engine<DataBundle>> = vec![&platform];
        if let Some(numisona) = &snr.numisona {
            engines.push(numisona);
            engines.push(&plotsona);
            engines.push(&curvasona);
            engines.push(&echometric);
            engines.push(&axonote);
        }
        if let Some(audaxis) = &snr.audaxis {
            engines.push(audaxis);
        }
        Compiler::new(&engines).map_err(|diagnostic| {
            let mut one = sonarithm_core::Diagnostics::new();
            one.push(*diagnostic);
            Error::Spec(one)
        })?;
        Ok(snr)
    }
}

/// Data the caller holds, by ID, for `dataset` sources.
///
/// ```
/// use sonarithm::{Datasets, Format, ReadOptions, Sonarithm, Spec};
///
/// let bundle = sonarithm::read_bytes(b"x,y\n1,2\n2,4\n", Format::Csv, "frame.csv", &ReadOptions::new())?
///     .bundle;
/// let spec = Spec::from_json_str(r#"{ "specVersion": "0.1",
///     "data": { "source": { "kind": "dataset", "id": "main" } },
///     "tracks": [{ "id": "y", "mark": "tone", "channels": { "pitch": { "field": "y" } } }] }"#)?;
/// let compiled = Sonarithm::new().compile_with(&spec, &Datasets::new().with("main", bundle))?;
/// assert_eq!(compiled.score().tracks[0].events.len(), 2);
/// # Ok::<(), sonarithm::Error>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct Datasets(BTreeMap<String, DataBundle>);

impl Datasets {
    /// No datasets.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same datasets with `bundle` under `id`; an existing ID is replaced.
    #[must_use]
    pub fn with(mut self, id: impl Into<String>, bundle: DataBundle) -> Self {
        self.insert(id, bundle);
        self
    }

    /// Adds `bundle` under `id`; an existing ID is replaced.
    pub fn insert(&mut self, id: impl Into<String>, bundle: DataBundle) {
        self.0.insert(id.into(), bundle);
    }

    /// The bundle with `id`.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&DataBundle> {
        self.0.get(id)
    }

    /// The IDs, in order.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
}
