// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The compile pipeline (05 §2): validate and migrate, resolve the source, transform,
//! expand a template (RFC-0004 §2), analyze, encode each track, add context, run the shapers in their fixed order, then
//! stamp the header with provenance.
//!
//! The pipeline is synchronous and deterministic: stages run in a fixed order, tracks in
//! spec order, and every collection in the Score is sorted. Cancellation is checked between
//! stages. In A03 the stages call whatever engines are registered; engines arrive from A06.

use std::collections::BTreeMap;

use serde::Serialize;
use sonarithm_core::diagnostic::{Diagnostic, Diagnostics, SpecPointer};
use sonarithm_core::digest::Sha256Digest;
use sonarithm_core::engine::{
    AnalysisRequest, AnalyzedField, Annotation, Budget, BudgetExceeded, CancelToken,
    CompileContext, CompileError, Engine, InstrumentInfo, MarkKind, Registry, SourceKind,
    SpecFragment, TrackRequest,
};
use sonarithm_core::ids::{AnalyzerId, EngineId, RuleId, TableId, TrackId};
use sonarithm_core::nav::NavTree;
use sonarithm_core::query::ValueKind;
use sonarithm_core::score::{EngineVersion, Score, ScoreHeader, ShaperStage};
use sonarithm_core::units::Seconds;
use sonarithm_spec::data::Source;
use sonarithm_spec::sections::Detector;
use sonarithm_spec::track::ChannelName;
use sonarithm_spec::v02::TemplateRef;
use sonarithm_spec::{Prepared, Spec, Transform, prepare};

use crate::codes;
use crate::registry::build_registry;
use crate::template;

/// What the compiler needs from its data type beyond what engines use.
pub trait CompilerData {
    /// SHA-256 fingerprint of the data (03 §2), recorded in the Score header.
    ///
    /// # Errors
    ///
    /// A diagnostic when the data has no fingerprint; the compile stops with it rather than
    /// record a Score whose data cannot be identified (rule 7, ADR-0013; #511).
    fn fingerprint(&self) -> Result<Sha256Digest, Box<Diagnostic>>;

    /// The scheme that computes [`fingerprint`](Self::fingerprint) (RFC-0008 §6), recorded
    /// beside it. The default, 1, leaves the header as it was before RFC-0008.
    fn fingerprint_scheme(&self) -> u32 {
        sonarithm_core::score::FINGERPRINT_SCHEME_1
    }

    /// Applies the spec's `transform` list (03 §6), located at `at`, and returns the data
    /// layer's diagnostics; `None` when this data type cannot apply transforms, in which
    /// case the compiler warns (`SNR-COMP-022`) and uses the data as loaded.
    ///
    /// # Errors
    ///
    /// The `Some(Err(…))` diagnostic of the first transform that cannot run.
    fn transform(
        &mut self,
        transforms: &[sonarithm_spec::Transform],
        at: &SpecPointer,
    ) -> Option<Result<Diagnostics, Box<Diagnostic>>> {
        let _ = (transforms, at);
        None
    }

    /// The share of rows in each provenance class (03 §4), such as `{"exact": 0.7,
    /// "cv_estimate": 0.3}`, for render manifests. Empty when this data type does not track
    /// provenance.
    fn provenance_mix(&self) -> BTreeMap<String, f64> {
        BTreeMap::new()
    }

    /// The rows a track plays, in play order (RFC-0009 §1): those `filter` keeps, ordered by
    /// the `time` field (or the data's own role-`x` field). `None` when this data type cannot
    /// tell; analyzers then read every row in table order.
    fn play_rows(&self, _filter: Option<&str>, _time: Option<&str>) -> Option<Vec<u64>> {
        None
    }

    /// The rows an audification plays, in play order, each with its place in samples
    /// from the first (RFC-0009 §2): `sonarithm_data::play_positions` for a data bundle.
    /// `None` when this data type cannot tell; the insights of an audification then have no
    /// time of their own.
    fn play_positions(
        &self,
        _filter: Option<&str>,
        _time: Option<&str>,
    ) -> Option<Vec<(u64, f64)>> {
        None
    }

    /// The field a track with no field channel plays (an `audify` track), with `time` the
    /// time field: `sonarithm_data::default_series` for a data bundle. `None` when this data
    /// type cannot tell; such a track is then not analyzed.
    fn default_series(&self, _time: Option<&str>) -> Option<String> {
        None
    }

    /// A field's numbers by table row, for the lint pass's facts (ADR-0032); `None` when
    /// this data type cannot tell or the field is not numeric.
    fn field_numbers(&self, _field: &str) -> Option<std::sync::Arc<[Option<f64>]>> {
        None
    }

    /// How many distinct categories a categorical field has, for the lint pass's facts.
    fn category_count(&self, _field: &str) -> Option<usize> {
        None
    }

    /// A categorical field's labels by row, for the lint pass's facts.
    fn category_labels(&self, _field: &str) -> Option<std::sync::Arc<[Option<String>]>> {
        None
    }

    /// The concept the data's own metadata gives a field, for the lint pass's facts.
    fn field_concept(&self, _field: &str) -> Option<String> {
        None
    }

    /// What the values of `field` in `table` (the primary table for `None`) are, for the
    /// statistics over them (C05-T06); `declared` is the type the spec gives the field.
    /// `None` when this data type cannot tell.
    fn value_kind(
        &self,
        _table: Option<TableId>,
        _field: &str,
        _declared: Option<sonarithm_spec::data::FieldType>,
    ) -> Option<ValueKind> {
        None
    }
}

