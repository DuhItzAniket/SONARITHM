// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Erie's `transform` list as SONARITHM transforms.

use serde_json::{Map, Value, json};
use sonarithm_core::math;

use super::probe::{Probe, col};
use super::{ImportReport, Ptr};

/// On a transform or channel the importer wrote out from an Erie shorthand: the JSON pointer
/// of the shorthand, for the report.
pub(super) const ORIGIN: &str = "x-sonarithm-origin";

/// The most bins the importer writes out as edges.
const MAX_EDGES: f64 = 1000.0;

/// Transforms as they are written, run on the data that is at hand.
pub(super) struct Steps {
    /// The SONARITHM transforms.
    pub(super) list: Vec<Value>,
    /// The data after them, when it is written in the Erie spec.
    pub(super) probe: Option<Probe>,
}

impl Steps {
    /// Adds a transform. Data it cannot run on is no longer looked at.
    pub(super) fn push(&mut self, transform: Value) {
        self.probe = self.probe.as_ref().and_then(|p| p.after(&transform));
        self.list.push(transform);
    }

    fn derive(&mut self, expr: impl Into<String>, output: &str) {
        self.push(json!({ "op": "derive", "expr": expr.into(), "as": output }));
    }
}

/// Imports Erie's `transform` list, starting from the data as `probe` reads it.
pub(super) fn transforms(
    list: Option<&Value>,
    at: &Ptr,
    probe: Option<Probe>,
    report: &mut ImportReport,
) -> Steps {
    let mut out = Steps {
        list: Vec::new(),
        probe,
    };
    let Some(list) = list else {
        return out;
    };
    let Some(list) = list.as_array() else {
        report.unmapped(at, "transform", "`transform` is not an array");
        return out;
    };
    for (i, transform) in list.iter().enumerate() {
        let at = at.index(i);
        let Some(transform) = transform.as_object() else {
            report.unmapped(&at, "transform", "a transform that is not an object");
            continue;
        };
        let at = origin(transform).unwrap_or(at);
        if let Some(expr) = transform.get("filter").and_then(Value::as_str) {
            let expr = expression(expr, &at.key("filter"), "transform.filter", report);
            out.push(json!({ "op": "filter", "expr": expr }));
        } else if let Some(expr) = transform.get("calculate").and_then(Value::as_str) {
            let Some(name) = transform.get("as").and_then(Value::as_str) else {
                report.unmapped(&at, "transform.calculate", "a calculation without `as`");
                continue;
            };
            if transform.contains_key("groupby") {
                report.unmapped(
                    &at.key("groupby"),
                    "transform.calculate.groupby",
                    "grouped calculations have no v0.1 equivalent",
                );
            }
            let expr = expression(expr, &at.key("calculate"), "transform.calculate", report);
            out.derive(expr, name);
        } else if transform.contains_key("aggregate") {
            aggregate(transform, &at, &mut out, report);
        } else if let Some(field) = transform.get("bin").and_then(Value::as_str) {
            bin(field, transform, &at, &mut out, report);
        } else {
            let kind = transform.keys().next().map_or("transform", String::as_str);
            report.unmapped(
                &at,
                &format!("transform.{kind}"),
                "no v0.1 transform (fold, density, quantile, boxplot and diffing are not in spec v0.1)",
            );
        }
    }
    out
}

/// Where the shorthand stands that the importer wrote `object` out from.
pub(super) fn origin(object: &Map<String, Value>) -> Option<Ptr> {
    object
        .get(ORIGIN)
        .and_then(Value::as_str)
        .map(|at| Ptr(at.to_owned()))
}

/// How an Erie aggregation is written in SONARITHM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Function {
    /// One of the six functions of spec v0.1.
    Plain(&'static str),
    /// The variance or its square root, from the mean of the values and of their squares.
    Spread { sample: bool, root: bool },
}

/// The SONARITHM form of Erie's aggregation `name`; `p` is that of `quantile`.
fn function(name: &str, p: Option<f64>) -> Option<Function> {
    Some(match name {
        "mean" | "average" => Function::Plain("mean"),
        // Both count the values that are not missing.
        "count" | "valid" => Function::Plain("count"),
        "sum" => Function::Plain("sum"),
        "median" => Function::Plain("median"),
        "min" => Function::Plain("min"),
        "max" => Function::Plain("max"),
        "quantile" => Function::Plain(match p? {
            0.0 => "min",
            0.5 => "median",
            1.0 => "max",
            _ => return None,
        }),
        "variance" | "variancep" | "stdev" | "stdevp" => Function::Spread {
            sample: !name.ends_with('p'),
            root: name.starts_with("stdev"),
        },
        _ => return None,
    })
}

/// Whether an aggregation can be imported.
pub(super) fn aggregates(name: &str, p: Option<f64>) -> bool {
    function(name, p).is_some()
}

/// The name of an aggregation's output when Erie's `as` gives none.
pub(super) fn aggregate_name(op: &str, field: Option<&str>) -> String {
    match (op, field) {
        ("count", _) => "count".to_owned(),
        ("average", Some(field)) => format!("mean_{field}"),
        (_, Some(field)) => format!("{op}_{field}"),
        (_, None) => op.to_owned(),
    }
}

