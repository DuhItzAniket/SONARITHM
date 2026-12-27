// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Functions as data (C03-T07): sample an expression with CURVASONA, list its critical
//! points as text (the text equivalent of the function cues, A11Y-24, A11Y-28), and get a
//! spec that plays it as a glide with those cues.
//!
//! ```
//! use sonarithm::{FunctionSpec, Sonarithm, read_function};
//!
//! let function = read_function(&FunctionSpec::new("x^2 - 1", [-2.0, 2.0]))?;
//! let points = function.critical_points();
//! assert_eq!(points[0].text, "zero at x = -1");
//! assert_eq!(points[1].text, "local minimum at x = 0, y = -1");
//! let compiled = Sonarithm::new().compile(&function.spec())?;
//! # Ok::<(), sonarithm::Error>(())
//! ```

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::Serialize;
use serde_json::{Value, json};
use sonarithm_core::engine::is_rest_label;
use sonarithm_core::{Diagnostic, Diagnostics, SpecPointer, TableId};
use sonarithm_curvasona::{
    Budgets, Expr, FUNCTION_TABLE, Feature, FeatureKind, FunctionSpec, Limits, Sampled,
    offscreen_features, place_digits, sample_function,
};
use sonarithm_data::{BundleId, DataBundle};
use sonarithm_i18n::{Args, I18nError, Localizer, Number, NumberOptions};

use crate::error::Error;
use crate::spec::Spec;

/// How long [`Function::spec`] plays the whole domain, in seconds (plus the glide's hold
/// of one point spacing at the end): the length of the function example in 04 §6.3. It is not a research default: no rule covers how long a
/// function's sweep should last (TODO(verify), HP-21).
pub const FUNCTION_DURATION_S: f64 = 8.0;

/// The most characters of an expression that [`Function::spoken`] says whole; a longer one is
/// cut at an operator (`spoken_start`). INFER, ours: no rule says how long an expression a
/// listener can follow, so hearing it (HP-22) can change it.
const SPOKEN_EXPR_CHARS: usize = 60;

/// The most values of `variables` that an announcement and a dataset's name give one by one.
/// INFER, ours, as [`SPOKEN_EXPR_CHARS`] is: no rule says how many a listener can follow.
const SPOKEN_VALUES: usize = 3;

/// A sampled function: its table, its critical points and how to play it.
#[derive(Clone, Debug)]
pub struct Function {
    source: FunctionSpec,
    sampled: Sampled,
    window: Option<[f64; 2]>,
}

/// One entry of a function's critical-point list: a feature with its text equivalent.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[non_exhaustive]
pub struct CriticalPoint {
    /// The feature's label, as its insight node and the function cues name it (07
    /// CURVASONA): `zero`, `local maximum`, `vertical asymptote`, `undefined` and so on.
    pub kind: &'static str,
    /// Where it is, or where its span starts. A horizontal asymptote is at the domain's end
    /// on its side.
    pub x: f64,
    /// Where its span ends, for spans only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<f64>,
    /// Its value: `f(x)`, or the limit at a hole or a horizontal asymptote.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    /// The table row its insight covers first: where its cue sounds and where the cursor
    /// goes to reach it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<u64>,
    /// The entry as text, such as `local maximum at x = 1.5708, y = 1`.
    pub text: String,
}

/// Samples `function` with CURVASONA's default budgets and finds its critical points.
///
/// # Errors
///
/// [`Error::Spec`] with CURVASONA's diagnostic when the expression or a variable cannot
/// be used (`SNR-ENG-400` to `403`) or the grid exceeds its budget (`SNR-ENG-404`); its
/// pointer names the key of a function source (`/data/source/expr`). A source the spec
/// validator would refuse (a bad domain, fewer than 2 samples, both `samples` and `step`)
/// fails with its `SNR-SPEC-051` first.
pub fn read_function(function: &FunctionSpec) -> Result<Function, Error> {
    read_function_with_ids(function, BundleId(0), FUNCTION_TABLE)
}