/// A successful compile.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Compiled {
    /// The Score.
    pub score: Score,
    /// The RFC 8785 canonical spec with defaults applied, for the render manifest.
    pub canonical_spec: String,
    /// Warnings and `Info` diagnostics, in pipeline order.
    pub diagnostics: Diagnostics,
    /// The share of data rows in each provenance class after transforms
    /// ([`CompilerData::provenance_mix`]), for the render manifest.
    pub provenance: BTreeMap<String, f64>,
    /// The navigation tree (05 §8), when a registered context provider builds one
    /// (AUDAXIS). It is not part of the Score and never changes its hash.
    pub nav: Option<NavTree>,
    /// What the values of each series of [`Compiled::nav`] are, by track, for the statistics
    /// over them (C05-T06); empty without a tree. Not part of the Score.
    pub value_kinds: BTreeMap<TrackId, ValueKind>,
    /// The keys of the experimental switches that are on (RFC-0006), sorted, for the
    /// render manifest and the description.
    pub experiments: Vec<String>,
    /// The spec's `instruments` entries that a registered engine plays, as their providers
    /// described them (C04-T04), in name order. Not part of the Score: the host reads each
    /// file and has the provider prepare it before rendering.
    pub instruments: Vec<InstrumentInfo>,
    /// Every analyzer's annotations, in `analysis.detect` order (RFC-0009 §1): with their
    /// field and parameters. Not part of the Score.
    pub annotations: Vec<Annotation>,
}

/// What a Score was compiled from, for callers that describe it afterwards (C05-T05):
/// [`Compiler::compile_with_inputs`] hands it over instead of dropping it.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Inputs<D> {
    /// The spec with its defaults, after its template is expanded. The records of an
    /// `inline` source are taken out: `data` holds them.
    pub spec: Spec,
    /// The data after every transform. Tables no transform touched are shared with the
    /// source; a table a transform made lives as long as this does.
    pub data: D,
}

impl<D: CompilerData> Inputs<D> {
    /// The series the spec's tracks play, as the analyzers get them (RFC-0009 §1).
    #[must_use]
    pub fn analyzed_fields(&self) -> Vec<AnalyzedField> {
        analyzed_fields(&self.spec, &self.data)
    }
}

/// Why a compile produced no Score.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Failure {
    /// The spec or an engine reported errors; all diagnostics so far are included.
    Invalid(Diagnostics),
    /// The compile was cancelled through its [`CancelToken`].
    Cancelled,
}

/// The compiler: a registry of engines and a budget. `D` is the data type its sources
/// produce (ADR-0014).
pub struct Compiler<D> {
    registry: Registry<D>,
    budget: Budget,
}

impl<D: CompilerData> Compiler<D> {
    /// A compiler with `engines`, registered in order, and the default [`Budget`].
    ///
    /// # Errors
    ///
    /// The registration conflict, as an `SNR-COMP-011` … `015` diagnostic.
    pub fn new(engines: &[&dyn Engine<D>]) -> Result<Self, Box<Diagnostic>> {
        Ok(Self {
            registry: build_registry(engines)?,
            budget: Budget::default(),
        })
    }

    /// The same compiler with another budget.
    #[must_use]
    pub fn with_budget(mut self, budget: Budget) -> Self {
        self.budget = budget;
        self
    }

    /// The registry.
    #[must_use]
    pub fn registry(&self) -> &Registry<D> {
        &self.registry
    }

    /// Compiles spec text into a Score.
    ///
    /// # Errors
    ///
    /// [`Failure::Invalid`] with every diagnostic so far, or [`Failure::Cancelled`].
    pub fn compile(&self, spec: &str, cancel: &CancelToken) -> Result<Compiled, Failure> {
        let prepared = prepare(spec, None).map_err(Failure::Invalid)?;
        self.compile_prepared(prepared, cancel)
    }

    /// [`Compiler::compile`] that also hands over the expanded spec and the data, which the
    /// caller then keeps in memory. A caller that only plays the Score uses `compile`.
    ///
    /// # Errors
    ///
    /// As for [`Compiler::compile`].
    pub fn compile_with_inputs(
        &self,
        spec: &str,
        cancel: &CancelToken,
    ) -> Result<(Compiled, Inputs<D>), Failure> {
        let prepared = prepare(spec, None).map_err(Failure::Invalid)?;
        self.run(prepared, cancel, |spec, data| {
            let mut spec = spec.clone();
            if let sonarithm_spec::Source::Inline { values } = &mut spec.data.source {
                *values = Vec::new();
            }
            Inputs { spec, data }
        })
    }

    /// The data a spec's tracks would play: its source, read by the registered engine, with
    /// `transform` applied. Nothing else runs, so the spec may still lack tracks: a host
    /// needs its data to suggest some (C05-T09). A `template` is not expanded.
    ///
    /// # Errors
    ///
    /// As for [`Compiler::compile`], for the source and the transforms.
    pub fn read_data(&self, spec: &str, cancel: &CancelToken) -> Result<D, Failure> {
        let spec = sonarithm_spec::parse(spec).map_err(Failure::Invalid)?;
        let mut run = Run {
            registry: &self.registry,
            cx: CompileContext::new(spec.seed.unwrap_or(0), self.budget, cancel.clone()),
            used: BTreeMap::new(),
            diagnostics: Diagnostics::new(),
        };
        let read = run.resolve_source(&spec).and_then(|mut data| {
            let at = SpecPointer::root().key("transform");
            run.run_transforms(&mut data, &spec.transform, at)?;
            Ok(data)
        });
        read.map_err(|stop| run.failure(stop))
    }

    /// Compiles an already prepared spec (for callers that also need [`Prepared`]).
    ///
    /// # Errors
    ///
    /// As for [`Compiler::compile`].
    pub fn compile_prepared(
        &self,
        prepared: Prepared,
        cancel: &CancelToken,
    ) -> Result<Compiled, Failure> {
        // The data goes with the end of the compile.
        self.run(prepared, cancel, |_, _| ())
            .map(|(compiled, ())| compiled)
    }