fn aggregate(transform: &Map<String, Value>, at: &Ptr, out: &mut Steps, report: &mut ImportReport) {
    let groupby: Vec<String> = transform
        .get("groupby")
        .and_then(Value::as_array)
        .map(|g| {
            g.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let mut ops = Vec::new();
    let mut squares: Vec<String> = Vec::new();
    let mut spreads = Vec::new();
    for (i, op) in transform
        .get("aggregate")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let at = at.key("aggregate").index(i);
        let at = op.as_object().and_then(origin).unwrap_or(at);
        let name = op.get("op").and_then(Value::as_str).unwrap_or("");
        let Some(function) = function(name, op.get("p").and_then(Value::as_f64)) else {
            report.unmapped(
                &at,
                &format!("transform.aggregate.{name}"),
                "spec v0.1 aggregates are sum, mean, median, min, max and count",
            );
            continue;
        };
        let written = op.get("field").and_then(Value::as_str);
        let field = written.map(str::to_owned).or_else(|| {
            (name == "count")
                .then(|| groupby.first().cloned())
                .flatten()
        });
        let Some(field) = field else {
            report.unmapped(&at, "transform.aggregate", "an aggregation without a field");
            continue;
        };
        let output = op
            .get("as")
            .and_then(Value::as_str)
            .map_or_else(|| aggregate_name(name, Some(&field)), str::to_owned);
        match function {
            Function::Plain(function) => {
                ops.push(json!({ "op": function, "field": field, "as": output }));
            }
            Function::Spread { sample, root } => {
                let square = format!("{field}__squared");
                let [mean, mean_square, count] =
                    ["mean", "mean_square", "count"].map(|part| format!("{output}__{part}"));
                ops.push(json!({ "op": "mean", "field": field, "as": mean }));
                ops.push(json!({ "op": "mean", "field": square, "as": mean_square }));
                if sample {
                    ops.push(json!({ "op": "count", "field": field, "as": count }));
                }
                if !squares.contains(&field) {
                    squares.push(field.clone());
                    let field = col(&field);
                    out.derive(format!("1.0 * {field} * {field}"), &square);
                }
                // max: rounding must not give a spread below zero.
                let (mean, count) = (col(&mean), col(&count));
                let mut expr = format!("max({} - {mean} * {mean}, 0.0)", col(&mean_square));
                if sample {
                    expr = format!("{expr} * {count} / ({count} - 1.0)");
                }
                if root {
                    expr = format!("sqrt({expr})");
                }
                spreads.push((expr, output));
            }
        }
    }
    if ops.is_empty() {
        return;
    }
    out.push(json!({ "op": "aggregate", "groupby": groupby, "ops": ops }));
    for (expr, output) in spreads {
        out.derive(expr, &output);
    }
}

fn bin(
    field: &str,
    transform: &Map<String, Value>,
    at: &Ptr,
    steps: &mut Steps,
    report: &mut ImportReport,
) {
    let mut out = Map::new();
    out.insert("op".to_owned(), json!("bin"));
    out.insert("field".to_owned(), json!(field));
    let output = transform
        .get("as")
        .and_then(Value::as_str)
        .map_or_else(|| format!("{field}__bin"), str::to_owned);
    out.insert("as".to_owned(), json!(output));
    if let Some(edges) = transform.get("exact").and_then(Value::as_array) {
        out.insert("method".to_owned(), json!("edges"));
        out.insert("edges".to_owned(), Value::Array(edges.clone()));
    } else {
        let count = transform
            .get("maxbins")
            .and_then(Value::as_u64)
            .unwrap_or(10);
        let nice = transform.get("nice").and_then(Value::as_bool) != Some(false);
        let width = transform.get("step").and_then(Value::as_f64);
        let extent = steps.probe.as_ref().and_then(|p| p.extent(field));
        let edges = extent.and_then(|extent| match width {
            Some(width) => Step::exactly(width)?.edges(extent),
            None if nice => nice_edges(extent, count),
            None => None,
        });
        if let Some((edges, width_used)) = edges {
            let construct = if width.is_some() { "step" } else { "nice" };
            report.approximated(
                at,
                &format!("transform.bin.{construct}"),
                format!(
                    "Erie's documentation does not say where its bins start; these run from {} to {}, at multiples of the bin width {}",
                    edges[0],
                    edges[edges.len() - 1],
                    width_used,
                ),
            );
            out.insert("method".to_owned(), json!("edges"));
            out.insert("edges".to_owned(), json!(edges));
        } else {
            out.insert("count".to_owned(), json!(count));
            if width.is_some() {
                report.unmapped(
                    &at.key("step"),
                    "transform.bin.step",
                    "a bin width is not in spec v0.1; `maxbins` sets the bin count",
                );
            }
            if nice {
                report.approximated(
                    at,
                    "transform.bin.nice",
                    "Erie rounds bins to nice values by default; v0.1 equal-width bins span the data exactly",
                );
            }
        }
    }
    steps.push(Value::Object(out));
    // A SONARITHM bin also gives each bin's end, under the name Erie uses by default.
    let given = format!("{output}_end");
    if let Some(end) = transform.get("end").and_then(Value::as_str)
        && end != given
    {
        steps.derive(col(&given), end);
    }
}

/// A bin width: `factor` × 10^`power`. Kept apart so that decimal edges come out as written
/// (3 × 0.1 is 0.3).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    factor: f64,
    power: f64,
}