/// [`read_function`] into a bundle and table with these IDs, for hosts that hold several
/// datasets (the app core's `function_open`, C03-T08).
///
/// # Errors
///
/// As [`read_function`].
pub fn read_function_with_ids(
    function: &FunctionSpec,
    bundle: BundleId,
    table: TableId,
) -> Result<Function, Error> {
    check_source(function)?;
    let sampled = sample_function(function, &Budgets::DEFAULT, (bundle, table)).map_err(|err| {
        let at = SpecPointer::root().key("data").key("source").key(err.key);
        let mut one = Diagnostics::new();
        one.push(err.diagnostic.at(at));
        Error::Spec(one)
    })?;
    Ok(Function {
        source: function.clone(),
        sampled,
        window: None,
    })
}

/// The spec validator's checks of a function source (`SNR-SPEC-051`: the domain, and
/// `samples` or `step` but not both, at least 2 samples, a positive step), so a source read
/// without a spec is held to the same rules as one in a spec (C03-T08).
fn check_source(function: &FunctionSpec) -> Result<(), Error> {
    let mut errors = Diagnostics::new();
    errors.extend(
        function_spec(function, FUNCTION_DURATION_S)
            .validate()
            .iter()
            .filter(|diagnostic| diagnostic.is_error())
            .cloned(),
    );
    if errors.is_empty() {
        Ok(())
    } else {
        Err(Error::Spec(errors))
    }
}

impl Function {
    /// The function of a spec whose source is a `function`, with the y-window of its
    /// off-screen cues (the first track's pitch `scale.domain`, RFC-0007 Q5); `None` for
    /// any other spec, or one whose source cannot be read (its compile reports why).
    ///
    /// # Errors
    ///
    /// As [`read_function`], inside the `Some`.
    #[must_use]
    pub fn from_spec(spec: &Spec) -> Option<Result<Self, Error>> {
        let value: Value = serde_json::from_str(spec.text()).ok()?;
        let source = value.pointer("/data/source")?;
        if source.get("kind").and_then(Value::as_str) != Some("function") {
            return None;
        }
        let sonarithm_spec::Source::Function {
            expr,
            domain,
            samples,
            step,
            variables,
        } = serde_json::from_value(source.clone()).ok()?
        else {
            return None;
        };
        let mut function = FunctionSpec::new(expr, domain);
        function.samples = samples;
        function.step = step;
        function.variables = variables.unwrap_or_default();
        let window = sonarithm_curvasona::cues::window(&value);
        Some(read_function(&function).map(|read| read.with_window(window)))
    }

    /// The same function with a y-window: its critical-point list also gives the spans
    /// above or below it, as the off-screen cues do.
    #[must_use]
    pub fn with_window(mut self, window: Option<[f64; 2]>) -> Self {
        self.window = window.filter(|[low, high]| low < high);
        self
    }

    /// The expression in its canonical form (ordinary precedence, fewest parentheses).
    #[must_use]
    pub fn expr(&self) -> &str {
        self.sampled.expr.canonical()
    }

    /// The function as the name of its dataset: "f(x) = a*x^2 with a = 2". Without the values,
    /// two functions that differ only in them would have one name.
    #[must_use]
    pub fn title(&self) -> String {
        let expr = Localizer::new(sonarithm_i18n::SOURCE_LOCALE)
            .and_then(|l| self.with_values(&l, self.expr(), Some(SPOKEN_VALUES)))
            .unwrap_or_else(|_| self.expr().to_owned());
        format!("f(x) = {expr}")
    }

    /// The `variables` that the expression uses, sorted by name.
    fn used_variables(&self) -> Vec<(&str, f64)> {
        let names: std::collections::BTreeSet<&str> = self
            .expr()
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .collect();
        self.source
            .variables
            .iter()
            .filter(|(name, _)| names.contains(name.as_str()))
            .map(|(name, &value)| (name.as_str(), value))
            .collect()
    }