    /// Runs the stages; `keep` takes the expanded spec and the data at their end.
    fn run<K>(
        &self,
        prepared: Prepared,
        cancel: &CancelToken,
        keep: impl FnOnce(&Spec, D) -> K,
    ) -> Result<(Compiled, K), Failure> {
        let written = &prepared.spec;
        let spec = &prepared.resolved;
        let experiments = experiments_on(spec);
        let mut diagnostics = prepared.diagnostics.clone();
        diagnostics.extend(experiment_notes(&experiments));
        let mut run = Run {
            registry: &self.registry,
            cx: CompileContext::new(spec.seed.unwrap_or(0), self.budget, cancel.clone()),
            used: BTreeMap::new(),
            diagnostics,
        };
        match run.stages(written, spec, prepared.hash, keep) {
            Ok((
                Finished {
                    score,
                    provenance,
                    nav,
                    value_kinds,
                    annotations,
                    instruments,
                },
                kept,
            )) => {
                let mut diagnostics = run.diagnostics;
                diagnostics.extend(run.cx.take_diagnostics());
                if diagnostics.has_errors() {
                    return Err(Failure::Invalid(diagnostics));
                }
                Ok((
                    Compiled {
                        score,
                        canonical_spec: prepared.canonical,
                        diagnostics,
                        provenance,
                        nav,
                        value_kinds,
                        experiments,
                        annotations,
                        instruments,
                    },
                    kept,
                ))
            }
            Err(stop) => Err(run.failure(stop)),
        }
    }
}

/// What the stages produce.
struct Finished {
    score: Score,
    provenance: BTreeMap<String, f64>,
    nav: Option<NavTree>,
    value_kinds: BTreeMap<TrackId, ValueKind>,
    annotations: Vec<Annotation>,
    instruments: Vec<InstrumentInfo>,
}

/// Why the stages stopped early.
enum Stop {
    Cancelled,
    Error(Box<Diagnostic>),
    /// The errors are already in the run's diagnostics.
    Reported,
}

/// One compile in progress.
struct Run<'a, D> {
    registry: &'a Registry<D>,
    cx: CompileContext,
    /// Engines that contributed, for the header.
    used: BTreeMap<EngineId, EngineVersion>,
    diagnostics: Diagnostics,
}

