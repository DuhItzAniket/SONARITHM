// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Critical points of a function (C03-T03, A11Y-28): zeros, local extrema, inflection
//! points and horizontal asymptotes, beside the poles, holes, jumps and undefined spans of
//! [`scan`](crate::scan).
//!
//! The derivatives are symbolic ([`Expr::derivative`]), else central differences (07
//! CURVASONA). Roots of `f`, `f'` and `f''` are found between consecutive points that
//! are not separated by a singular point or an undefined span: sign changes are bisected
//! to the last bit, and dips that do not change sign are refined by golden-section search,
//! which finds double zeros (`x^2`). An extremum is a sign change of `f'` (a kink such as
//! `abs(x)` included); a zero of `f'` without one (`x^3` at 0) is not. An inflection is a
//! sign change of `f''`. Holes are left out of the extrema: `sin(x)/x` has no maximum at 0,
//! where it is undefined. Horizontal asymptotes are limits of `f` far beyond the domain.
//!
//! The three searches go from left to right together, with a limit on their work and on the
//! length of the list. A search that stops is complete up to one place, and the list ends
//! with an entry that says so ([`FeatureKind::Rest`], F-316).

use crate::expr::{Expr, NoDerivative, numeric_derivative};
use crate::scan::{Approach, Dip, Scan, Singularity, SingularityKind, dips};
use crate::work::{Meter, Reason, Stop, total};

/// What a feature is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum FeatureKind {
    /// `f(x) = 0`.
    Zero,
    /// A local maximum.
    Maximum,
    /// A local minimum.
    Minimum,
    /// An inflection point: `f''` changes sign.
    Inflection,
    /// A vertical asymptote (a pole).
    VerticalAsymptote,
    /// A horizontal asymptote as `x` decreases (`right` false) or increases.
    HorizontalAsymptote {
        /// Towards plus infinity.
        right: bool,
    },
    /// A removable singularity.
    Hole,
    /// A jump discontinuity.
    Jump,
    /// A span where the function is undefined.
    Undefined,
    /// A span above (`above`) or below the y-window.
    Offscreen {
        /// Above the window.
        above: bool,
    },
    /// The rest of the domain, whose features are not in the list. It is not a feature.
    Rest {
        /// Why they are not.
        reason: Reason,
    },
}

impl FeatureKind {
    /// The text equivalent of the feature (A11Y-24), as the insight's label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Zero => "zero",
            Self::Maximum => "local maximum",
            Self::Minimum => "local minimum",
            Self::Inflection => "inflection point",
            Self::VerticalAsymptote => "vertical asymptote",
            Self::HorizontalAsymptote { right: false } => "horizontal asymptote to the left",
            Self::HorizontalAsymptote { right: true } => "horizontal asymptote to the right",
            Self::Hole => "hole",
            Self::Jump => "jump",
            Self::Undefined => "undefined",
            Self::Offscreen { above: true } => "above the window",
            Self::Offscreen { above: false } => "below the window",
            Self::Rest {
                reason: Reason::ListFull,
            } => sonarithm_core::engine::NOT_LISTED,
            Self::Rest {
                reason: Reason::WorkUsed,
            } => sonarithm_core::engine::NOT_SEARCHED,
        }
    }
}

/// A feature of the function.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feature {
    /// What it is.
    pub kind: FeatureKind,
    /// Where it is, or where its span starts. A horizontal asymptote is at the domain's end
    /// on its side.
    pub x: f64,
    /// Where its span ends; equal to `x` for a point.
    pub end: f64,
    /// Its value: `f(x)` at a zero, extremum or inflection, the limit at a hole or a
    /// horizontal asymptote; `None` for poles, jumps and spans.
    pub y: Option<f64>,
}

impl Feature {
    const fn point(kind: FeatureKind, x: f64, y: Option<f64>) -> Self {
        Self { kind, x, end: x, y }
    }