    /// `expr` followed by the values of the names in it, or by how many there are when they
    /// are more than `most`; `expr` alone when it has none.
    fn with_values(
        &self,
        l: &Localizer,
        expr: &str,
        most: Option<usize>,
    ) -> Result<String, I18nError> {
        let used = self.used_variables();
        if used.is_empty() {
            return Ok(expr.to_owned());
        }
        let args = Args::new().text("expr", expr);
        if most.is_some_and(|most| used.len() > most) {
            return l.format(
                "function-with-many-values",
                &args.number_with("count", count_number(used.len())),
            );
        }
        let values = used
            .iter()
            .map(|&(name, value)| {
                l.format(
                    "function-value",
                    &Args::new()
                        .text("name", name)
                        .number_with("value", value_number(value)),
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let separator = l.format("function-list-separator", &Args::new())?;
        l.format(
            "function-with-values",
            &args.text("values", values.join(&separator)),
        )
    }

    /// The function source as given.
    #[must_use]
    pub fn source(&self) -> &FunctionSpec {
        &self.source
    }

    /// The table `x`, `y`, `dy` (provenance `synthetic`) in a bundle.
    #[must_use]
    pub fn bundle(&self) -> &DataBundle {
        &self.sampled.bundle
    }

    /// The bundle, taking it out of the function.
    #[must_use]
    pub fn into_bundle(self) -> DataBundle {
        self.sampled.bundle
    }

    /// Sampling's non-error diagnostics: a numerical derivative (`SNR-ENG-405`), undefined
    /// samples (`406`), a scan that stopped early (`407`).
    #[must_use]
    pub fn diagnostics(&self) -> Diagnostics {
        let mut all = Diagnostics::new();
        for diagnostic in &self.sampled.diagnostics {
            all.push(diagnostic.clone());
        }
        all
    }

    /// Every critical point and span in increasing `x`: zeros, extrema, inflections,
    /// asymptotes, holes, jumps, undefined spans and, with a y-window, the off-screen
    /// spans. Each is a feature the function cues mark (horizontal asymptotes, which have
    /// no cue, are listed too), so the list is their text equivalent (A11Y-24, A11Y-28). When
    /// the list is full, or the search used up its work, an entry `not listed` or `not
    /// searched` covers the rest of the domain (F-316).
    #[must_use]
    pub fn critical_points(&self) -> Vec<CriticalPoint> {
        Localizer::new(sonarithm_i18n::SOURCE_LOCALE)
            .and_then(|l| self.critical_points_with(&l))
            .unwrap_or_else(|_| self.critical_points_english())
    }

    /// [`Function::critical_points`] with their text in `locale` (or the pseudo-locale
    /// `en-XA`), from the catalogue (`function.ftl`).
    ///
    /// # Errors
    ///
    /// [`Error::Render`] with the catalogue's error when the locale has no catalogue.
    pub fn critical_points_in(&self, locale: &str) -> Result<Vec<CriticalPoint>, Error> {
        Localizer::new(locale)
            .and_then(|l| self.critical_points_with(&l))
            .map_err(|err| Error::Render(err.to_string()))
    }

    /// The features in increasing `x` with their first rows.
    fn sorted_features(&self) -> Vec<(Feature, Option<u64>)> {
        let mut features: Vec<Feature> = self.sampled.features.clone();
        if let Some(window) = self.window {
            features.extend(offscreen_features(
                &self.sampled.bundle,
                window,
                &Budgets::DEFAULT,
            ));
        }
        // The list ends where the first of the two searches ended.
        if let Some(rest) = features
            .iter()
            .filter(|feature| is_rest(feature))
            .min_by(|a, b| a.x.total_cmp(&b.x))
            .copied()
        {
            features.retain(|feature| !is_rest(feature) && feature.x <= rest.x);
            features.push(rest);
        }
        features.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.kind.cmp(&b.kind)));
        let rows =
            sonarithm_curvasona::feature_rows(&self.sampled.bundle, &features, &Budgets::DEFAULT);
        features.into_iter().zip(rows).collect()
    }

    fn critical_points_with(&self, l: &Localizer) -> Result<Vec<CriticalPoint>, I18nError> {
        self.sorted_features()
            .iter()
            .map(|(feature, row)| {
                Ok(CriticalPoint {
                    row: *row,
                    text: entry_text(l, feature, self.source.domain)?,
                    ..critical_point(feature)
                })
            })
            .collect()
    }

    fn critical_points_english(&self) -> Vec<CriticalPoint> {
        self.sorted_features()
            .iter()
            .map(|(feature, row)| CriticalPoint {
                row: *row,
                ..critical_point(feature)
            })
            .collect()
    }

    /// One sentence: the expression, the domain and how many of each feature, such as
    /// "f(x) = x^2 - 1 from x = -2 to 2, 1000 samples: 2 zeros, 1 local minimum"; and up to
    /// where they are counted, when that is not the end of the domain.
    #[must_use]
    pub fn summary(&self) -> String {
        Localizer::new(sonarithm_i18n::SOURCE_LOCALE)
            .and_then(|l| self.summary_with(&l))
            .unwrap_or_else(|_| self.summary_english())
    }

    /// [`Function::summary`] in `locale` (or the pseudo-locale `en-XA`).
    ///
    /// # Errors
    ///
    /// [`Error::Render`] with the catalogue's error when the locale has no catalogue.
    pub fn summary_in(&self, locale: &str) -> Result<String, Error> {
        Localizer::new(locale)
            .and_then(|l| self.summary_with(&l))
            .map_err(|err| Error::Render(err.to_string()))
    }

    fn summary_with(&self, l: &Localizer) -> Result<String, I18nError> {
        let (counts, rest) = self.counts();
        let args = self
            .sampled_over(l)?
            .text("expr", self.with_values(l, self.expr(), None)?);
        let counted = if counts.is_empty() {
            l.format("function-summary-none", &args)?
        } else {
            l.format(
                "function-summary",
                &args.text("counts", counted(l, &counts)?),
            )?
        };
        self.cut_at(l, counted, rest)
    }

    /// The summary as it is announced when the function opens: what was found first, then the
    /// function, such as "2 zeros, 1 local minimum. f(x) = x^2 - 1 from x = -2 to 2, 1000
    /// samples". An expression of more than 60 characters is cut at an operator and the text
    /// says that it is shortened (INFER); [`Function::summary`] and [`Function::expr`] always
    /// have the whole one, to read.
    #[must_use]
    pub fn spoken(&self) -> String {
        Localizer::new(sonarithm_i18n::SOURCE_LOCALE)
            .and_then(|l| self.spoken_with(&l))
            .unwrap_or_else(|_| self.summary_english())
    }

    /// [`Function::spoken`] in `locale` (or the pseudo-locale `en-XA`).
    ///
    /// # Errors
    ///
    /// [`Error::Render`] with the catalogue's error when the locale has no catalogue.
    pub fn spoken_in(&self, locale: &str) -> Result<String, Error> {
        Localizer::new(locale)
            .and_then(|l| self.spoken_with(&l))
            .map_err(|err| Error::Render(err.to_string()))
    }

    fn spoken_with(&self, l: &Localizer) -> Result<String, I18nError> {
        let (counts, rest) = self.counts();
        let found = if counts.is_empty() {
            l.format("function-spoken-none", &Args::new())?
        } else {
            counted(l, &counts)?
        };
        let args = self
            .sampled_over(l)?
            .text("found", self.cut_at(l, found, rest)?);
        match spoken_start(self.expr()) {
            Some(start) => l.format("function-spoken-shortened", &args.text("expr", start)),
            None => {
                let expr = self.with_values(l, self.expr(), Some(SPOKEN_VALUES))?;
                l.format("function-spoken", &args.text("expr", expr))
            }
        }
    }

    /// How many there are of each kind, in the order they are first met, and the note where
    /// the list ends, which is no critical point.
    fn counts(&self) -> (Vec<(&'static str, usize)>, Option<Feature>) {
        let mut counts: Vec<(&'static str, usize)> = Vec::new();
        let mut rest = None;
        for (feature, _) in self.sorted_features() {
            if is_rest(&feature) {
                rest = Some(feature);
                continue;
            }
            let kind = feature.kind.label();
            match counts.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, count)) => *count += 1,
                None => counts.push((kind, 1)),
            }
        }
        (counts, rest)
    }