impl<D: CompilerData> Run<'_, D> {
    /// The failure of a run that stopped, with everything it reported so far.
    fn failure(mut self, stop: Stop) -> Failure {
        let mut diagnostics = self.diagnostics;
        diagnostics.extend(self.cx.take_diagnostics());
        match stop {
            Stop::Cancelled => return Failure::Cancelled,
            Stop::Reported => {}
            Stop::Error(diagnostic) => diagnostics.push(*diagnostic),
        }
        Failure::Invalid(diagnostics)
    }

    /// The stages. `written` is the spec as written, which a template merges with;
    /// `resolved` has its defaults. `keep` gets the expanded spec and the data at the end.
    fn stages<K>(
        &mut self,
        written: &Spec,
        resolved: &Spec,
        spec_hash: Sha256Digest,
        keep: impl FnOnce(&Spec, D) -> K,
    ) -> Result<(Finished, K), Stop> {
        let spec = resolved;
        // Chart corrections (RFC-0004 §6, RFC-0005) are applied by the chart source that
        // reads the chart (PLOTSONA, RFC-0005 amendment 3), before `transform`.
        let mut data = self.resolve_source(spec)?;
        self.run_transforms(
            &mut data,
            &spec.transform,
            SpecPointer::root().key("transform"),
        )?;
        let expanded;
        let spec = match &written.template {
            Some(template) => {
                expanded = self.expand(written, template, &mut data)?;
                &expanded
            }
            None => spec,
        };
        let annotations = self.analyze(spec, &data)?;
        let mut header = ScoreHeader::new(
            spec.spec_version,
            spec.mode.unwrap_or(sonarithm_spec::Mode::Analysis).into(),
            spec.seed.unwrap_or(0),
        );
        header.spec_hash = spec_hash;
        header.data_fingerprint = data.fingerprint().map_err(Stop::Error)?;
        header.data_fingerprint_scheme = data.fingerprint_scheme();
        let mut score = Score::new(header);
        self.encode(spec, &data, &annotations, &mut score)?;
        // Insight markers (RFC-0009 §2), timed on the encoded data tracks. They are added
        // before the context providers so ECHOMETRIC's cue track can read them; no shaper
        // moves time, so they are the times "after the shapers" the RFC names.
        score.markers = crate::markers::insight_markers(spec, &data, &score, &annotations);
        // The context providers see how long the data plays: SONOTRACE's monitoring bed is
        // that long (F-262). Their own events may then lengthen the Score.
        score.header.duration = duration(&score);
        self.add_context(spec, &data, &annotations, &mut score)?;
        score.header.duration = duration(&score);
        self.cx
            .check_duration(score.header.duration)
            .map_err(|error| too_long(spec, score.header.duration, error))?;
        self.shape(spec, &mut score)?;
        // RFC-0009 §2: the markers were added before the shapers, so a shaper that moved
        // events in time had to move them too (the `Shaper` contract). `score.check` below
        // enforces this in every build; this names the cause in a debug build.
        debug_assert!(
            markers_inside(&score),
            "a shaper moved events but not the markers (RFC-0009 §2)"
        );
        let instruments = self.instruments(spec, &score)?;
        score.header.engines.clone_from(&self.used);
        // The lowest IR version that can read the Score (RFC-0007 §4).
        score.header.ir_version = score.required_ir_version();
        // 05 §4.2: invariants are checked after every compile. A violation is an engine bug.
        if let Err(violation) = score.check() {
            debug_assert!(false, "compiled Score breaks an invariant: {violation}");
            return Err(Stop::Error(Box::new(Diagnostic::new(
                &codes::INVARIANT_BROKEN,
                format!(
                    "The compiled Score breaks an invariant ({violation}). This is an engine bug; please report it."
                ),
            ))));
        }
        // The lint pass reads the finished Score and records nothing in it (ADR-0032).
        self.lint(spec, &data, &score, &annotations)?;
        let nav = self.navigate(spec, &score, &data, &annotations)?;
        let value_kinds = nav
            .as_ref()
            .map(|tree| crate::kinds::of_series(spec, tree, &data))
            .unwrap_or_default();
        let finished = Finished {
            provenance: data.provenance_mix(),
            score,
            nav,
            value_kinds,
            annotations,
            instruments,
        };
        Ok((finished, keep(spec, data)))
    }

    /// Applies `transforms`, located at `at`, to `data`.
    fn run_transforms(
        &mut self,
        data: &mut D,
        transforms: &[Transform],
        at: SpecPointer,
    ) -> Result<(), Stop> {
        if transforms.is_empty() {
            return Ok(());
        }
        match data.transform(transforms, &at) {
            Some(Ok(diagnostics)) => self.diagnostics.extend(diagnostics),
            Some(Err(diagnostic)) => return Err(Stop::Error(diagnostic)),
            // Reported, never dropped silently.
            None => self.diagnostics.push(
                Diagnostic::new(
                    &codes::TRANSFORMS_NOT_APPLIED,
                    "This compiler's data type cannot apply `transform`; the data is used as loaded.",
                )
                .at(at),
            ),
        }
        self.cx.check_cancelled().map_err(stop)
    }

    /// Expands `template` against `data` (RFC-0004 §2) and returns the merged spec with
    /// its defaults. A computed source replaces `data`; the template's transforms then run.
    fn expand(
        &mut self,
        written: &Spec,
        template: &TemplateRef,
        data: &mut D,
    ) -> Result<Spec, Stop> {
        let registry = self.registry;
        let Some((engine, provider)) = registry.template(&template.id) else {
            let known: Vec<&str> = registry.templates().map(|(id, _)| id).collect();
            return Err(Stop::Error(Box::new(template::unknown(template, &known))));
        };
        self.use_engine(&engine.clone());
        let request = fragment(SpecPointer::root().key("template"), template)?;
        let expansion = provider
            .expand(&request, data, &mut self.cx)
            .map_err(stop)?;
        let merged = template::merge(written, template, &expansion).map_err(Stop::Error)?;
        for diagnostic in merged.diagnostics {
            self.diagnostics.push(diagnostic);
        }
        let prepared = match sonarithm_spec::prepare::prepare_value(merged.value, None) {
            Ok(prepared) => prepared,
            Err(diagnostics) => {
                self.report_new(&diagnostics);
                return Err(Stop::Reported);
            }
        };
        self.report_new(&prepared.diagnostics);
        if merged.computed_source {
            *data = self.resolve_source(&prepared.resolved)?;
        }
        self.run_transforms(
            data,
            &merged.transforms,
            SpecPointer::root().key("template"),
        )?;
        Ok(prepared.resolved)
    }

    /// Adds the diagnostics not already reported (the merged spec repeats the warnings of
    /// the sections written in the spec).
    fn report_new(&mut self, diagnostics: &Diagnostics) {
        for diagnostic in diagnostics {
            if !self.diagnostics.iter().any(|seen| seen == diagnostic) {
                self.diagnostics.push(diagnostic.clone());
            }
        }
    }

    /// Resolves `data.source` through the registered source for its kind.
    fn resolve_source(&mut self, spec: &Spec) -> Result<D, Stop> {
        let registry = self.registry;
        let at = SpecPointer::root().key("data").key("source");
        let kind = source_kind(&spec.data.source);
        let (engine, source) = registry.source(kind).ok_or_else(|| {
            unavailable(
                &format!("Reading `{kind}` sources"),
                source_owner(kind),
                at.clone(),
            )
        })?;
        self.use_engine(&engine.clone());
        let request = fragment(at, &spec.data.source)?;
        let data = source.ingest(&request, &mut self.cx).map_err(stop)?;
        self.cx.check_cancelled().map_err(stop)?;
        Ok(data)
    }

    /// Runs the detectors of `analysis.detect` in order.
    fn analyze(&mut self, spec: &Spec, data: &D) -> Result<Vec<Annotation>, Stop> {
        let registry = self.registry;
        let mut annotations = Vec::new();
        let Some(analysis) = spec.analysis.as_ref().filter(|a| !a.detect.is_empty()) else {
            // No detector: no rows are gathered for one (RFC-0009 §1).
            return Ok(annotations);
        };
        let at = SpecPointer::root().key("analysis");
        let params = fragment(at.clone(), analysis)?;
        let fields = analyzed_fields(spec, data);
        let request = AnalysisRequest::new(&params, &fields);
        for (index, detector) in analysis.detect.iter().enumerate() {
            let id = AnalyzerId::from_static(detector_id(*detector));
            let (engine, analyzer) = registry.analyzer(&id).ok_or_else(|| {
                let at = at.key("detect").index(index);
                unavailable(
                    &format!("The `{id}` detector"),
                    detector_owner(*detector),
                    at,
                )
            })?;
            self.use_engine(&engine.clone());
            annotations.extend(
                analyzer
                    .analyze(data, &request, &mut self.cx)
                    .map_err(stop)?,
            );
        }
        self.cx.check_cancelled().map_err(stop)?;
        Ok(annotations)
    }

    /// Encodes each track in spec order.
    fn encode(
        &mut self,
        spec: &Spec,
        data: &D,
        annotations: &[Annotation],
        score: &mut Score,
    ) -> Result<(), Stop> {
        let registry = self.registry;
        for (index, track) in spec.tracks.iter().enumerate() {
            let at = SpecPointer::root().key("tracks").index(index);
            let mark = MarkKind::from(track.mark);
            let wanted = track
                .engine
                .as_ref()
                .map(|engine| EngineId::new(engine.clone()));
            let (engine, encoder) = registry.encoder(mark, wanted.as_ref()).ok_or_else(|| {
                let owner = wanted
                    .as_ref()
                    .map_or_else(|| mark_owner(mark).to_owned(), ToString::to_string);
                unavailable(&format!("Encoding `{mark}` marks"), &owner, at.clone())
            })?;
            self.use_engine(&engine.clone());
            let request = track_request(spec, track, mark, at)?;
            let output = encoder
                .encode(&request, data, annotations, &mut self.cx)
                .map_err(stop)?;
            self.charge(output.events.len())?;
            score.tracks.push(output);
            self.cx.check_cancelled().map_err(stop)?;
        }
        Ok(())
    }

    /// Adds the context tracks (AUDAXIS), or warns that none can be added.
    fn add_context(
        &mut self,
        spec: &Spec,
        data: &D,
        annotations: &[Annotation],
        score: &mut Score,
    ) -> Result<(), Stop> {
        let registry = self.registry;
        if spec.context.is_none() {
            return Ok(());
        }
        let at = SpecPointer::root().key("context");
        let providers: Vec<_> = registry.context_providers().collect();
        // #434: the warning is about the `context` cues, so only a provider that serves them
        // counts; function cues or a monitoring soundscape do not.
        if !providers
            .iter()
            .any(|(_, provider)| provider.serves_context_cues())
        {
            self.diagnostics.push(
                Diagnostic::new(
                    &codes::CONTEXT_UNAVAILABLE,
                    "Context cues (ticks, reference tone, legend, earcons) are not available: no engine that provides them (AUDAXIS) is registered in this build.",
                )
                .at(at),
            );
        }
        // The whole resolved spec (pointer ""): context cues depend on the tracks, the
        // substrate and the field semantics as well as `context` (05 §3).
        let params = fragment(SpecPointer::root(), spec)?;
        for (engine, provider) in providers {
            let tracks = provider
                .context_tracks(&params, score, data, annotations, &mut self.cx)
                .map_err(stop)?;
            // #434: the header lists engines that contributed content, so a provider is
            // recorded only when it adds a track.
            if !tracks.is_empty() {
                self.use_engine(&engine.clone());
            }
            for track in tracks {
                self.charge(track.events.len())?;
                score.tracks.push(track);
            }
        }
        self.cx.check_cancelled().map_err(stop)
    }

    /// The navigation tree of the finished Score: the first one a context provider builds
    /// (05 §8). Building it records no engine in the header, because the tree is not part
    /// of the Score.
    fn navigate(
        &mut self,
        spec: &Spec,
        score: &Score,
        data: &D,
        annotations: &[Annotation],
    ) -> Result<Option<NavTree>, Stop> {
        let registry = self.registry;
        let mut providers = registry.context_providers().peekable();
        if providers.peek().is_none() {
            return Ok(None);
        }
        let whole = fragment(SpecPointer::root(), spec)?;
        for (_, provider) in providers {
            let tree = provider
                .nav_tree(&whole, score, data, annotations, &mut self.cx)
                .map_err(stop)?;
            if tree.is_some() {
                self.cx.check_cancelled().map_err(stop)?;
                return Ok(tree);
            }
        }
        Ok(None)
    }

    /// Runs the shapers in their fixed order; quantization only in Presentation (SDR-10).
    fn shape(&mut self, spec: &Spec, score: &mut Score) -> Result<(), Stop> {
        let registry = self.registry;
        for (stage, engine, shaper) in registry.shapers() {
            let presentation = spec.mode == Some(sonarithm_spec::Mode::Presentation);
            if stage == ShaperStage::Quantize && !presentation {
                continue;
            }
            self.use_engine(&engine.clone());
            shaper.shape(score, &mut self.cx).map_err(stop)?;
            score.header.shapers.push(stage);
            self.cx.check_cancelled().map_err(stop)?;
        }
        Ok(())
    }

    /// Runs every linter, in registration order, on the finished Score (ADR-0032). No
    /// linter is recorded in the Score: neither its engine nor a shaper stage.
    fn lint(
        &mut self,
        spec: &Spec,
        data: &D,
        score: &Score,
        annotations: &[sonarithm_core::engine::Annotation],
    ) -> Result<(), Stop> {
        let registry = self.registry;
        if registry.linters().next().is_none() {
            return Ok(());
        }
        let config = crate::lint::config(spec);
        let tracks = crate::lint::tracks(spec);
        let fields = crate::lint::fields(spec, data);
        let input =
            sonarithm_core::lint::LintInput::new(score, &config, annotations, &tracks, &fields)
                .with_static_reference(crate::lint::static_reference(spec));
        for (_, linter) in registry.linters() {
            linter.lint(&input, &mut self.cx).map_err(stop)?;
            self.cx.check_cancelled().map_err(stop)?;
        }
        Ok(())
    }

    /// Checks the spec's `instruments` entries with the voice providers of their kinds, and
    /// each track that plays one (C04-T04). Reports `SNR-COMP-038` for a kind no engine
    /// plays and `SNR-COMP-035` for a name that hides a built-in preset. Never changes the
    /// Score; a provider that checks an entry is recorded in the header.
    fn instruments(&mut self, spec: &Spec, score: &Score) -> Result<Vec<InstrumentInfo>, Stop> {
        let registry = self.registry;
        let mut found = Vec::with_capacity(spec.instruments.len());
        for (name, definition) in &spec.instruments {
            let at = SpecPointer::root().key("instruments").key(name);
            let fragment = fragment(at.clone(), definition)?;
            let kind = serde_json::to_value(definition)
                .ok()
                .and_then(|value| {
                    value
                        .get("kind")
                        .and_then(|k| k.as_str().map(str::to_owned))
                })
                .unwrap_or_default();
            let Some((engine, provider)) = registry.voice_provider(&kind) else {
                self.diagnostics.push(
                    Diagnostic::new(
                        &codes::NO_VOICE_PROVIDER,
                        format!(
                            "No engine in this build plays `{kind}` instruments, so tracks that name `{name}` play the mallet preset."
                        ),
                    )
                    .at(at),
                );
                continue;
            };
            self.use_engine(&engine.clone());
            let info = provider
                .check(name, &fragment, &mut self.cx)
                .map_err(stop)?;
            if provider.is_builtin(name) {
                self.diagnostics.push(
                    Diagnostic::new(
                        &codes::INSTRUMENT_HIDES_PRESET,
                        format!(
                            "The instrument `{name}` defined here hides the built-in preset of the same name."
                        ),
                    )
                    .at(at),
                );
            }
            for (index, track) in score.tracks.iter().enumerate() {
                if track.instrument.0 == *name {
                    provider
                        .check_track(&info, track, index, &mut self.cx)
                        .map_err(stop)?;
                }
            }
            self.cx.check_cancelled().map_err(stop)?;
            found.push(info);
        }
        Ok(found)
    }

    fn use_engine(&mut self, engine: &EngineId) {
        if let Some(manifest) = self
            .registry
            .engines()
            .find(|manifest| &manifest.id == engine)
        {
            self.used.insert(engine.clone(), manifest.version.clone());
        }
    }

    fn charge(&mut self, events: usize) -> Result<(), Stop> {
        let events = u64::try_from(events).unwrap_or(u64::MAX);
        self.cx.charge_events(events).map_err(stop)
    }
}