    /// The entry for the rest of the domain, which ends at `max`.
    pub(crate) const fn rest(stop: Stop, max: f64) -> Self {
        Self {
            kind: FeatureKind::Rest {
                reason: stop.reason,
            },
            x: stop.x,
            end: max,
            y: None,
        }
    }

    /// Whether it is a single point rather than a span.
    #[must_use]
    pub fn is_point(&self) -> bool {
        self.x.total_cmp(&self.end).is_eq()
    }
}

/// What a numerical derivative of `expr` costs: the function on both sides.
pub(crate) fn numeric_work(expr: &Expr) -> u64 {
    expr.work().saturating_mul(2)
}

/// `f` with its first and second derivatives, symbolic where they exist.
#[derive(Clone, Debug)]
pub struct Calculus {
    f: Expr,
    d1: Option<Expr>,
    d2: Option<Expr>,
}

impl Calculus {
    /// The derivatives of `f`.
    #[must_use]
    pub fn new(f: Expr) -> Self {
        let d1 = f.derivative().ok();
        Self::with(f, d1)
    }

    /// The derivatives of `f` with this first one, or with numerical ones.
    pub(crate) fn with(f: Expr, d1: Option<Expr>) -> Self {
        let d2 = d1.as_ref().and_then(|d| d.derivative().ok());
        Self { f, d1, d2 }
    }

    /// What [`d1`](Self::d1) costs ([`Expr::work`]).
    #[must_use]
    pub fn d1_work(&self) -> u64 {
        self.d1
            .as_ref()
            .map_or_else(|| numeric_work(&self.f), Expr::work)
    }

    /// What [`d2`](Self::d2) costs ([`Expr::work`]).
    #[must_use]
    pub fn d2_work(&self) -> u64 {
        match (&self.d2, &self.d1) {
            (Some(d2), _) => d2.work(),
            (None, Some(d1)) => numeric_work(d1),
            // A second difference.
            (None, None) => self.f.work().saturating_mul(3),
        }
    }

    /// The function.
    #[must_use]
    pub const fn f(&self) -> &Expr {
        &self.f
    }

    /// Why `f'` is numerical, if it is.
    #[must_use]
    pub fn first_numeric(&self) -> Option<NoDerivative> {
        match &self.d1 {
            Some(_) => None,
            None => self.f.derivative().err(),
        }
    }

    /// `f'(x)`.
    #[must_use]
    pub fn d1(&self, x: f64) -> f64 {
        self.d1
            .as_ref()
            .map_or_else(|| numeric_derivative(&self.f, x), |d| d.eval(x))
    }

    /// `f''(x)`.
    #[must_use]
    #[expect(
        clippy::many_single_char_names,
        reason = "the usual names of a second difference"
    )]
    pub fn d2(&self, x: f64) -> f64 {
        match (&self.d2, &self.d1) {
            (Some(d2), _) => return d2.eval(x),
            (None, Some(d1)) => return numeric_derivative(d1, x),
            (None, None) => {}
        }
        // A second difference with the step that balances truncation and rounding error.
        // EPSILON^(1/4) = 2^-13, written out: no platform `powf` (ADR-0013 §1).
        let h = (1.0 / 8192.0) * x.abs().max(1.0);
        let (l, m, r) = (self.f.eval(x - h), self.f.eval(x), self.f.eval(x + h));
        (r - 2.0 * m + l) / (h * h)
    }
}

/// The limits of the search for features. Engineering safety limits, not research defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchBudget {
    /// The most work the search may use besides its samples, in nodes ([`Expr::work`]).
    pub max_work: u64,
    /// The most features in the list.
    pub max_features: usize,
}

impl SearchBudget {
    /// 250 000 000 nodes, at most about a second on HW-01, and 1000 features (INFER, F-316).
    pub const DEFAULT: Self = Self {
        max_work: 250_000_000,
        max_features: 1000,
    };

    /// The part of the work for looking at the points; the rest is for what is seen there.
    pub(crate) const fn looking(&self) -> u64 {
        self.max_work / 3 * 2
    }
}

