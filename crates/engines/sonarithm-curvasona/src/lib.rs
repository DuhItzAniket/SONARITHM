// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! CURVASONA, SONARITHM's function engine (07 CURVASONA; C03).
//!
//! A spec's `{"kind": "function", "expr": …, "domain": [min, max]}` source becomes a table
//! with the fields `x`, `y` and `dy` (the first derivative, RFC-0001 Q17), every row of
//! provenance `synthetic` (03 §4). The expression is untrusted input (12 §6): it is read by
//! the [`expr`] facade under [`Budgets`] with a closed set of names, and evaluated and
//! differentiated by exmex behind that facade. evalexpr is never used (AGPL, banned in
//! `deny.toml`).
//!
//! | Module | Responsibility |
//! |---|---|
//! | [`expr`] | The expression language: parsing, limits, the sandboxed variable set, symbolic derivatives; exmex evaluation |
//! | [`sample`] | The sample grid of a domain (`samples` or `step`) under the sample budget |
//! | [`scan`] | Poles, holes, jumps, undefined spans and off-screen spans, found from the expression's guards |
//! | [`critical`] | Zeros, extrema, inflections and horizontal asymptotes; the `critical-points` analyzer's annotations |
//! | [`audify`] | The `audify` mark: the SDR-31 speed-up calculator and the audification encoder (RFC-0007 §3) |
//! | [`cues`] | The `curvasona.cues` context track: critical points as earcons or speech (RFC-0007) |
//! | [`suite`] | The 40-curve suite with analytically known features |
//! | [`codes`] | Diagnostic codes `SNR-ENG-400` to `499` |
//! | engine | The `function` source |
//!
//! Like every engine it depends only on core, spec and data (02 §3), and it builds for
//! `wasm32-unknown-unknown`.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod audify;
pub mod codes;
pub mod critical;
pub mod cues;
pub mod expr;
pub mod sample;
pub mod scan;
pub mod suite;
#[cfg(test)]
mod tests;
mod work;

use std::collections::BTreeMap;
use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, RecordBatch};
use arrow_schema::{DataType, Field, Schema};
use sonarithm_core::engine::{
    AnalysisRequest, Analyzer, Annotation, CompileContext, CompileError, Engine, EngineManifest,
    Registrar, RegistryError, Source, SourceKind, SpecFragment,
};
use sonarithm_core::{
    AnalyzerId, Diagnostic, EngineId, EngineVersion, Provenance, ProvenanceClass, RowRange, RuleId,
    TableId,
};
use sonarithm_data::bundle::SourceKind as DataSourceKind;
use sonarithm_data::provenance::with_provenance;
use sonarithm_data::{
    BundleId, DataBundle, DataError, FieldMeta, FieldType, Role, RowProvenance, SourceDescriptor,
    Table,
};

pub use critical::{Calculus, Feature, FeatureKind, Samples, SearchBudget};
pub use expr::{Expr, ExprError, Limits, NoDerivative};
pub use sample::Grid;
pub use scan::{Approach, Scan, ScanBudget, Singularity, SingularityKind, Span};
pub use work::{Reason, Stop};

/// The engine ID.
pub const ENGINE: EngineId = EngineId::from_static("curvasona");

/// The table ID of a sampled function in its bundle.
pub const FUNCTION_TABLE: TableId = TableId(0);

/// The function table's value field, the one series its critical points are about.
const Y_FIELD: &str = "y";

/// The extractor name recorded in the bundle's source descriptor.
pub const EXTRACTOR: &str = "sonarithm-curvasona/function";

/// The `critical-points` analyzer (A11Y-28).
pub const CRITICAL_POINTS: AnalyzerId = AnalyzerId::from_static("critical-points");

/// Table metadata: the function's expression in canonical form, so the analyzer can
/// recompute its features from the table (C03-T03).
pub const META_EXPR: &str = "snr.function.expr";

/// Table metadata: the function's `variables`, as a JSON object.
pub const META_VARIABLES: &str = "snr.function.variables";

/// Table metadata: the grid the function was sampled on, as `{"domain": [min, max]}` with
/// `samples` or `step`. The table has more rows than that, one at each feature, and a search
/// at all of them can end at another place or see another list. So the analyzer searches the
/// grid again (F-316). Not an `snr.*` key, because those are part of the data's fingerprint,
/// and this says nothing about the data.
const META_GRID: &str = "sonarithm.function.grid";

/// Limits for one function source. Engineering safety limits, not research defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budgets {
    /// The expression's limits.
    pub expr: Limits,
    /// The most samples a domain may be split into.
    pub max_samples: usize,
    /// The most work that sampling the expression and its derivative may take, in nodes
    /// ([`Expr::work`]). A source that needs more is refused: a sample the person asked for is
    /// never left out.
    pub max_sampling_work: u64,
    /// The limits of the scan for poles, holes, jumps and undefined spans.
    pub scan: ScanBudget,
    /// The limits of the search for zeros, extrema and inflections.
    pub search: SearchBudget,
}