    /// The domain and the grid, as a summary's arguments.
    fn sampled_over(&self, l: &Localizer) -> Result<Args, I18nError> {
        let [low, high] = self.source.domain;
        let grid = match (self.source.step, self.source.samples) {
            (Some(step), _) => l.format(
                "function-grid-step",
                &Args::new().number_with("step", value_number(step)),
            )?,
            (None, samples) => l.format(
                "function-grid-samples",
                &Args::new().number_with(
                    "count",
                    count_number(
                        samples.map_or(1000, |s| usize::try_from(s).unwrap_or(usize::MAX)),
                    ),
                ),
            )?,
        };
        Ok(Args::new()
            .number_with("min", text_number(low))
            .number_with("max", text_number(high))
            .text("grid", grid))
    }

    /// `text`, which ends with the counts, and up to where they go when the list ends early.
    fn cut_at(
        &self,
        l: &Localizer,
        text: String,
        rest: Option<Feature>,
    ) -> Result<String, I18nError> {
        match rest {
            Some(rest) => l.format(
                "function-summary-cut",
                &Args::new()
                    .text("summary", text)
                    .number_with("to", place_number(rest.x, self.source.domain))
                    .text("why", slug(rest.kind.label())),
            ),
            None => Ok(text),
        }
    }

    /// The summary without the catalogue, if it cannot be read.
    fn summary_english(&self) -> String {
        let [low, high] = self.source.domain;
        let grid = match (self.source.step, self.source.samples) {
            (Some(step), _) => format!("a step of {}", number(step)),
            (None, Some(samples)) => format!("{samples} samples"),
            (None, None) => "1000 samples".to_owned(),
        };
        let mut text = format!(
            "f(x) = {} from x = {} to {}, {grid}",
            self.expr(),
            number(low),
            number(high)
        );
        let points = self.critical_points_english();
        let mut counts: Vec<(&'static str, usize)> = Vec::new();
        for point in points.iter().filter(|point| !is_rest_label(point.kind)) {
            match counts.iter_mut().find(|(kind, _)| *kind == point.kind) {
                Some((_, count)) => *count += 1,
                None => counts.push((point.kind, 1)),
            }
        }
        if counts.is_empty() {
            text.push_str(": no critical points");
        } else {
            text.push(':');
            for (i, (kind, count)) in counts.iter().enumerate() {
                let sep = if i == 0 { " " } else { ", " };
                let _ = write!(text, "{sep}{count} {}", plural(kind, *count));
            }
        }
        if let Some(rest) = points.iter().find(|point| is_rest_label(point.kind)) {
            let _ = write!(
                text,
                ", only up to x = {}; the rest was {}",
                number(rest.x),
                rest.kind
            );
        }
        text
    }

    /// A spec that plays the function as one glide over [`FUNCTION_DURATION_S`] seconds,
    /// y as pitch with every other choice from the defaults, with its critical points as
    /// earcons (`analysis.detect: ["critical-points"]`, 07 CURVASONA): the shape of the
    /// example in 04 §6.3. Time follows x linearly (`secondsPerUnit` on `x`), so a point at
    /// x sounds at (x − min)/(max − min) · T, whatever rows the source adds at critical
    /// points (F-200, #441).
    #[must_use]
    pub fn spec(&self) -> Spec {
        self.spec_lasting(FUNCTION_DURATION_S)
    }

    /// [`Function::spec`] lasting `seconds`.
    #[must_use]
    pub fn spec_lasting(&self, seconds: f64) -> Spec {
        function_spec(&self.source, seconds)
    }
}

/// The spec of [`Function::spec`] for a function source that has not been read, lasting
/// `seconds`: its compile reports any problem with the expression, with a span in the
/// spec text.
#[must_use]
pub fn function_spec(function: &FunctionSpec, seconds: f64) -> Spec {
    let mut source = json!({
        "kind": "function",
        "expr": function.expr,
        "domain": function.domain,
    });
    if let Some(samples) = function.samples {
        source["samples"] = json!(samples);
    }
    if let Some(step) = function.step {
        source["step"] = json!(step);
    }
    if !function.variables.is_empty() {
        source["variables"] = json!(function.variables);
    }
    let value = json!({
        "specVersion": sonarithm_spec::SPEC_VERSION,
        "name": "function",
        "data": { "source": source },
        "substrate": { "time": time_on_x(function.domain, seconds) },
        "tracks": [{ "id": "f", "mark": "glide", "channels": { "pitch": { "field": "y" } } }],
        "analysis": function_analysis(),
    });
    Spec::from_value(&value).with_name("function.spec.json")
}

/// The `analysis` block of a function's spec: its critical points detected and played as
/// earcons (07 CURVASONA, A11Y-28). [`function_spec`] uses it, and so does the app core's
/// Quick spec over a function dataset (C03-T08c), so the two cannot drift.
#[must_use]
pub fn function_analysis() -> serde_json::Value {
    json!({ "detect": ["critical-points"], "cue": "earcon" })
}

/// An expression read without sampling it: its canonical form, or why it cannot be read
/// (C03-T08's `function_check`, for an editor's live diagnostics).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ExpressionCheck {
    /// The canonical form, when it reads.
    pub canonical: Option<String>,
    /// Why it does not (`SNR-ENG-400` to `403`).
    pub diagnostic: Option<Diagnostic>,
    /// Where reading stopped, as `(at, len)` in characters, when the error has a place.
    pub span: Option<(usize, usize)>,
}