/// The points of a function and its values there, which the search does not evaluate again.
#[derive(Clone, Copy, Debug)]
pub struct Samples<'a> {
    /// The points, increasing.
    pub xs: &'a [f64],
    /// `f` at them.
    pub ys: &'a [f64],
    /// `f'` at them ([`Calculus::d1`]).
    pub ds: &'a [f64],
}

/// A function that the search looks for the roots of, with its values at the points.
struct Sought<'a> {
    g: &'a dyn Fn(f64) -> f64,
    /// What `g` costs.
    work: u64,
    values: Vec<f64>,
    /// Whether minima of `|g|` that do not change sign count as (double) roots, when `|g|`
    /// falls to `tiny`; otherwise only sign changes count, and a point where `g` is exactly 0
    /// counts when its neighbours have opposite signs.
    tiny: Option<f64>,
    dips: std::iter::Peekable<std::vec::IntoIter<Dip>>,
}

impl<'a> Sought<'a> {
    fn new(g: &'a dyn Fn(f64) -> f64, work: u64, values: Vec<f64>, tiny: Option<f64>) -> Self {
        let dips = tiny.map_or_else(Vec::new, |_| dips(&values));
        Self {
            g,
            work,
            values,
            tiny,
            dips: dips.into_iter().peekable(),
        }
    }

    fn at(&self, x: f64, meter: &mut Meter) -> Option<f64> {
        meter.spend(self.work)?;
        Some((self.g)(x))
    }
}

/// Finds the features of `calculus.f()` at the increasing points of `samples`, with `scan`'s
/// singular points and spans (from [`scan::scan`](crate::scan::scan) over the same points).
/// Ends with a [`FeatureKind::Rest`] when it did not come to the end of the domain.
#[must_use]
pub fn features(
    calculus: &Calculus,
    samples: Samples<'_>,
    scan: &Scan,
    budget: &SearchBudget,
) -> Vec<Feature> {
    let Samples { xs, ys, ds } = samples;
    let (Some(&min), Some(&max)) = (xs.first(), xs.last()) else {
        return Vec::new();
    };
    let tolerance = 1e-9 * (max - min).max(f64::MIN_POSITIVE);
    // Points after the scan's stop may have a pole between them that nobody has looked for,
    // which would pass for a zero. And looking at f'' at every point may take only a part of
    // the work.
    let scanned = scan
        .stopped
        .map_or(xs.len(), |stop| xs.partition_point(|&x| x <= stop.x));
    let mut meter = Meter::new(budget.max_work);
    let curvature = curvature(calculus, samples, scanned, budget.looking(), &mut meter);
    let points = curvature.len();
    let stop = |i: usize, reason: Reason| xs.get(i).map(|&x| Stop { x, reason });
    let mut stopped = None;
    if points < xs.len() {
        // At the last point that is looked at: without the next one, nothing can be said of it.
        let reason = match scan.stopped {
            Some(stop) if points == scanned => stop.reason,
            _ => Reason::WorkUsed,
        };
        stopped = stop(points.saturating_sub(1), reason);
    }
    let xs = xs.get(..points).unwrap_or(xs);
    let pairs = bridgeable(xs, ys, scan, tolerance);
    let f = |x: f64| calculus.f().eval(x);
    // The typical size of f: the median, because near a pole f is huge. Noise floors for f,
    // f' and f'' scale from it and the domain's width: below them a derivative's value is
    // rounding noise (`(x^2 - 1)/(x - 1)` has f'' = 0 up to rounding).
    let scale = median(ys.iter().copied());
    let width = (max - min).max(f64::MIN_POSITIVE);
    let floor1 = 1e-8 * scale / width;
    let floor2 = 1e-8 * scale / (width * width);
    let above = |v: f64, floor: f64| if v.abs() <= floor { 0.0 } else { v };
    let d1 = |x: f64| above(calculus.d1(x), floor1);
    let first = ds.iter().take(points).map(|&v| above(v, floor1)).collect();
    let floor = floor2.max(1e-9 * median(curvature.iter().copied()));
    let d2 = |x: f64| above(calculus.d2(x), floor);
    let second = curvature.iter().map(|&v| above(v, floor)).collect();
    let work = calculus.f().work();
    let mut searches = [
        (
            Sought::new(
                &f,
                work,
                ys.iter().take(points).copied().collect(),
                Some(1e-12 * scale),
            ),
            FeatureKind::Zero,
        ),
        // Extrema: sign changes of f'.
        (
            Sought::new(&d1, calculus.d1_work(), first, None),
            FeatureKind::Minimum,
        ),
        // Inflections: sign changes of f'', ignoring values indistinguishable from 0.
        (
            Sought::new(&d2, calculus.d2_work(), second, None),
            FeatureKind::Inflection,
        ),
    ];
    let mut out = Vec::new();
    let mut found = Vec::new();
    'points: for i in 0..points {
        for (sought, kind) in &mut searches {
            found.clear();
            let complete = roots_at(sought, xs, &pairs, i, &mut meter, &mut found);
            for &(x, before, after) in &found {
                let (kind, y) = match kind {
                    FeatureKind::Zero => (*kind, 0.0),
                    FeatureKind::Minimum if before > 0.0 && after < 0.0 => {
                        (FeatureKind::Maximum, f(x))
                    }
                    _ => (*kind, f(x)),
                };
                out.push(Feature::point(kind, x, Some(y)));
            }
            if complete.is_none() || meter.spend(total(found.len(), work)).is_none() {
                // A dip around this point begins at the one before.
                stopped = Stop::earlier(stopped, stop(i.saturating_sub(1), Reason::WorkUsed));
                break 'points;
            }
        }
    }
    for span in &scan.undefined {
        for edge in [span.start, span.end] {
            if edge > min && edge < max && f(edge).abs() <= 1e-12 * scale.max(1.0) {
                out.push(Feature::point(FeatureKind::Zero, edge, Some(0.0)));
            }
        }
    }
    out.extend(scan.singularities.iter().map(of_singularity));
    out.extend(unsearched(calculus.f(), scan, [min, max]));
    if let Some(stop) = stopped {
        out.retain(|feature| feature.x < stop.x);
        for feature in &mut out {
            feature.end = feature.end.min(stop.x);
        }
    }
    listed(out, stopped, max, tolerance, budget.max_features)
}