impl Budgets {
    /// [`Limits::DEFAULT`], 100 000 samples, 300 000 000 nodes for them (at most about 1.2 s on
    /// HW-01), and the defaults of the scan and the search. Chosen from measurements so that
    /// ordinary functions lose nothing at 100 000 samples and the worst expression found stays
    /// near two seconds (INFER, F-316).
    pub const DEFAULT: Self = Self {
        expr: Limits::DEFAULT,
        max_samples: 100_000,
        max_sampling_work: 300_000_000,
        scan: ScanBudget::DEFAULT,
        search: SearchBudget::DEFAULT,
    };
}

impl Default for Budgets {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// How `dy` was computed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Derivative {
    /// From the symbolic derivative.
    Symbolic,
    /// From central differences, and why.
    Numeric(NoDerivative),
}

/// A sampled function: its table and how it was made.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Sampled {
    /// The bundle holding the table `x`, `y`, `dy` (provenance `synthetic`).
    pub bundle: DataBundle,
    /// The parsed expression.
    pub expr: Expr,
    /// How `dy` was computed.
    pub derivative: Derivative,
    /// The number of rows whose `y` is undefined.
    pub undefined: usize,
    /// The poles, holes, jumps and undefined spans (C03-T02).
    pub scan: Scan,
    /// Every feature, critical points included (C03-T03).
    pub features: Vec<Feature>,
    /// Non-error diagnostics, such as a numerical derivative or undefined samples.
    pub diagnostics: Vec<Diagnostic>,
}

/// A function source as the spec writes it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FunctionSpec {
    /// The expression in `x`.
    pub expr: String,
    /// `[min, max]` of `x`.
    pub domain: [f64; 2],
    /// The number of samples; default 1000 (RFC-0001 §4).
    pub samples: Option<u32>,
    /// The sampling step, instead of `samples`.
    pub step: Option<f64>,
    /// Named constants.
    pub variables: BTreeMap<String, f64>,
}

impl FunctionSpec {
    /// A function over `domain` with the default 1000 samples and no variables.
    #[must_use]
    pub fn new(expr: impl Into<String>, domain: [f64; 2]) -> Self {
        Self {
            expr: expr.into(),
            domain,
            samples: None,
            step: None,
            variables: BTreeMap::new(),
        }
    }

    /// The same function with `samples` samples.
    #[must_use]
    pub const fn with_samples(mut self, samples: u32) -> Self {
        self.samples = Some(samples);
        self
    }

    /// The same function with the named constant `name`.
    #[must_use]
    pub fn with_variable(mut self, name: impl Into<String>, value: f64) -> Self {
        self.variables.insert(name.into(), value);
        self
    }
}

/// A diagnostic and the spec key it belongs to (`expr`, `variables`, `samples`).
#[derive(Clone, Debug, PartialEq)]
pub struct SampleError {
    /// The diagnostic.
    pub diagnostic: Box<Diagnostic>,
    /// The key of the function source it is about.
    pub key: &'static str,
}