/// The keys of the known experimental switches the spec turns on, sorted (RFC-0006 §1).
fn experiments_on(spec: &Spec) -> Vec<String> {
    spec.experimental
        .as_ref()
        .map(|block| block.on().into_iter().map(str::to_owned).collect())
        .unwrap_or_default()
}

/// One `SNR-COMP-037` Info per switch that is on, naming it and its evidence (RFC-0006 §4).
fn experiment_notes(experiments: &[String]) -> Vec<Diagnostic> {
    experiments
        .iter()
        .filter_map(|key| sonarithm_spec::experimental::experiment(key))
        .map(|experiment| {
            let mut diagnostic = Diagnostic::new(
                &codes::EXPERIMENT_ON,
                format!(
                    "Experimental: {} ({}, not yet backed by evidence).",
                    experiment.summary,
                    experiment.evidence.join(", ")
                ),
            )
            .at(SpecPointer::root().key("experimental").key(experiment.key));
            diagnostic.rules = experiment
                .evidence
                .iter()
                .copied()
                .filter(|id| id.starts_with("SDR-") || id.starts_with("A11Y-"))
                .map(RuleId::from_static)
                .collect();
            diagnostic
        })
        .collect()
}

/// The request for one track: the track, the substrate, the declared field semantics,
/// the missing-value treatment, the mode and the experiments that are on.
fn track_request(
    spec: &Spec,
    track: &sonarithm_spec::TrackSpec,
    mark: MarkKind,
    at: SpecPointer,
) -> Result<TrackRequest, Stop> {
    let root = SpecPointer::root();
    let mode = spec.mode.unwrap_or(sonarithm_spec::Mode::Analysis).into();
    let mut request = TrackRequest::new(TrackId::new(track.id.clone()), mark, fragment(at, track)?)
        .with_mode(mode)
        .with_experiments(experiments_on(spec).into_iter().collect());
    if let Some(substrate) = &spec.substrate {
        request = request.with_substrate(fragment(root.key("substrate"), substrate)?);
    }
    if !spec.data.fields.is_empty() {
        let at = root.key("data").key("fields");
        request = request.with_fields(fragment(at, &spec.data.fields)?);
    }
    if let Some(missing) = &spec.data.missing {
        let at = root.key("data").key("missing");
        request = request.with_missing(fragment(at, missing)?);
    }
    Ok(request)
}