/// What needs no search: the scan's spans, and the limits beyond the domain.
fn unsearched(f: &Expr, scan: &Scan, [min, max]: [f64; 2]) -> Vec<Feature> {
    let mut out = Vec::new();
    out.extend(scan.undefined.iter().map(|span| Feature {
        kind: FeatureKind::Undefined,
        x: span.start,
        end: span.end,
        y: None,
    }));
    out.extend(scan.offscreen.iter().map(|span| Feature {
        kind: FeatureKind::Offscreen { above: span.above },
        x: span.span.start,
        end: span.span.end,
        y: None,
    }));
    for (right, edge) in [(false, min), (true, max)] {
        if let Some(limit) = limit_at_infinity(f, edge, right) {
            let kind = FeatureKind::HorizontalAsymptote { right };
            out.push(Feature::point(kind, edge, Some(limit)));
        }
    }
    out
}

/// The features in order, without duplicates and at most `most` of them, and a last entry for
/// the rest of the domain when they are not all.
fn listed(
    mut out: Vec<Feature>,
    mut stopped: Option<Stop>,
    max: f64,
    tolerance: f64,
    most: usize,
) -> Vec<Feature> {
    // Duplicates of one feature (a zero found from both sides of a grid point) are merged
    // within each kind, then the features are put in x order.
    out.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.x.total_cmp(&b.x)));
    out.dedup_by(|b, a| a.kind == b.kind && (a.x - b.x).abs() <= tolerance);
    out.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.kind.cmp(&b.kind)));
    if let Some(next) = out.get(most).map(|feature| feature.x) {
        out.truncate(most);
        // The list does not end between two features of one place, such as a zero that is an
        // inflection point too, or it would not be complete up to where it says.
        let whole = out.partition_point(|feature| feature.x < next - tolerance);
        if whole > 0 {
            out.truncate(whole);
        }
        let full = out.last().map(|last| Stop {
            x: last.x,
            reason: Reason::ListFull,
        });
        stopped = Stop::earlier(full, stopped);
    }
    if let Some(stop) = stopped.filter(|stop| stop.x < max) {
        let at = out.partition_point(|feature| feature.x <= stop.x);
        out.insert(at, Feature::rest(stop, max));
    }
    out
}