/// Samples `function` under `budgets` into a bundle with `ids`.
///
/// # Errors
///
/// A [`SampleError`] when the expression or a variable cannot be used (`SNR-ENG-400` to
/// `403`) or the grid exceeds the budget (`SNR-ENG-404`).
pub fn sample_function(
    function: &FunctionSpec,
    budgets: &Budgets,
    ids: (BundleId, TableId),
) -> Result<Sampled, SampleError> {
    let expr = Expr::parse(&function.expr, &function.variables, &budgets.expr).map_err(|err| {
        let key = if matches!(err, ExprError::Variable { .. }) {
            "variables"
        } else {
            "expr"
        };
        SampleError {
            diagnostic: Box::new(err.to_diagnostic()),
            key,
        }
    })?;
    let grid = Grid::new(function.domain, function.samples, function.step, budgets).map_err(
        |diagnostic| SampleError {
            diagnostic,
            key: if function.step.is_some() {
                "step"
            } else {
                "samples"
            },
        },
    )?;
    let grid_points: Vec<f64> = grid.points().collect();
    // What an evaluation costs depends on where it is.
    let expr = expr.on(&grid_points);

    let (calculus, derivative) =
        affordable_calculus(&expr, grid.len(), budgets).ok_or_else(|| {
            let most = budgets.max_sampling_work / sampling_work(&expr, None);
            SampleError {
                diagnostic: Box::new(Diagnostic::new(
                    &codes::TOO_MANY_SAMPLES,
                    format!(
                        "This expression takes too much computing for {} samples; {most} are possible.",
                        grid.len()
                    ),
                )),
                key: if function.step.is_some() {
                    "step"
                } else {
                    "samples"
                },
            }
        })?;
    let sampled = Values::at(&calculus, grid_points);
    let (scan, features) = sampled.search(&calculus, budgets);
    let xs = with_feature_rows(&sampled.xs, &scan, &features);
    let (ys, dys) = evaluate(&calculus, &xs, &scan, &sampled);
    let singular = |x: f64| is_singular(&scan, x);
    let undefined = ys.iter().filter(|y| y.is_none()).count();
    // The rows added at poles and holes are empty by design; only the grid's count.
    let undefined_samples = sampled
        .xs
        .iter()
        .zip(&sampled.ys)
        .filter(|&(&x, y)| !y.is_finite() && !singular(x))
        .count();
    let diagnostics = report(
        derivative,
        undefined_samples,
        sampled.xs.len(),
        &features,
        function.domain,
    );
    let table =
        function_table(ids.1, &expr, function, xs, ys, dys).map_err(|diagnostic| SampleError {
            diagnostic,
            key: "expr",
        })?;
    let mut source = SourceDescriptor::new(DataSourceKind::Function, "function", "function");
    EXTRACTOR.clone_into(&mut source.extractor);
    env!("CARGO_PKG_VERSION").clone_into(&mut source.extractor_version);
    Ok(Sampled {
        bundle: DataBundle::single(ids.0, source, table),
        expr,
        derivative,
        undefined,
        scan,
        features,
        diagnostics,
    })
}

/// The work of one sample: `f`, and `f'` symbolic (`dy`) or numerical.
fn sampling_work(f: &Expr, dy: Option<&Expr>) -> u64 {
    let dy = dy.map_or_else(|| critical::numeric_work(f), Expr::work);
    f.work().saturating_add(dy)
}

/// `f` with its derivatives, for `samples` samples within the budget: the first one symbolic,
/// or numerical where there is no symbolic one or it takes too much computing for that many
/// samples; `None` when that is too much as well.
fn affordable_calculus(
    f: &Expr,
    samples: usize,
    budgets: &Budgets,
) -> Option<(Calculus, Derivative)> {
    let fits =
        |dy: Option<&Expr>| work::total(samples, sampling_work(f, dy)) <= budgets.max_sampling_work;
    let (dy, derivative) = match f.derivative() {
        Ok(dy) if fits(Some(&dy)) => (Some(dy), Derivative::Symbolic),
        Ok(_) => (None, Derivative::Numeric(NoDerivative::TooMuchWork)),
        Err(reason) => (None, Derivative::Numeric(reason)),
    };
    if dy.is_none() && !fits(None) {
        return None;
    }
    Some((Calculus::with(f.clone(), dy), derivative))
}

/// A function's values at every sample: they come before any search, and no search evaluates
/// them again.
struct Values {
    xs: Vec<f64>,
    ys: Vec<f64>,
    ds: Vec<f64>,
}

impl Values {
    fn at(calculus: &Calculus, xs: Vec<f64>) -> Self {
        let ys = xs.iter().map(|&x| calculus.f().eval(x)).collect();
        let ds = xs.iter().map(|&x| calculus.d1(x)).collect();
        Self { xs, ys, ds }
    }

    /// The scan and the features at these samples.
    fn search(&self, calculus: &Calculus, budgets: &Budgets) -> (Scan, Vec<Feature>) {
        let scan = scan::scan_sampled(calculus.f(), &self.xs, &self.ys, None, &budgets.scan);
        let samples = Samples {
            xs: &self.xs,
            ys: &self.ys,
            ds: &self.ds,
        };
        let features = critical::features(calculus, samples, &scan, &budgets.search);
        (scan, features)
    }

    /// `f` and `f'` at `x`, evaluated only when it is no sample.
    fn get(&self, calculus: &Calculus, x: f64) -> (f64, f64) {
        let at = self
            .xs
            .partition_point(|&sample| sample.total_cmp(&x).is_lt());
        match (self.xs.get(at), self.ys.get(at), self.ds.get(at)) {
            (Some(sample), Some(&y), Some(&d)) if sample.to_bits() == x.to_bits() => (y, d),
            _ => (calculus.f().eval(x), calculus.d1(x)),
        }
    }
}

/// Whether `x` is a pole or a hole of the scan, whose row stays empty.
fn is_singular(scan: &Scan, x: f64) -> bool {
    let at = scan
        .singularities
        .partition_point(|s| s.x.total_cmp(&x).is_lt());
    scan.singularities.get(at).is_some_and(|s| {
        s.x.total_cmp(&x).is_eq() && matches!(s.kind, SingularityKind::Pole | SingularityKind::Hole)
    })
}