/// Converts a capability error into a stop reason.
fn stop(error: CompileError) -> Stop {
    match error {
        CompileError::Cancelled => Stop::Cancelled,
        CompileError::Diagnostic(diagnostic) => Stop::Error(diagnostic),
        error @ CompileError::Binding { .. } => Stop::Error(Box::new(
            template::binding_diagnostic(&error)
                .unwrap_or_else(|| Diagnostic::new(&codes::INVALID_BINDING, format!("{error}."))),
        )),
        CompileError::Budget(exceeded) => Stop::Error(Box::new(Diagnostic::new(
            &codes::BUDGET_EXCEEDED,
            format!("Compilation stopped: {exceeded}. Use less data."),
        ))),
        other => Stop::Error(Box::new(Diagnostic::new(
            &codes::INVARIANT_BROKEN,
            format!("{other}."),
        ))),
    }
}

/// The reason that a sound of `duration` is too long, in words that a listener can use: how
/// long it would be, and the limit (F-324). What to do about it is the code's help, because
/// that depends on where the spec was made. It points at the spec's time, where the pace is.
fn too_long(spec: &Spec, duration: Seconds, error: CompileError) -> Stop {
    let CompileError::Budget(BudgetExceeded::Duration { limit }) = error else {
        return stop(error);
    };
    let message = if duration.0.is_finite() {
        format!(
            "The sound would last {}; the longest is {}.",
            length(duration, Some(limit)),
            length(limit, None)
        )
    } else {
        "The sound would have no end.".to_owned()
    };
    let mut diagnostic = Diagnostic::new(&codes::BUDGET_EXCEEDED, message);
    if spec.substrate.is_some() {
        diagnostic = diagnostic.at(SpecPointer::root().key("substrate").key("time"));
    }
    Stop::Error(Box::new(diagnostic))
}