fn of_singularity(singularity: &Singularity) -> Feature {
    let (kind, y) = match singularity.kind {
        SingularityKind::Pole => (FeatureKind::VerticalAsymptote, None),
        SingularityKind::Hole => (
            FeatureKind::Hole,
            match singularity.left {
                Approach::Value(v) => Some(v),
                _ => None,
            },
        ),
        _ => (FeatureKind::Jump, None),
    };
    Feature::point(kind, singularity.x, y)
}

/// For each point and the next one, whether a root may be looked for between them: both have a
/// value, and no singular point or undefined span is between them.
fn bridgeable(xs: &[f64], ys: &[f64], scan: &Scan, tolerance: f64) -> Vec<bool> {
    // Both lists are in increasing x, and the spans do not overlap.
    xs.windows(2)
        .zip(ys.windows(2))
        .map(|(x, y)| {
            let (p, q) = (x[0], x[1]);
            let after = |at: usize| scan.singularities.get(at);
            let next = scan.singularities.partition_point(|s| s.x <= p - tolerance);
            let begun = scan.undefined.partition_point(|s| s.start < q + tolerance);
            let last = begun.checked_sub(1).and_then(|at| scan.undefined.get(at));
            y[0].is_finite()
                && y[1].is_finite()
                && after(next).is_none_or(|s| s.x >= q + tolerance)
                && last.is_none_or(|s| s.end <= p - tolerance)
        })
        .collect()
}

/// `f''` at the first `points` samples, or at as many as the search can afford to look at
/// within `most` of its work.
///
/// Where `f''` is too costly for that, it is evaluated only where it can change its sign: the
/// samples of `f'` are known, and between two of them `f'` rises or falls. Elsewhere its slope
/// between the neighbours stands in for `f''`, whose sign alone counts there. So every root is
/// still found on `f''` itself.
fn curvature(
    calculus: &Calculus,
    samples: Samples<'_>,
    points: usize,
    most: u64,
    meter: &mut Meter,
) -> Vec<f64> {
    let Samples { xs, ys, ds } = samples;
    let each = calculus.d2_work();
    if total(points, each) <= most {
        // Always enough: the rest of the work is more than this.
        let _ = meter.spend(total(points, each));
        return xs.iter().take(points).map(|&x| calculus.d2(x)).collect();
    }
    // How far rounding can move f': more for a difference than for an expression.
    let exact = calculus.d1.is_some();
    let noise = |i: usize| -> Option<f64> {
        let (x, y, d) = (xs.get(i)?, ys.get(i)?, ds.get(i)?);
        Some(if exact {
            1e-12 * d.abs()
        } else {
            1e-9 * (d.abs() + y.abs() / x.abs().max(1.0))
        })
    };
    // The slope of f' at each point between its neighbours; `None` where it does not show the
    // sign of f''.
    let slope = |i: usize| -> Option<f64> {
        let (a, b) = (i.saturating_sub(1), (i + 1).min(xs.len() - 1));
        let rise = ds.get(b)? - ds.get(a)?;
        let run = xs.get(b)? - xs.get(a)?;
        (rise.is_finite() && rise.abs() > noise(a)? + noise(b)?).then_some(rise / run)
    };
    let slopes: Vec<Option<f64>> = (0..xs.len().min(points + NEAR)).map(slope).collect();
    let clear = |i: usize| {
        let near = slopes.get(i.saturating_sub(NEAR)..(i + NEAR + 1).min(slopes.len()));
        let mut signs = near.unwrap_or_default().iter().map(|s| s.map(|s| s > 0.0));
        let first = signs.next().flatten();
        first.is_some() && signs.all(|sign| sign == first)
    };
    // f' is the same number all around: no slope that could change its sign.
    let flat = |i: usize| {
        let near = ds.get(i.saturating_sub(NEAR)..(i + NEAR + 1).min(ds.len()));
        let near = near.unwrap_or_default();
        let first = near.first().map(|d| d.to_bits());
        near.iter()
            .all(|d| d.is_finite() && Some(d.to_bits()) == first)
    };
    let mut looking = Meter::new(most);
    let mut out = Vec::with_capacity(points);
    for (i, &x) in xs.iter().enumerate().take(points) {
        let known = slopes.get(i).copied().flatten().filter(|_| clear(i));
        let value = match known {
            Some(slope) => slope,
            // No root is looked for beside an undefined sample.
            None if ys.get(i).is_none_or(|y| !y.is_finite()) => f64::NAN,
            None if flat(i) => 0.0,
            None if looking.spend(each).is_some() => calculus.d2(x),
            None => break,
        };
        out.push(value);
    }
    let _ = meter.spend(looking.used());
    out
}