/// The `y` and `dy` columns at `xs`: empty where the function is undefined, or at a pole or
/// a hole.
fn evaluate(
    calculus: &Calculus,
    xs: &[f64],
    scan: &Scan,
    sampled: &Values,
) -> (Vec<Option<f64>>, Vec<Option<f64>>) {
    let finite = |v: f64| v.is_finite().then_some(v);
    xs.iter()
        .map(|&x| {
            if is_singular(scan, x) {
                return (None, None);
            }
            let (y, d) = sampled.get(calculus, x);
            let y = finite(y);
            (y, y.and_then(|_| finite(d)))
        })
        .unzip()
}

/// The non-error diagnostics of a sampled function.
fn report(
    derivative: Derivative,
    undefined_samples: usize,
    samples: usize,
    features: &[Feature],
    domain: [f64; 2],
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if let Derivative::Numeric(reason) = derivative {
        let why = match reason {
            NoDerivative::TooLarge => "its symbolic derivative is larger than the size limit",
            NoDerivative::TooMuchWork => {
                "its symbolic derivative takes too much computing for this many samples"
            }
            _ => "it uses a function without a symbolic derivative",
        };
        diagnostics.push(Diagnostic::new(
            &codes::NUMERIC_DERIVATIVE,
            format!("`dy` is computed numerically, because {why}."),
        ));
    }
    if undefined_samples > 0 {
        diagnostics.push(Diagnostic::new(
            &codes::UNDEFINED_SAMPLES,
            format!(
                "The function is undefined at {undefined_samples} of {samples} samples; those \
                 rows have no `y`."
            ),
        ));
    }
    diagnostics.extend(rest_diagnostic(features, domain));
    diagnostics
}

/// The entry for the rest of the domain, when the features do not cover all of it.
fn rest_of(features: &[Feature]) -> Option<(&Feature, Reason)> {
    features.iter().find_map(|feature| match feature.kind {
        FeatureKind::Rest { reason } => Some((feature, reason)),
        _ => None,
    })
}

/// How many digits after the point show a place of `domain` to a ten-thousandth of its width;
/// at least 4, which is what the lists of features have.
#[must_use]
pub fn place_digits([min, max]: [f64; 2]) -> u8 {
    let mut unit = (max - min).abs();
    let mut digits = 4;
    while unit < 1.0 && digits < 16 {
        unit *= 10.0;
        digits += 1;
    }
    digits
}

/// A place on the x axis in a message, to the digits of its domain.
fn place(x: f64, domain: [f64; 2]) -> String {
    if x.abs() >= 1e15 {
        return format!("{x:.5e}");
    }
    let text = format!("{x:.*}", usize::from(place_digits(domain)));
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_owned()
}

/// What to report when the features do not cover the whole domain (`SNR-ENG-407`, `408`).
fn rest_diagnostic(features: &[Feature], domain: [f64; 2]) -> Option<Diagnostic> {
    let (rest, reason) = rest_of(features)?;
    let to = place(rest.x, domain);
    Some(match reason {
        Reason::ListFull => Diagnostic::new(
            &codes::LIST_FULL,
            format!(
                "The list of critical points is full with {} entries. It ends at x = {to}; \
                 those after it are not listed.",
                features.len() - 1
            ),
        ),
        Reason::WorkUsed => Diagnostic::new(
            &codes::SCAN_TRUNCATED,
            format!(
                "Critical points were searched only up to x = {to}: this expression takes too \
                 much computing to search the rest."
            ),
        ),
    })
}

/// What to report when the spans outside the pitch window do not cover the whole domain.
pub(crate) fn offscreen_diagnostic(spans: &[Feature], domain: [f64; 2]) -> Option<Diagnostic> {
    let (rest, reason) = rest_of(spans)?;
    let to = place(rest.x, domain);
    let (code, why) = match reason {
        Reason::ListFull => (&codes::LIST_FULL, "there are too many"),
        Reason::WorkUsed => (
            &codes::SCAN_TRUNCATED,
            "this expression takes too much computing",
        ),
    };
    Some(Diagnostic::new(
        code,
        format!(
            "Spans above or below the pitch window have a cue only up to x = {to}, because {why}."
        ),
    ))
}