/// A length of time in hours, minutes or seconds, whichever is the longest unit that fits,
/// with one decimal below 100. One just over the `limit` is rounded up, so that it does not
/// read as long as the limit.
fn length(duration: Seconds, limit: Option<Seconds>) -> String {
    let (size, unit) = match duration.0 {
        s if s >= 3_600.0 => (3_600.0, "hour"),
        s if s >= 60.0 => (60.0, "minute"),
        _ => (1.0, "second"),
    };
    let count = duration.0 / size;
    let steps = if count < 100.0 { 10.0 } else { 1.0 };
    let mut rounded = (count * steps).round() / steps;
    if limit.is_some_and(|limit| rounded * size <= limit.0) {
        rounded = (count * steps).ceil() / steps;
    }
    let plural = if (rounded - 1.0).abs() < 1e-9 {
        ""
    } else {
        "s"
    };
    format!("{rounded} {unit}{plural}")
}

/// The end of the last event, or zero.
fn duration(score: &Score) -> Seconds {
    let end = score
        .tracks
        .iter()
        .flat_map(|track| &track.events)
        .map(|event| match event {
            sonarithm_core::score::ScoreEvent::Note(note) => note.t.0 + note.dur.0,
            sonarithm_core::score::ScoreEvent::Glide(glide) => glide.t1.0,
            sonarithm_core::score::ScoreEvent::Audify(audify) => audify.t.0 + audify.duration().0,
            other => other.start().0,
        })
        .fold(0.0, f64::max);
    Seconds(end)
}

fn fragment<T: Serialize + ?Sized>(at: SpecPointer, value: &T) -> Result<SpecFragment, Stop> {
    SpecFragment::new(at.clone(), value).map_err(|err| {
        Stop::Error(Box::new(
            Diagnostic::new(&codes::INVARIANT_BROKEN, format!("{err}.")).at(at),
        ))
    })
}

fn unavailable(what: &str, owner: &str, at: SpecPointer) -> Stop {
    Stop::Error(Box::new(
        Diagnostic::new(
            &codes::ENGINE_NOT_AVAILABLE,
            format!("{what} needs `{owner}`, which is not available in this build."),
        )
        .at(at),
    ))
}

fn source_kind(source: &Source) -> SourceKind {
    match source {
        Source::Inline { .. } => SourceKind::Inline,
        Source::Chart { .. } => SourceKind::Chart,
        Source::Function { .. } => SourceKind::Function,
        Source::Stream { .. } => SourceKind::Stream,
        Source::Dataset { .. } => SourceKind::Dataset,
        _ => SourceKind::File,
    }
}

/// Who provides each source kind (07 summary matrix).
fn source_owner(kind: SourceKind) -> &'static str {
    match kind {
        SourceKind::Chart => "plotsona",
        SourceKind::Function => "curvasona",
        SourceKind::Stream => "sonotrace",
        _ => "the platform data layer",
    }
}

/// The default encoder engine of each mark (07 summary matrix).
fn mark_owner(mark: MarkKind) -> &'static str {
    match mark {
        MarkKind::Grain => "tonalens",
        MarkKind::Audify => "curvasona",
        MarkKind::Model => "resonum",
        MarkKind::Sample => "the platform sample player",
        _ => "numisona",
    }
}

fn detector_id(detector: Detector) -> &'static str {
    match detector {
        Detector::Extrema => "extrema",
        Detector::Outliers => "outliers",
        Detector::Changepoints => "changepoints",
        Detector::Periodicity => "periodicity",
        Detector::TrendSegments => "trend-segments",
        _ => "critical-points",
    }
}

/// The series the spec's tracks play (RFC-0009 §1), one per track that maps a field: its
/// pitch field, else its first channel mapped to a field other than timbre (nominal,
/// SDR-25), over the rows it plays in play order. The time field is chosen as the encoders
/// choose it: the substrate's, else the spec's field with role `x`, else the data's own.
fn analyzed_fields<D: CompilerData>(spec: &Spec, data: &D) -> Vec<AnalyzedField> {
    let time = time_field(spec);
    let mut fields: Vec<AnalyzedField> = Vec::new();
    for track in &spec.tracks {
        let present = track.channels.present();
        let pitch = present
            .iter()
            .find(|(name, _)| *name == ChannelName::Pitch)
            .and_then(|(_, channel)| channel.field.as_ref());
        let main = pitch.or_else(|| {
            present
                .iter()
                .filter(|(name, _)| *name != ChannelName::Timbre)
                .find_map(|(_, channel)| channel.field.as_ref())
        });
        // An `audify` track plays the data's default series, which its encoder chooses the
        // same way, whatever its channels carry: a `loudness` field shapes the level, not
        // the waveform (#506 review).
        let field = if track.mark == sonarithm_spec::track::Mark::Audify {
            let Some(field) = data.default_series(time.as_deref()) else {
                continue;
            };
            field
        } else {
            let Some(field) = main else { continue };
            field.clone()
        };
        let filter = track.filter.as_ref().map(|f| f.expr.as_str());
        let rows = data.play_rows(filter, time.as_deref());
        fields.push(AnalyzedField::new(
            field,
            TrackId::new(track.id.clone()),
            rows,
        ));
    }
    fields
}

/// Whether every marker lies inside the Score: from 0 to its duration, in time order.
fn markers_inside(score: &Score) -> bool {
    let duration = score.header.duration.0;
    score
        .markers
        .iter()
        .all(|m| (0.0..=duration).contains(&m.t.0))
        && score.markers.windows(2).all(|w| w[0].t.0 <= w[1].t.0)
}