/// How many points around one must agree before the slope of `f'` stands in for `f''`.
const NEAR: usize = 2;

/// The median magnitude of the finite values.
fn median(values: impl Iterator<Item = f64>) -> f64 {
    let mut magnitudes: Vec<f64> = values.filter(|v| v.is_finite()).map(f64::abs).collect();
    magnitudes.sort_by(f64::total_cmp);
    magnitudes.get(magnitudes.len() / 2).copied().unwrap_or(0.0)
}

/// The roots of a function at point `i` of `xs`, between it and the next where `pairs` allows,
/// and in a dip around it, as `(x, sign before, sign after)`. `None` when the work runs out.
#[expect(
    clippy::many_single_char_names,
    reason = "the usual names of the numerical method"
)]
fn roots_at(
    sought: &mut Sought<'_>,
    xs: &[f64],
    pairs: &[bool],
    i: usize,
    meter: &mut Meter,
    out: &mut Vec<(f64, f64, f64)>,
) -> Option<()> {
    let ok = |i: usize| pairs.get(i).copied().unwrap_or(false);
    let (Some(&x), Some(&v)) = (xs.get(i), sought.values.get(i)) else {
        return Some(());
    };
    let before = i
        .checked_sub(1)
        .filter(|&j| ok(j))
        .and_then(|j| sought.values.get(j))
        .copied();
    let after = sought.values.get(i + 1).copied().filter(|_| ok(i));
    let double = sought.tiny.is_some();
    // An exact zero at a point.
    if v == 0.0 {
        match (before, after) {
            (Some(b), Some(a)) if b != 0.0 && a != 0.0 && (b < 0.0) != (a < 0.0) => {
                out.push((x, b, a));
            }
            (Some(b), Some(a)) if double && b != 0.0 && a != 0.0 => out.push((x, b, a)),
            (None, Some(a)) if double && a != 0.0 => out.push((x, 0.0, a)),
            (Some(b), None) if double && b != 0.0 => out.push((x, b, 0.0)),
            _ => {}
        }
    }
    // A sign change to the next point.
    if let (Some(a), Some(&next)) = (after, xs.get(i + 1))
        && v != 0.0
        && a != 0.0
        && (v < 0.0) != (a < 0.0)
    {
        out.push((bisect(sought, x, next, v < 0.0, meter)?, v, a));
    }
    // Dips of |g| that do not change sign, inside allowed pairs only.
    while let Some(dip) = sought.dips.next_if(|dip| dip.at == i) {
        let (Some(&lo), Some(&hi)) = (xs.get(dip.lo), xs.get(dip.hi)) else {
            continue;
        };
        let (Some(&b), Some(&a)) = (sought.values.get(dip.lo), sought.values.get(dip.hi)) else {
            continue;
        };
        if !(dip.lo..dip.hi).all(ok) {
            continue;
        }
        let toward = if dip.negative { -1.0 } else { 1.0 };
        let xm = golden(sought, lo, hi, toward, meter)?;
        let vm = sought.at(xm, meter)?;
        if vm.is_finite() && vm != 0.0 && (vm < 0.0) != dip.negative {
            out.push((bisect(sought, lo, xm, dip.negative, meter)?, b, vm));
            out.push((bisect(sought, xm, hi, vm < 0.0, meter)?, vm, a));
        } else if sought.tiny.is_some_and(|tiny| vm.abs() <= tiny) {
            out.push((xm, b, a));
        }
    }
    Some(())
}