/// The grid plus one row at each pole or hole between grid points, so a glide breaks there
/// instead of sweeping across an asymptote (C03-T02), and one at each zero, extremum and
/// inflection, so the glide passes through it and its insight lands on it (C03-T03).
fn with_feature_rows(grid: &[f64], scan: &Scan, features: &[Feature]) -> Vec<f64> {
    // Rows closer than the tolerance are one row: a feature found a float step from a grid
    // point (or from a pole) must not add a near-duplicate row, which would put an extra
    // breakpoint in the glide and hide the feature from the analyzer's recompute. The row
    // kept is the pole or hole if there is one (its row stays empty), else the grid point.
    let (Some(&min), Some(&max)) = (grid.first(), grid.last()) else {
        return grid.to_vec();
    };
    let tolerance = 1e-9 * (max - min).abs().max(f64::MIN_POSITIVE);
    let mut rows: Vec<(f64, u8)> = grid.iter().map(|&x| (x, 1)).collect();
    for singularity in &scan.singularities {
        if matches!(
            singularity.kind,
            SingularityKind::Pole | SingularityKind::Hole
        ) {
            rows.push((singularity.x, 0));
        }
    }
    for feature in features {
        if matches!(
            feature.kind,
            FeatureKind::Zero
                | FeatureKind::Maximum
                | FeatureKind::Minimum
                | FeatureKind::Inflection
        ) {
            rows.push((feature.x, 2));
        }
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f64, u8)> = Vec::with_capacity(rows.len());
    for (x, rank) in rows {
        match merged.last_mut() {
            Some(last) if (x - last.0).abs() <= tolerance => {
                if rank < last.1 {
                    *last = (x, rank);
                }
            }
            _ => merged.push((x, rank)),
        }
    }
    merged.into_iter().map(|(x, _)| x).collect()
}

/// The grid of `function` for [`META_GRID`]. Numbers are text, which reads back exactly.
fn grid_note(function: &FunctionSpec) -> String {
    serde_json::json!({
        "domain": function.domain.map(|x| format!("{x:?}")),
        "samples": function.samples,
        "step": function.step.map(|step| format!("{step:?}")),
    })
    .to_string()
}

/// The points of the grid that `note` ([`META_GRID`]) describes, when the rows at `xs` are
/// still all of them: a table that was filtered has another domain.
fn noted_grid(note: &str, xs: &[f64], budgets: &Budgets) -> Option<Vec<f64>> {
    let note: serde_json::Value = serde_json::from_str(note).ok()?;
    let number = |value: &serde_json::Value| value.as_str()?.parse::<f64>().ok();
    let domain = note.get("domain")?.as_array()?;
    let domain = [number(domain.first()?)?, number(domain.get(1)?)?];
    let samples = match note.get("samples") {
        Some(samples) if !samples.is_null() => Some(u32::try_from(samples.as_u64()?).ok()?),
        _ => None,
    };
    let step = match note.get("step") {
        Some(step) if !step.is_null() => Some(number(step)?),
        _ => None,
    };
    let grid: Vec<f64> = Grid::new(domain, samples, step, budgets)
        .ok()?
        .points()
        .collect();
    // As in `with_feature_rows`: a row that close is the grid's.
    let tolerance = 1e-9 * (grid.last()? - grid.first()?).abs().max(f64::MIN_POSITIVE);
    let mut rows = xs.iter().peekable();
    for point in &grid {
        while rows.next_if(|x| **x < point - tolerance).is_some() {}
        if rows.peek().is_none_or(|x| **x > point + tolerance) {
            return None;
        }
    }
    Some(grid)
}

/// The table `x`, `y`, `dy` with every row `synthetic`, and the expression in its metadata.
fn function_table(
    id: TableId,
    expr: &Expr,
    function: &FunctionSpec,
    xs: Vec<f64>,
    ys: Vec<Option<f64>>,
    dys: Vec<Option<f64>>,
) -> Result<Table, Box<Diagnostic>> {
    let rows = xs.len();
    let quantitative = || FieldMeta::new().with_type(FieldType::Quantitative);
    let metadata = std::collections::HashMap::from([
        (META_EXPR.to_owned(), expr.canonical().to_owned()),
        (
            META_VARIABLES.to_owned(),
            serde_json::to_string(&function.variables).unwrap_or_else(|_| "{}".to_owned()),
        ),
        (META_GRID.to_owned(), grid_note(function)),
    ]);
    let schema = Arc::new(
        Schema::new(vec![
            quantitative()
                .with_role(Role::X)
                .apply(Field::new("x", DataType::Float64, false)),
            quantitative()
                .with_role(Role::Y)
                .apply(Field::new(Y_FIELD, DataType::Float64, true)),
            quantitative().apply(Field::new("dy", DataType::Float64, true)),
        ])
        .with_metadata(metadata),
    );
    let columns: Vec<ArrayRef> = vec![
        Arc::new(Float64Array::from(xs)),
        Arc::new(Float64Array::from(ys)),
        Arc::new(Float64Array::from(dys)),
    ];
    let batch = RecordBatch::try_new(Arc::clone(&schema), columns).map_err(|source| {
        DataError::MalformedTable {
            table: "function".to_owned(),
            source,
        }
    });
    let synthetic = Provenance {
        class: ProvenanceClass::Synthetic,
        confidence: None,
    };
    let provenance = RowProvenance::from_rows(vec![synthetic; rows]);
    batch
        .and_then(|batch| Table::new(id, "function", schema, vec![batch]))
        .and_then(|table| with_provenance(&table, &provenance, true))
        .map_err(|err| Box::new(err.to_diagnostic()))
}