/// The time field as the spec names it: the substrate's, else the spec's field with role
/// `x`. `None` leaves the choice to the data (`play_rows`, `default_series`).
pub(crate) fn time_field(spec: &Spec) -> Option<String> {
    spec.substrate
        .as_ref()
        .and_then(|s| s.time.as_ref())
        .and_then(|t| t.field.clone())
        .or_else(|| {
            spec.data
                .fields
                .iter()
                .find(|(_, field)| field.role == Some(sonarithm_spec::data::Role::X))
                .map(|(name, _)| name.clone())
        })
}

/// The analyzer IDs of the spec's ECHOMETRIC detectors, the ones that get insight markers
/// (RFC-0009 §2; CURVASONA's `critical-points` does not, Unresolved question 1).
pub(crate) fn echometric_detectors(spec: &Spec) -> Vec<&'static str> {
    spec.analysis
        .as_ref()
        .map(|analysis| {
            analysis
                .detect
                .iter()
                .filter(|d| detector_owner(**d) == "echometric")
                .map(|d| detector_id(*d))
                .collect()
        })
        .unwrap_or_default()
}

fn detector_owner(detector: Detector) -> &'static str {
    if detector == Detector::CriticalPoints {
        "curvasona"
    } else {
        "echometric"
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use sonarithm_core::testing::valid_score;

    use sonarithm_core::units::Seconds;

    use super::{analyzed_fields, duration, length, markers_inside};

    /// Data with no rows of its own, for the analyzed-field rule.
    struct NoRows;

    impl super::CompilerData for NoRows {
        fn fingerprint(
            &self,
        ) -> Result<sonarithm_core::digest::Sha256Digest, Box<sonarithm_core::diagnostic::Diagnostic>>
        {
            Ok(sonarithm_core::digest::Sha256Digest::ZERO)
        }

        fn transform(
            &mut self,
            _transforms: &[sonarithm_spec::Transform],
            _at: &sonarithm_core::diagnostic::SpecPointer,
        ) -> Option<
            Result<
                sonarithm_core::diagnostic::Diagnostics,
                Box<sonarithm_core::diagnostic::Diagnostic>,
            >,
        > {
            None
        }
    }

    /// RFC-0009 §2 and the `Shaper` contract: the compiler's check that a shaper left every
    /// marker inside the Score, in time order.
    #[test]
    fn rfc_0009_markers_must_stay_inside_the_score() {
        use sonarithm_core::score::{Marker, MarkerKind, Mode, Score, ScoreHeader, SpecVersion};
        use sonarithm_core::units::Seconds;
        let mut score = Score::new(ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 0));
        score.header.duration = Seconds(4.0);
        score.markers = vec![
            Marker::new(Seconds(1.0), MarkerKind::Insight, "maximum"),
            Marker::new(Seconds(3.0), MarkerKind::Insight, "outlier"),
        ];
        assert!(markers_inside(&score));
        // A marker past the end, or out of order, is caught.
        score.markers[1].t = Seconds(5.0);
        assert!(!markers_inside(&score));
        score.markers[1].t = Seconds(0.5);
        assert!(!markers_inside(&score), "out of order");
    }

    /// RFC-0009 §1: one series per track that maps a field, its pitch field, else its first
    /// non-timbre field, in spec order; a track with no field adds nothing. Two tracks of one
    /// field are two series (each plays its own rows).
    #[test]
    fn rfc_0009_analyzed_fields_follow_the_tracks() {
        let spec = sonarithm_spec::parse(
            r#"{
                "specVersion": "0.1",
                "data": { "source": { "kind": "inline", "values": [{ "t": 1, "a": 2, "b": 3, "c": "x" }] } },
                "tracks": [
                    { "id": "one", "mark": "tone", "channels": { "pitch": { "field": "a" }, "loudness": { "field": "b" } } },
                    { "id": "two", "mark": "tone", "channels": { "timbre": { "field": "c" }, "duration": { "field": "b" } } },
                    { "id": "three", "mark": "tone", "channels": { "pitch": { "field": "a" } } },
                    { "id": "four", "mark": "tone", "channels": { "pitch": { "value": 60 } } }
                ]
            }"#,
        )
        .expect("the spec parses");
        let fields: Vec<(String, String, Option<Vec<u64>>)> = analyzed_fields(&spec, &NoRows)
            .into_iter()
            .map(|f| (f.field, f.track.as_str().to_owned(), f.rows))
            .collect();
        assert_eq!(
            fields,
            [
                ("a".to_owned(), "one".to_owned(), None),
                ("b".to_owned(), "two".to_owned(), None),
                ("a".to_owned(), "three".to_owned(), None),
            ]
        );
    }

    proptest! {
        /// The header duration the compiler stamps covers every event of any valid Score,
        /// and never exceeds what the Score's own invariant allows. Uses core's shared
        /// strategies through `test-support` (#121).
        #[test]
        fn computed_duration_covers_every_event(score in valid_score()) {
            let computed = duration(&score);
            prop_assert!(computed.0 <= score.header.duration.0);
            for event in score.tracks.iter().flat_map(|track| &track.events) {
                prop_assert!(event.start().0 <= computed.0);
            }
        }
    }

    /// F-324: a length reads in the longest unit that fits, and a sound over the limit never
    /// reads as long as the limit.
    #[test]
    fn f_324_a_length_reads_in_hours_minutes_or_seconds() {
        let limit = Seconds(6.0 * 3_600.0);
        let over = |s: f64| length(Seconds(s), Some(limit));
        // 87,672 hours at 3 a second.
        assert_eq!(over(29_224.0), "8.1 hours");
        assert_eq!(over(21_600.25), "6.1 hours");
        assert_eq!(over(1_000.0 * 3_600.0 + 1.0), "1000 hours");
        assert_eq!(length(limit, None), "6 hours");
        assert_eq!(length(Seconds(3_600.0), None), "1 hour");
        assert_eq!(length(Seconds(60.0), None), "1 minute");
        assert_eq!(length(Seconds(0.5), None), "0.5 seconds");
    }
}