/// Where `g` changes sign between `a` and `b`, to the last bit; `a_negative` is the sign of
/// `g(a)`. `None` when the work runs out.
#[expect(
    clippy::many_single_char_names,
    reason = "the usual names of the numerical method"
)]
fn bisect(
    g: &Sought<'_>,
    mut a: f64,
    mut b: f64,
    a_negative: bool,
    meter: &mut Meter,
) -> Option<f64> {
    for _ in 0..200 {
        let m = f64::midpoint(a, b);
        if m <= a || m >= b {
            break;
        }
        let v = g.at(m, meter)?;
        // Exactly zero, or undefined: the kink of `abs` has no derivative at the root.
        if v == 0.0 || v.is_nan() {
            return Some(m);
        }
        if (v < 0.0) == a_negative {
            a = m;
        } else {
            b = m;
        }
    }
    let (at_b, at_a) = (g.at(b, meter)?, g.at(a, meter)?);
    Some(if at_b.abs() < at_a.abs() { b } else { a })
}

/// The point between `a` and `b` where `sign * g` is smallest (golden-section search).
#[expect(
    clippy::many_single_char_names,
    reason = "the usual names of the numerical method"
)]
fn golden(g: &Sought<'_>, mut a: f64, mut b: f64, sign: f64, meter: &mut Meter) -> Option<f64> {
    const R: f64 = 0.618_033_988_749_894_9;
    let mut c = b - R * (b - a);
    let mut d = a + R * (b - a);
    let mut fc = sign * g.at(c, meter)?;
    let mut fd = sign * g.at(d, meter)?;
    for _ in 0..120 {
        if (b - a).abs() <= 4.0 * f64::EPSILON * a.abs().max(b.abs()).max(f64::MIN_POSITIVE) {
            break;
        }
        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = b - R * (b - a);
            fc = sign * g.at(c, meter)?;
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + R * (b - a);
            fd = sign * g.at(d, meter)?;
        }
    }
    Some(if fc < fd { c } else { d })
}

/// The limit of `f` as `x` goes to infinity beyond `edge` (`right`) or to minus infinity,
/// when it exists and `f` is not constant there; read at `edge · 4^k`, `k` up to 30.
fn limit_at_infinity(f: &Expr, edge: f64, right: bool) -> Option<f64> {
    let start = edge.abs().max(1.0);
    let sign = if right { 1.0 } else { -1.0 };
    let mut values = Vec::with_capacity(31);
    // 4^k by repeated exact multiplication: no platform `powi` (ADR-0013 §1, F-204).
    let mut scale = 1.0;
    for _ in 0..=30 {
        let v = f.eval(sign * start * scale);
        scale *= 4.0;
        if !v.is_finite() {
            return None;
        }
        values.push(v);
    }
    let (first, last) = (values.first()?, values.last()?);
    let first_step = (values.get(1)? - first).abs();
    let last_step = (last - values.get(29)?).abs();
    let spread = values.iter().fold(0.0_f64, |m, v| m.max((v - last).abs()));
    if spread == 0.0 {
        // Constant out there: no asymptote to speak of.
        return None;
    }
    let settled = last_step <= 1e-6 * first_step || last_step <= 1e-15 * (1.0 + last.abs());
    if !settled {
        return None;
    }
    Some(if last.abs() <= 1e-12 * (1.0 + spread) {
        0.0
    } else {
        *last
    })
}

#[cfg(test)]
mod tests;