/// Whether `spec` (as JSON) uses CURVASONA: a `function` source, a track with the `audify`
/// mark, or `critical-points` in `analysis.detect` (the manifest's spec keys). Hosts
/// register CURVASONA only for such specs, because a registered context provider is
/// recorded in every Score's header (F-197).
#[must_use]
pub fn is_used_by(spec: &serde_json::Value) -> bool {
    use serde_json::Value;
    let function = spec.pointer("/data/source/kind").and_then(Value::as_str) == Some("function");
    let audify = spec
        .get("tracks")
        .and_then(Value::as_array)
        .is_some_and(|tracks| {
            tracks
                .iter()
                .any(|t| t.get("mark").and_then(Value::as_str) == Some("audify"))
        });
    let detects = spec
        .pointer("/analysis/detect")
        .and_then(Value::as_array)
        .is_some_and(|detect| {
            detect
                .iter()
                .any(|d| d.as_str() == Some(CRITICAL_POINTS.as_str()))
        });
    function || audify || detects
}

/// The CURVASONA engine. It registers the `function` source.
#[derive(Clone, Debug, Default)]
pub struct Curvasona {
    budgets: Budgets,
}

impl Curvasona {
    /// The engine with the default budgets.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same engine with other budgets.
    #[must_use]
    pub const fn with_budgets(mut self, budgets: Budgets) -> Self {
        self.budgets = budgets;
        self
    }

    /// The engine's manifest.
    #[must_use]
    pub fn manifest() -> EngineManifest {
        let mut manifest = EngineManifest::new(
            ENGINE,
            "CURVASONA",
            EngineVersion(env!("CARGO_PKG_VERSION").to_owned()),
        );
        manifest.spec_keys = vec![
            "data.source.kind=function".to_owned(),
            "tracks[].audify".to_owned(),
        ];
        manifest
    }
}

impl Engine<DataBundle> for Curvasona {
    fn manifest(&self) -> EngineManifest {
        Self::manifest()
    }

    fn register(&self, registrar: &mut Registrar<'_, DataBundle>) -> Result<(), RegistryError> {
        registrar.source(
            SourceKind::Function,
            Arc::new(FunctionSource {
                budgets: self.budgets,
            }),
        )?;
        registrar.analyzer(
            CRITICAL_POINTS,
            Arc::new(CriticalPoints {
                budgets: self.budgets,
            }),
        )?;
        registrar.context(Arc::new(cues::FunctionCues));
        let audify: Arc<dyn sonarithm_core::engine::Encoder<DataBundle>> =
            Arc::new(audify::AudifyEncoder);
        registrar.encoder(&[sonarithm_core::engine::MarkKind::Audify], &audify)?;
        Ok(())
    }
}

/// The `function` source.
struct FunctionSource {
    budgets: Budgets,
}

impl Source<DataBundle> for FunctionSource {
    fn ingest(
        &self,
        source: &SpecFragment,
        cx: &mut CompileContext,
    ) -> Result<DataBundle, CompileError> {
        let parsed: sonarithm_spec::Source = source.parse()?;
        let sonarithm_spec::Source::Function {
            expr,
            domain,
            samples,
            step,
            variables,
        } = parsed
        else {
            return Err(CompileError::Engine {
                engine: ENGINE,
                message: "the function source was given another kind of source".to_owned(),
            });
        };
        let function = FunctionSpec {
            expr,
            domain,
            samples,
            step,
            variables: variables.unwrap_or_default(),
        };
        let sampled = sample_function(&function, &self.budgets, (BundleId(0), FUNCTION_TABLE))
            .map_err(|err| CompileError::from(err.diagnostic.at(source.pointer().key(err.key))))?;
        cx.check_cancelled()?;
        let at = source.pointer().key("expr");
        for diagnostic in sampled.diagnostics {
            cx.report(diagnostic.at(at.clone()));
        }
        Ok(sampled.bundle)
    }
}

/// The `critical-points` analyzer: the features of a function table as annotations, which
/// AUDAXIS turns into the navigation tree's insight nodes (08 §2, A11Y-23, A11Y-28).
struct CriticalPoints {
    budgets: Budgets,
}