impl Step {
    fn exactly(width: f64) -> Option<Self> {
        (width.is_finite() && width > 0.0).then_some(Self {
            factor: width,
            power: 0.0,
        })
    }

    fn width(self) -> f64 {
        self.at(1.0)
    }

    /// `k` widths from zero.
    fn at(self, k: f64) -> f64 {
        let scale = math::pow(10.0, self.power.abs());
        if self.power < 0.0 {
            k * self.factor / scale
        } else {
            k * self.factor * scale
        }
    }

    /// Edges at multiples of the width that hold `extent`, and the width; `None` when there would be too
    /// many, or the data has one value only.
    fn edges(self, [low, high]: [f64; 2]) -> Option<(Vec<f64>, f64)> {
        let (first, last) = ((low / self.width()).floor(), (high / self.width()).ceil());
        if !(last > first && last - first <= MAX_EDGES) {
            return None;
        }
        // Counted, not summed: beyond 2^53 adding 1 changes nothing.
        let edges: Vec<f64> = (0..=count_of(last - first))
            .map(|i| self.at(first + f64::from(i)))
            .collect();
        edges
            .windows(2)
            .all(|w| w[0] < w[1])
            .then(|| (edges, self.width()))
    }
}

/// Edges, and the width, of at most `count` bins as wide as 1, 2 or 5 times a power of ten.
fn nice_edges(extent: [f64; 2], count: u64) -> Option<(Vec<f64>, f64)> {
    let [low, high] = extent;
    #[expect(clippy::cast_precision_loss, reason = "bin counts are small")]
    let count = count.max(1) as f64;
    if !(high > low && count <= MAX_EDGES) {
        return None;
    }
    let power = math::log10((high - low) / count).floor();
    // Two decades always hold a width wide enough: ten times the smallest gives a tenth of
    // the bins, and lining up with zero adds one at most.
    [0.0, 1.0, 2.0]
        .into_iter()
        .flat_map(|more| {
            [1.0, 2.0, 5.0].map(|factor| Step {
                factor,
                power: power + more,
            })
        })
        .filter_map(|step| step.edges(extent))
        .find(|(edges, _)| edges.len() <= usize::from(count_of(count)) + 1)
}

/// A number of bins as an integer; the callers keep it from 0 to [`MAX_EDGES`].
fn count_of(bins: f64) -> u16 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "from 0 to MAX_EDGES"
    )]
    let bins = bins as u16;
    bins
}

/// Translates an Erie (JavaScript) expression to the SONARITHM expression subset:
/// `datum.f` and `datum["f"]` become field references, `===`/`!==` become `==`/`!=`,
/// `Math.f(` becomes `f(`, and single-quoted text becomes double-quoted. Always reported as
/// approximated, since the languages differ.
pub(super) fn expression(
    expr: &str,
    at: &Ptr,
    construct: &str,
    report: &mut ImportReport,
) -> String {
    let mut out = String::with_capacity(expr.len());
    let mut rest = expr;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("datum.") {
            let end = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            out.push_str(&after[..end]);
            rest = &after[end..];
        } else if let Some(after) = rest.strip_prefix("datum[") {
            let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'');
            let parsed = quote.and_then(|q| {
                let inner = &after[1..];
                let close = inner.find(q)?;
                let tail = inner[close + 1..].strip_prefix(']')?;
                Some((&inner[..close], tail))
            });
            if let Some((name, tail)) = parsed {
                out.push_str("col(\"");
                out.push_str(name);
                out.push_str("\")");
                rest = tail;
            } else {
                out.push_str("datum[");
                rest = after;
            }
        } else if let Some(after) = rest.strip_prefix("===") {
            out.push_str("==");
            rest = after;
        } else if let Some(after) = rest.strip_prefix("!==") {
            out.push_str("!=");
            rest = after;
        } else if let Some(after) = rest.strip_prefix("Math.") {
            rest = after;
        } else if let Some(after) = rest.strip_prefix('\'')
            && let Some(close) = after.find('\'')
        {
            // JavaScript text in single quotes; the expression language uses double quotes.
            out.push('"');
            out.push_str(&after[..close].replace('"', "\\\""));
            out.push('"');
            rest = &after[close + 1..];
        } else {
            let mut chars = rest.chars();
            if let Some(c) = chars.next() {
                out.push(c);
            }
            rest = chars.as_str();
        }
    }
    report.approximated(
        at,
        construct,
        format!("the JavaScript expression `{expr}` is translated to `{out}`; check it against the SONARITHM expression language"),
    );
    out
}