/// Reads `expr` with the named constants `variables` under the function source's limits
/// (ADR-0028), without sampling it.
#[must_use]
pub fn check_expression(expr: &str, variables: &BTreeMap<String, f64>) -> ExpressionCheck {
    match Expr::parse(expr, variables, &Limits::DEFAULT) {
        Ok(parsed) => ExpressionCheck {
            canonical: Some(parsed.canonical().to_owned()),
            diagnostic: None,
            span: None,
        },
        Err(err) => ExpressionCheck {
            canonical: None,
            span: err.span(),
            diagnostic: Some(err.to_diagnostic()),
        },
    }
}

/// How many there are of each kind, as text.
fn counted(l: &Localizer, counts: &[(&'static str, usize)]) -> Result<String, I18nError> {
    let parts = counts
        .iter()
        .map(|(kind, count)| {
            l.format(
                &format!("function-count-{}", slug(kind)),
                &Args::new().number_with("count", count_number(*count)),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let separator = l.format("function-list-separator", &Args::new())?;
    Ok(parts.join(&separator))
}

/// Where speech cuts a canonical expression of more than [`SPOKEN_EXPR_CHARS`] characters:
/// its start, or `None` when it is said whole. INFER, ours. It ends before an operator or a
/// comma, so no number or name is ever cut: at the last `+`, `-`, `*` or `/` outside
/// parentheses within the limit, else at the last place inside them or before a `^`, else at
/// the first place after the limit.
fn spoken_start(expr: &str) -> Option<&str> {
    if expr.chars().count() <= SPOKEN_EXPR_CHARS {
        return None;
    }
    let mut depth = 0_usize;
    let mut before = ' ';
    let (mut outside, mut inside) = (None, None);
    for (chars, (at, c)) in expr.char_indices().enumerate() {
        // The canonical form has spaces around a binary `+` or `-` and after a comma only, so
        // a sign and the `-` of an exponent (`1e-30`) are never taken for an operator.
        let sum = c == ' ' && !matches!(before, ',' | '+' | '-');
        let product = matches!(c, '*' | '/');
        if sum || product || matches!(c, '^' | ',') {
            if chars > SPOKEN_EXPR_CHARS {
                return Some(&expr[..outside.or(inside).unwrap_or(at)]);
            }
            if depth == 0 && (sum || product) {
                outside = Some(at);
            } else {
                inside = Some(at);
            }
        }
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        before = c;
    }
    outside.or(inside).map(|at| &expr[..at])
}

/// Whether an entry only says that the rest of the domain is not in the list.
fn is_rest(feature: &Feature) -> bool {
    matches!(feature.kind, FeatureKind::Rest { .. })
}

/// A catalogue message ID's form of a label: `local maximum` → `local-maximum`.
fn slug(label: &str) -> String {
    label.replace(' ', "-")
}

/// A coordinate for text: at most four fraction digits, no grouping, never `-0`, in the
/// locale's digits; in English the same text as [`number`].
fn text_number(value: f64) -> Number {
    let value = if value.abs() < 5e-5 { 0.0 } else { value };
    let mut options = NumberOptions::default().without_grouping();
    options.max_fraction = Some(4);
    Number::with_options(value, options)
}

/// A value that somebody gave, for text: as [`text_number`], but a small one keeps four digits
/// that count, so that 0.00002 never reads as 0.
fn value_number(value: f64) -> Number {
    let mut options = NumberOptions::default().without_grouping();
    let digits = (0..=20_u8)
        .find(|&digits| value.abs() * 10_f64.powi(i32::from(digits)) >= 1.0)
        .map_or(20, |zeros| zeros.saturating_add(3).max(4));
    options.max_fraction = Some(if value == 0.0 { 0 } else { digits });
    Number::with_options(value, options)
}

/// The place where the list ends, with as many digits as its domain needs.
fn place_number(x: f64, domain: [f64; 2]) -> Number {
    let mut options = NumberOptions::default().without_grouping();
    options.max_fraction = Some(place_digits(domain));
    Number::with_options(x, options)
}

/// A count for text, without grouping ("1000 samples", as the CLI prints).
fn count_number(count: usize) -> Number {
    let value = u32::try_from(count).map_or(f64::from(u32::MAX), f64::from);
    Number::with_options(value, NumberOptions::default().without_grouping())
}

/// An entry of the list from the catalogue (`function.ftl`).
fn entry_text(l: &Localizer, feature: &Feature, domain: [f64; 2]) -> Result<String, I18nError> {
    let label = l.format(
        &format!("function-kind-{}", slug(feature.kind.label())),
        &Args::new(),
    )?;
    let args = Args::new().text("label", label.clone());
    let x = if is_rest(feature) {
        place_number(feature.x, domain)
    } else {
        text_number(feature.x)
    };
    match feature.kind {
        FeatureKind::HorizontalAsymptote { .. } => match feature.y {
            Some(y) => l.format(
                "function-asymptote-value",
                &args.number_with("y", text_number(y)),
            ),
            None => Ok(label),
        },
        FeatureKind::Zero => l.format("function-point", &args.number_with("x", x)),
        _ if !feature.is_point() => l.format(
            "function-span",
            &args
                .number_with("x", x)
                .number_with("end", text_number(feature.end)),
        ),
        _ => match feature.y {
            Some(y) => l.format(
                "function-point-value",
                &args.number_with("x", x).number_with("y", text_number(y)),
            ),
            None => l.format("function-point", &args.number_with("x", x)),
        },
    }
}

/// The time substrate of a function spec: x along time, `seconds` for the whole domain
/// (F-200, #441). With rows added at critical points, a `duration` pace would space rows
/// evenly and bend time against x; `secondsPerUnit` keeps it linear. An empty or
/// non-finite domain falls back to `duration`, and its compile reports the domain.
fn time_on_x(domain: [f64; 2], seconds: f64) -> Value {
    let width = domain[1] - domain[0];
    if width.is_finite() && width > 0.0 {
        json!({ "field": "x", "pace": { "secondsPerUnit": seconds / width } })
    } else {
        json!({ "pace": { "duration": { "s": seconds } } })
    }
}

/// A feature as a list entry.
fn critical_point(feature: &Feature) -> CriticalPoint {
    let kind = feature.kind.label();
    let span = !feature.is_point();
    let text = match feature.kind {
        FeatureKind::HorizontalAsymptote { .. } => match feature.y {
            Some(y) => format!("{kind}, y = {}", number(y)),
            None => kind.to_owned(),
        },
        FeatureKind::Zero => format!("{kind} at x = {}", number(feature.x)),
        _ if span => format!(
            "{kind} from x = {} to {}",
            number(feature.x),
            number(feature.end)
        ),
        _ => match feature.y {
            Some(y) => format!("{kind} at x = {}, y = {}", number(feature.x), number(y)),
            None => format!("{kind} at x = {}", number(feature.x)),
        },
    };
    CriticalPoint {
        kind,
        x: feature.x,
        end: span.then_some(feature.end),
        y: feature.y,
        row: None,
        text,
    }
}

/// A label's plural, for counts.
fn plural(kind: &str, count: usize) -> String {
    if count == 1 {
        return match kind {
            "undefined" => "undefined span".to_owned(),
            "above the window" | "below the window" => format!("span {kind}"),
            other => other.to_owned(),
        };
    }
    match kind {
        "local maximum" => "local maxima".to_owned(),
        "local minimum" => "local minima".to_owned(),
        "undefined" => "undefined spans".to_owned(),
        "above the window" => "spans above the window".to_owned(),
        "below the window" => "spans below the window".to_owned(),
        "horizontal asymptote to the left" | "horizontal asymptote to the right" => {
            kind.replacen("asymptote", "asymptotes", 1)
        }
        other => format!("{other}s"),
    }
}

/// A number for text: at most four decimals, without trailing zeros, and never `-0`.
fn number(value: f64) -> String {
    if !value.is_finite() {
        return value.to_string();
    }
    let mut text = format!("{value:.4}");
    if text.contains('.') {
        let kept = text.trim_end_matches('0').trim_end_matches('.').len();
        text.truncate(kept);
    }
    if text == "-0" { "0".to_owned() } else { text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_without_noise() {
        assert_eq!(number(1.234_567_89), "1.2346");
        assert_eq!(number(-0.000_01), "0");
        assert_eq!(number(2.0), "2");
        assert_eq!(number(-1.5), "-1.5");
    }

    /// Where speech cuts an expression is ours (INFER, HP-22).
    #[test]
    fn a_long_expression_is_cut_for_speech_at_an_operator() {
        assert_eq!(spoken_start("x^3 - 3*x"), None);
        let sixty = format!("{} + 1", "x".repeat(56));
        assert_eq!(sixty.len(), 60);
        assert_eq!(spoken_start(&sixty), None);
        // The last operator outside parentheses, not one inside them.
        assert_eq!(
            spoken_start(
                "sin(1000*x)*cos(x)*cos(x) + sqrt(x^2 + 1) - exp(-x^2/(2*0.5^2) + 0.25*x)"
            ),
            Some("sin(1000*x)*cos(x)*cos(x) + sqrt(x^2 + 1)")
        );
        // A power stays whole, and so do a sign and an exponent.
        assert_eq!(
            spoken_start(&format!("1e-30*x*-2^{}", "x^".repeat(30))),
            Some("1e-30*x")
        );
        // Everything is in parentheses: the last place inside them.
        assert_eq!(
            spoken_start(
                "sqrt(sin(x) + 12345678901234*cos(x) + tan(x) + 1.234567890123*ln(x) - 5*x)"
            ),
            Some("sqrt(sin(x) + 12345678901234*cos(x) + tan(x)")
        );
        assert_eq!(
            spoken_start(&format!("max(x, min({}, 2))", "y".repeat(60))),
            Some("max(x")
        );
        // No place within the limit: the first one after it, or none at all.
        let name = "a".repeat(70);
        assert_eq!(spoken_start(&format!("{name}*x + 1")), Some(name.as_str()));
        assert_eq!(spoken_start(&name), None);
    }

    #[test]
    fn plurals_read_as_english() {
        assert_eq!(plural("local maximum", 2), "local maxima");
        assert_eq!(plural("zero", 3), "zeros");
        assert_eq!(plural("inflection point", 1), "inflection point");
        assert_eq!(plural("below the window", 1), "span below the window");
        assert_eq!(plural("undefined", 1), "undefined span");
        assert_eq!(
            plural("horizontal asymptote to the left", 2),
            "horizontal asymptotes to the left"
        );
    }
}