impl Analyzer<DataBundle> for CriticalPoints {
    fn analyze(
        &self,
        data: &DataBundle,
        _request: &AnalysisRequest<'_>,
        cx: &mut CompileContext,
    ) -> Result<Vec<Annotation>, CompileError> {
        match table_features(data, &self.budgets) {
            Ok((annotations, rest)) => {
                // A function source has already said it, about the same list.
                if let Some(rest) = rest
                    && !cx.diagnostics().iter().any(|d| d.code == rest.code)
                {
                    cx.report(rest);
                }
                Ok(annotations)
            }
            Err(reason) => {
                cx.report(Diagnostic::new(
                    &codes::NOT_A_FUNCTION,
                    format!("No critical points were looked for: {reason}."),
                ));
                Ok(Vec::new())
            }
        }
    }
}

/// A function table read back: its expression (from the metadata) and its rows by `x`.
pub(crate) struct FunctionTable<'a> {
    pub(crate) table: &'a Table,
    pub(crate) expr: Expr,
    /// `(x, row)`, sorted by `x`.
    pub(crate) rows: Vec<(f64, u64)>,
    /// The distinct `x` values, increasing.
    pub(crate) xs: Vec<f64>,
}

impl<'a> FunctionTable<'a> {
    /// Reads the function table of `data`.
    ///
    /// # Errors
    ///
    /// Why it is not one, as a clause.
    pub(crate) fn read(data: &'a DataBundle, budgets: &Budgets) -> Result<Self, String> {
        let table = data
            .primary()
            .ok_or_else(|| "the data has no table".to_owned())?;
        let metadata = table.schema().metadata();
        let text = metadata
            .get(META_EXPR)
            .ok_or_else(|| "the data does not come from a function source".to_owned())?;
        let variables: BTreeMap<String, f64> = metadata
            .get(META_VARIABLES)
            .map(|json| serde_json::from_str(json))
            .transpose()
            .map_err(|err| format!("the function's variables cannot be read ({err})"))?
            .unwrap_or_default();
        let expr = Expr::parse(text, &variables, &budgets.expr)
            .map_err(|err| format!("the function's expression cannot be read ({err})"))?;
        if table.num_rows() > u64::try_from(budgets.max_samples * 2).unwrap_or(u64::MAX) {
            return Err("the table has more rows than the sample limit".to_owned());
        }
        let column = table.column("x").map_err(|err| err.to_string())?;
        let column = column
            .as_any()
            .downcast_ref::<Float64Array>()
            .ok_or_else(|| "the `x` column is not numeric".to_owned())?;
        let mut rows: Vec<(f64, u64)> = column
            .iter()
            .zip(0_u64..)
            .filter_map(|(x, row)| x.filter(|x| x.is_finite()).map(|x| (x, row)))
            .collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut xs: Vec<f64> = rows.iter().map(|(x, _)| *x).collect();
        xs.dedup();
        let expr = expr.on(&xs);
        Ok(Self {
            table,
            expr,
            rows,
            xs,
        })
    }

    /// The spans where the function leaves `window` ([`offscreen_features`]).
    pub(crate) fn offscreen(&self, window: [f64; 2], budgets: &Budgets) -> Vec<Feature> {
        let found = scan::scan(&self.expr, &self.xs, Some(window), &budgets.scan);
        let mut spans: Vec<Feature> = found
            .offscreen
            .iter()
            .map(|span| Feature {
                kind: FeatureKind::Offscreen { above: span.above },
                x: span.span.start,
                end: span.span.end,
                y: None,
            })
            .collect();
        if let (Some(stop), Some(&max)) = (found.stopped, self.xs.last()) {
            spans.push(Feature::rest(stop, max));
        }
        spans
    }

    /// The first and the last `x`.
    pub(crate) fn domain(&self) -> [f64; 2] {
        let end = |x: Option<&f64>| x.copied().unwrap_or(0.0);
        [end(self.xs.first()), end(self.xs.last())]
    }

    /// The first row at or after `x`.
    pub(crate) fn row_from(&self, x: f64) -> Option<u64> {
        let at = self.rows.partition_point(|row| row.0 < x);
        self.rows.get(at).map(|&(_, row)| row)
    }
}

/// The spans where the function table in `data` leaves the y-`window`, as
/// [`FeatureKind::Offscreen`] features in increasing `x` (RFC-0007 Q5): the spans the
/// off-screen cues mark, for a text list of the cues (C03-T07). A last
/// [`FeatureKind::Rest`] says where they end, when that is before the domain does. Empty when
/// `data` is not a function table.
#[must_use]
pub fn offscreen_features(data: &DataBundle, window: [f64; 2], budgets: &Budgets) -> Vec<Feature> {
    FunctionTable::read(data, budgets)
        .map(|function| function.offscreen(window, budgets))
        .unwrap_or_default()
}

/// The rows `[start, end)` a feature's insight covers: the row nearest a point, the rows
/// inside a span (else the row nearest its start). `rows` is `(x, row)` sorted by `x`.
fn covered_rows(rows: &[(f64, u64)], feature: &Feature) -> Option<(u64, u64)> {
    // The first of the rows that are nearest: the rows on both sides of x, each with those
    // before it that have the same x.
    let nearest = |x: f64| {
        let after = rows.partition_point(|row| row.0 < x);
        let first = |at: usize| {
            let found = rows.get(at)?;
            rows.get(rows.partition_point(|row| row.0 < found.0))
        };
        let before = after.checked_sub(1).and_then(first);
        let after = first(after);
        match (before, after) {
            (Some(b), Some(a)) if (a.0 - x).abs() < (b.0 - x).abs() => Some(a.1),
            (Some(b), _) => Some(b.1),
            (None, a) => a.map(|a| a.1),
        }
    };
    // The rest of the domain is reached where it begins.
    if feature.is_point() || matches!(feature.kind, FeatureKind::Rest { .. }) {
        return nearest(feature.x).map(|row| (row, row + 1));
    }
    let from = rows.partition_point(|row| row.0 < feature.x);
    let to = rows.partition_point(|row| row.0 <= feature.end);
    let inside = rows
        .get(from..to)
        .unwrap_or_default()
        .iter()
        .map(|&(_, row)| row);
    match (inside.clone().min(), inside.max()) {
        (Some(first), Some(last)) => Some((first, last + 1)),
        _ => nearest(feature.x).map(|row| (row, row + 1)),
    }
}

/// The first row of each feature's insight in the function table of `data`: where its cue
/// sounds and where the cursor goes to reach it (C03-T08). `None` for a feature with no
/// row, or when `data` is not a function table.
#[must_use]
pub fn feature_rows(
    data: &DataBundle,
    features: &[Feature],
    budgets: &Budgets,
) -> Vec<Option<u64>> {
    let rows = FunctionTable::read(data, budgets)
        .map(|f| f.rows)
        .unwrap_or_default();
    features
        .iter()
        .map(|feature| covered_rows(&rows, feature).map(|(start, _)| start))
        .collect()
}

/// The annotations of the function table in `data`, recomputed from the expression its
/// metadata records, on the grid it notes, or at the table's own `x` values when it notes none
/// or has lost rows. The last one can say where the list ends ([`Annotation::is_rest`]).
///
/// # Errors
///
/// Why there are none, as a clause: the data is not a function table, or its expression
/// cannot be read.
pub fn function_features(data: &DataBundle, budgets: &Budgets) -> Result<Vec<Annotation>, String> {
    table_features(data, budgets).map(|(annotations, _)| annotations)
}

/// [`function_features`], and what to report when the list does not reach the end of the table.
fn table_features(
    data: &DataBundle,
    budgets: &Budgets,
) -> Result<(Vec<Annotation>, Option<Diagnostic>), String> {
    let function = FunctionTable::read(data, budgets)?;
    let (table, expr, rows, xs) = (function.table, function.expr, function.rows, function.xs);
    let note = table.schema().metadata().get(META_GRID);
    let grid = note.and_then(|note| noted_grid(note, &xs, budgets));
    // A table from somewhere else, or with rows left out, is searched at its own rows, which
    // may be some more than a grid has.
    let mut allowed = *budgets;
    if grid.is_none() {
        allowed.max_sampling_work = budgets.max_sampling_work.saturating_mul(2);
    }
    let points = grid.unwrap_or(xs);
    let expr = expr.on(&points);
    let (calculus, _) = affordable_calculus(&expr, points.len(), &allowed)
        .ok_or_else(|| "its expression takes too much computing for its rows".to_owned())?;
    let domain = [
        points.first().copied().unwrap_or(0.0),
        points.last().copied().unwrap_or(0.0),
    ];
    let (_, features) = Values::at(&calculus, points).search(&calculus, budgets);
    let range = |start: u64, end: u64| RowRange {
        table: table.id(),
        generation: table.generation(),
        start,
        end,
    };
    let mut annotations = Vec::with_capacity(features.len());
    for feature in &features {
        let Some((start, end)) = covered_rows(&rows, feature) else {
            continue;
        };
        let covered = range(start, end);
        let mut annotation = Annotation::new(CRITICAL_POINTS, feature.kind.label(), covered);
        // The rest has no value of its own; its place is where the list ends.
        annotation.value = match feature.kind {
            FeatureKind::Rest { .. } => Some(feature.x),
            _ => feature.y,
        };
        // A function table has one series, its y (RFC-0009 §1).
        annotation.field = Some(Y_FIELD.to_owned());
        annotation.rules = vec![RuleId::from_static("A11Y-28")];
        annotations.push(annotation);
    }
    Ok((annotations, rest_diagnostic(&features, domain)))
}
