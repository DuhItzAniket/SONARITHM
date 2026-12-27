// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Singular points and spans of a sampled function (C03-T02, A11Y-28): poles, holes and
//! jumps, regions where the function is undefined, and spans off a y-window.
//!
//! The grid alone misses a pole or a hole between two samples, so the scan works from the
//! expression's [guards](crate::expr::Expr::guards): every discontinuity of a function in
//! the language sits at a zero of one of them. Each guard is sampled on the grid; sign
//! changes are bisected to the last bit, and a local minimum of its magnitude is refined by
//! golden-section search, which finds double zeros (`1/x^2`) and pairs of zeros inside one
//! grid step (a narrow undefined region). Each zero is then classified from the function's
//! one-sided limits, read from samples ever closer to it. All of this is deterministic. Its
//! work is counted, and a scan that runs out says up to where it is complete
//! ([`Scan::stopped`]). "Undefined" is said only of places where the function was evaluated
//! and has no value: a place that was not looked at is not undefined (F-316).

use crate::expr::{Expr, Guard, GuardKind};
use crate::work::{Meter, Reason, Stop, affordable, total};

/// How the function behaves on one side of a point.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Approach {
    /// It tends to this value.
    Value(f64),
    /// It grows without bound, upwards.
    PlusInfinity,
    /// It grows without bound, downwards.
    MinusInfinity,
    /// It is undefined there, or oscillates without a limit.
    Undefined,
}

impl Approach {
    const fn is_infinite(self) -> bool {
        matches!(self, Self::PlusInfinity | Self::MinusInfinity)
    }
}

/// What kind of singular point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SingularityKind {
    /// A vertical asymptote: infinite on at least one side.
    Pole,
    /// A removable singularity: undefined at the point, with the same finite limit on both
    /// sides.
    Hole,
    /// A jump discontinuity: different finite limits on the two sides.
    Jump,
}

/// A pole, hole or jump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Singularity {
    /// Where it is.
    pub x: f64,
    /// What it is.
    pub kind: SingularityKind,
    /// The limit from the left.
    pub left: Approach,
    /// The limit from the right.
    pub right: Approach,
}

/// An interval of `x`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// The start.
    pub start: f64,
    /// The end.
    pub end: f64,
}

/// A span where the function is defined but outside the y-window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offscreen {
    /// The span.
    pub span: Span,
    /// Above the window (otherwise below).
    pub above: bool,
}

/// What a scan found, in increasing `x`.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Scan {
    /// Poles, holes and jumps.
    pub singularities: Vec<Singularity>,
    /// Spans where the function is undefined, apart from single points.
    pub undefined: Vec<Span>,
    /// Spans off the y-window, when one was given.
    pub offscreen: Vec<Offscreen>,
    /// Where the scan stopped before the end, if it did. Nothing is said about what comes after.
    pub stopped: Option<Stop>,
    /// The work the scan used ([`Expr::work`]), without that of its samples.
    pub work: u64,
}

/// The scan's limits. Engineering safety limits, not research defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScanBudget {
    /// The most work the scan may use besides its samples, in nodes ([`Expr::work`]).
    pub max_work: u64,
    /// The most singular points and spans reported.
    pub max_features: usize,
}

impl ScanBudget {
    /// 90 000 000 nodes, at most about 0.4 s on HW-01, and 1000 features.
    pub const DEFAULT: Self = Self {
        max_work: 90_000_000,
        max_features: 1000,
    };
}

/// A zero of a guard, before classification.
#[derive(Clone, Copy, Debug)]
struct Candidate {
    x: f64,
    kind: GuardKind,
}

/// Scans `f` over the increasing grid `xs` (at least two points), with an optional
/// y-window `[low, high]` for off-screen spans.
#[must_use]
pub fn scan(f: &Expr, xs: &[f64], window: Option<[f64; 2]>, budget: &ScanBudget) -> Scan {
    let ys: Vec<f64> = xs.iter().map(|&x| f.eval(x)).collect();
    scan_sampled(f, xs, &ys, window, budget)
}

/// [`scan`] with the values `ys` of `f` at `xs`, which it does not evaluate again.
pub(crate) fn scan_sampled(
    f: &Expr,
    xs: &[f64],
    ys: &[f64],
    window: Option<[f64; 2]>,
    budget: &ScanBudget,
) -> Scan {
    let (Some(&min), Some(&max)) = (xs.first(), xs.last()) else {
        return Scan::default();
    };
    if xs.len() < 2 || max <= min {
        return Scan::default();
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "grids are far below 2^52 points"
    )]
    let step = (max - min) / (xs.len() - 1) as f64;
    let guards = f.guards();
    // Looking at every point (each guard there, and f half way to the next one) may take half
    // of the work, so that something is left to refine what is seen.
    let each = guards
        .iter()
        .fold(f.work(), |sum, guard| sum.saturating_add(guard.expr.work()));
    let points = affordable(xs.len(), each, budget.max_work / 2);
    let between = total(points, f.work());
    let mut meter = Meter::new(budget.max_work.saturating_sub(between));
    let classifying = CLASSIFYING.saturating_mul(f.work());
    let (mut candidates, mut stopped) = guard_zeros(&guards, xs, points, classifying, &mut meter);
    let set_aside = total(candidates.len(), classifying);
    candidates.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.kind.cmp(&b.kind)));
    // One candidate per place, the strongest kind first (Denominator < Pole < Step < Domain).
    let tolerance = 1e-9 * (max - min);
    let mut unique: Vec<Candidate> = Vec::new();
    for candidate in candidates {
        match unique.last_mut() {
            Some(last) if (candidate.x - last.x).abs() <= tolerance => {
                if candidate.kind < last.kind {
                    last.kind = candidate.kind;
                }
            }
            _ => unique.push(candidate),
        }
    }
    let mut singularities = Vec::new();
    // The work for this was set aside as the candidates were found.
    let mut classified = Meter::new(set_aside);
    for candidate in &unique {
        if candidate.x <= min || candidate.x >= max {
            continue;
        }
        let Some(found) = classify(f, *candidate, step, &mut classified) else {
            stopped = Stop::earlier(stopped, stop_before(xs, candidate.x));
            break;
        };
        singularities.extend(found);
    }
    meter.refund(set_aside - classified.used());
    let mut meter = meter.up_to(budget.max_work);
    let mut points: Vec<(f64, Option<f64>)> = xs
        .iter()
        .copied()
        .zip(ys.iter().copied().map(Some))
        .collect();
    let searched = |x: f64, stopped: Option<Stop>| stopped.is_none_or(|stop| x <= stop.x);
    points.extend(
        unique
            .iter()
            .map(|c| c.x)
            .filter(|&x| x > min && x < max && searched(x, stopped))
            .map(|x| (x, None)),
    );
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    #[expect(clippy::float_cmp, reason = "a zero found exactly at a grid point")]
    points.dedup_by(|b, a| a.0 == b.0);
    let undefined = undefined_spans(f, &points, &singularities, &mut meter, &mut stopped);
    let offscreen = window.map_or_else(Vec::new, |window| {
        offscreen_spans(f, &points, window, &mut meter, &mut stopped)
    });
    let mut scan = Scan {
        singularities,
        undefined,
        offscreen,
        stopped,
        work: meter.used(),
    };
    scan.keep(budget.max_features, window.is_some());
    if let Some(stop) = scan.stopped {
        // A full list has what is at the stop too.
        let full = stop.reason == Reason::ListFull;
        let before = |x: f64| x < stop.x || (full && x <= stop.x);
        scan.singularities.retain(|s| before(s.x));
        scan.undefined = clipped(&scan.undefined, stop.x);
        scan.offscreen.retain(|s| s.span.start < stop.x);
        for offscreen in &mut scan.offscreen {
            offscreen.span.end = offscreen.span.end.min(stop.x);
        }
    }
    scan
}

impl Scan {
    /// Keeps at most `most` singular points and undefined spans, or with a y-window at most
    /// `most` spans off it: a scan with one is made for those, and the others do not end it.
    fn keep(&mut self, most: usize, window: bool) {
        let full = |x: Option<f64>| {
            x.map(|x| Stop {
                x,
                reason: Reason::ListFull,
            })
        };
        if window {
            if self.offscreen.len() > most {
                self.offscreen.truncate(most);
                let end = self.offscreen.last().map(|s| s.span.end);
                self.stopped = Stop::earlier(self.stopped, full(end));
            }
            return;
        }
        if self.singularities.len() > most {
            self.singularities.truncate(most);
            let end = self.singularities.last().map(|s| s.x);
            self.stopped = Stop::earlier(self.stopped, full(end));
        }
        if self.undefined.len() > most {
            self.undefined.truncate(most);
            let end = self.undefined.last().map(|s| s.end);
            self.stopped = Stop::earlier(self.stopped, full(end));
        }
    }
}

/// `spans` before `x`: nothing is said about what comes after it.
fn clipped(spans: &[Span], x: f64) -> Vec<Span> {
    spans
        .iter()
        .filter(|span| span.start < x)
        .map(|span| Span {
            start: span.start,
            end: span.end.min(x),
        })
        .collect()
}

/// Evaluations of `f` for one candidate, at most: 7 on each side and one there to classify it,
/// then there again and half way to the next point.
const CLASSIFYING: u64 = 17;

/// The stop for work that ran out at `x`: everything up to the point of `xs` before it.
fn stop_before(xs: &[f64], x: f64) -> Option<Stop> {
    let at = xs.partition_point(|&point| point < x).saturating_sub(1);
    xs.get(at).map(|&x| Stop {
        x,
        reason: Reason::WorkUsed,
    })
}

/// The values of a guard, with what its zeros need.
struct Watched<'a> {
    guard: &'a Guard,
    values: Vec<f64>,
    /// Below this a value is 0 but for rounding.
    tiny: f64,
    dips: std::iter::Peekable<std::vec::IntoIter<Dip>>,
}

/// The zeros of the guards on the first `points` of `xs`: points where one is zero, bisected
/// sign changes, and refined local minima of the magnitude. From left to right for all guards
/// together, so that when the work runs out, everything before one place has been found. Takes
/// `classifying` for each zero, or there would be nothing left to say what it is.
fn guard_zeros(
    guards: &[Guard],
    xs: &[f64],
    points: usize,
    classifying: u64,
    meter: &mut Meter,
) -> (Vec<Candidate>, Option<Stop>) {
    let seen = xs.get(..points).unwrap_or(xs);
    let stop = |i: usize| {
        xs.get(i).map(|&x| Stop {
            x,
            reason: Reason::WorkUsed,
        })
    };
    let mut stopped = if points < xs.len() {
        stop(points.saturating_sub(1))
    } else {
        None
    };
    let mut watched: Vec<Watched> = Vec::with_capacity(guards.len());
    for guard in guards {
        if meter.spend(total(seen.len(), guard.expr.work())).is_none() {
            // Never with half of the work kept for this, but then nothing has been searched.
            return (Vec::new(), stop(0));
        }
        let values: Vec<f64> = seen.iter().map(|&x| guard.expr.eval(x)).collect();
        // The typical size of g (the median: near a pole of g it is huge).
        let mut magnitudes: Vec<f64> = values
            .iter()
            .filter(|v| v.is_finite())
            .map(|v| v.abs())
            .collect();
        magnitudes.sort_by(f64::total_cmp);
        let scale = magnitudes.get(magnitudes.len() / 2).copied().unwrap_or(0.0);
        watched.push(Watched {
            guard,
            tiny: 1e-12 * scale.max(f64::MIN_POSITIVE),
            dips: dips(&values).into_iter().peekable(),
            values,
        });
    }
    let mut out = Vec::new();
    'points: for i in 0..seen.len() {
        for w in &mut watched {
            let before = out.len();
            let looked = zeros_at(w, seen, i, meter, &mut out);
            let kept = meter.spend(total(out.len() - before, classifying));
            if looked.is_none() || kept.is_none() {
                out.truncate(before);
                // A dip around this point begins at the one before.
                stopped = Stop::earlier(stopped, stop(i.saturating_sub(1)));
                break 'points;
            }
        }
    }
    if let Some(stop) = stopped {
        let found = out.len();
        out.retain(|candidate: &Candidate| candidate.x < stop.x);
        meter.refund(total(found - out.len(), classifying));
    }
    (out, stopped)
}

/// The zeros of one guard at point `i`, between it and the next, and in a dip around it;
/// `None` when the work runs out.
#[expect(
    clippy::many_single_char_names,
    reason = "the usual names of the numerical method"
)]
fn zeros_at(
    w: &mut Watched,
    xs: &[f64],
    i: usize,
    meter: &mut Meter,
    out: &mut Vec<Candidate>,
) -> Option<()> {
    let g = &w.guard.expr;
    let kind = w.guard.kind;
    let mut push = |x: f64| out.push(Candidate { x, kind });
    let (Some(&x), Some(&v)) = (xs.get(i), w.values.get(i)) else {
        return Some(());
    };
    if v == 0.0 {
        push(x);
    }
    if let (Some(&x1), Some(&v1)) = (xs.get(i + 1), w.values.get(i + 1))
        && v.is_finite()
        && v1.is_finite()
        && v != 0.0
        && v1 != 0.0
        && (v < 0.0) != (v1 < 0.0)
    {
        push(bisect(g, x, x1, v < 0.0, meter)?);
    }
    // Dips of |g| that do not change sign on the grid: refine each and look for zeros.
    while let Some(dip) = w.dips.next_if(|dip| dip.at == i) {
        let (Some(&lo), Some(&hi)) = (xs.get(dip.lo), xs.get(dip.hi)) else {
            continue;
        };
        // Towards zero: the lowest point of a positive dip, the highest of a negative one.
        let toward = if dip.negative { -1.0 } else { 1.0 };
        let xm = golden_minimum(g, lo, hi, toward, meter)?;
        let vm = meter.eval(g, xm)?;
        if vm.is_finite() && vm != 0.0 && (vm < 0.0) != dip.negative {
            push(bisect(g, lo, xm, dip.negative, meter)?);
            push(bisect(g, xm, hi, vm < 0.0, meter)?);
        } else if vm.abs() <= w.tiny {
            push(xm);
        }
    }
    Some(())
}

/// An interval where `|g|` dips without a sign change on the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Dip {
    /// The grid point it was seen at.
    pub(crate) at: usize,
    /// The grid point where it begins: `at` or the one before.
    pub(crate) lo: usize,
    /// The grid point where it ends: `at` or the one after.
    pub(crate) hi: usize,
    /// Whether `g` is negative there.
    pub(crate) negative: bool,
}

/// The intervals where `|g|` dips without a sign change on the grid: around each interior
/// local minimum of `|g|`, the first or last interval when `|g|` falls towards that end of the
/// domain, where a dip shows only at the end point, and both intervals next to a grid point
/// where `g` is exactly 0. In the order of the points they were seen at.
pub(crate) fn dips(values: &[f64]) -> Vec<Dip> {
    let usable = |v: f64| v.is_finite() && v != 0.0;
    let same = |a: f64, b: f64| (a < 0.0) == (b < 0.0);
    let mut out = Vec::new();
    for (i, &v) in values.iter().enumerate() {
        // g is exactly 0 at a grid point: a second zero may hide in either neighbouring
        // step without a sign change on the grid (x(x - b) on the grid -4, 0, 4).
        if v == 0.0 {
            for j in [i.checked_sub(1), Some(i + 1)].into_iter().flatten() {
                if let Some(&vj) = values.get(j)
                    && usable(vj)
                {
                    out.push(Dip {
                        at: i,
                        lo: i.min(j),
                        hi: i.max(j),
                        negative: vj < 0.0,
                    });
                }
            }
            continue;
        }
        if !usable(v) {
            continue;
        }
        let dip = |lo: usize, hi: usize| Dip {
            at: i,
            lo,
            hi,
            negative: v < 0.0,
        };
        let before = i.checked_sub(1).and_then(|j| Some((j, *values.get(j)?)));
        match (before, values.get(i + 1).copied()) {
            (Some((j, v0)), Some(v1))
                if usable(v0)
                    && usable(v1)
                    && same(v0, v)
                    && same(v, v1)
                    && v.abs() < v0.abs()
                    && v.abs() <= v1.abs() =>
            {
                out.push(dip(j, i + 1));
            }
            (None, Some(v1)) if usable(v1) && same(v, v1) && v.abs() < v1.abs() => {
                out.push(dip(i, i + 1));
            }
            (Some((j, v0)), None) if usable(v0) && same(v0, v) && v.abs() < v0.abs() => {
                out.push(dip(j, i));
            }
            _ => {}
        }
    }
    out
}

/// The point between `a` and `b` where `g` changes sign, to the last representable bit.
/// `a_negative` is the sign of `g(a)`. `None` when the work runs out.
#[expect(
    clippy::many_single_char_names,
    reason = "the usual names of the numerical method"
)]
fn bisect(g: &Expr, mut a: f64, mut b: f64, a_negative: bool, meter: &mut Meter) -> Option<f64> {
    for _ in 0..200 {
        let m = f64::midpoint(a, b);
        if m <= a || m >= b {
            break;
        }
        let v = meter.eval(g, m)?;
        if v == 0.0 {
            return Some(m);
        }
        if v.is_nan() {
            break;
        }
        if (v < 0.0) == a_negative {
            a = m;
        } else {
            b = m;
        }
    }
    let (at_b, at_a) = (meter.eval(g, b)?, meter.eval(g, a)?);
    Some(if at_b.abs() < at_a.abs() { b } else { a })
}

/// The point between `a` and `b` where `sign * g` is smallest, by golden-section search.
#[expect(
    clippy::many_single_char_names,
    reason = "the usual names of the numerical method"
)]
fn golden_minimum(g: &Expr, mut a: f64, mut b: f64, sign: f64, meter: &mut Meter) -> Option<f64> {
    const R: f64 = 0.618_033_988_749_894_9;
    let mut c = b - R * (b - a);
    let mut d = a + R * (b - a);
    let mut fc = sign * meter.eval(g, c)?;
    let mut fd = sign * meter.eval(g, d)?;
    for _ in 0..120 {
        if (b - a).abs() <= 4.0 * f64::EPSILON * a.abs().max(b.abs()).max(f64::MIN_POSITIVE) {
            break;
        }
        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = b - R * (b - a);
            fc = sign * meter.eval(g, c)?;
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + R * (b - a);
            fd = sign * meter.eval(g, d)?;
        }
    }
    Some(if fc < fd { c } else { d })
}

/// `f` at `x + sign·h` for `h` = 10^-2 to 10^-8 grid steps: the probes of one side.
fn probe(f: &Expr, x: f64, step: f64, sign: f64, meter: &mut Meter) -> Option<[f64; 7]> {
    // 10^-2 to 10^-8 as literals, each correctly rounded: no platform `powi` (ADR-0013 §1).
    const DECADES: [f64; 7] = [1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-7, 1e-8];
    let mut values = [0.0; 7];
    for (value, decade) in values.iter_mut().zip(DECADES) {
        let h = step * decade;
        *value = meter.eval(f, x + sign * h)?;
    }
    Some(values)
}

/// The one-sided limit the probes of [`probe`] show.
fn approach_of(values: &[f64; 7]) -> Approach {
    let Some(&last) = values.last() else {
        return Approach::Undefined;
    };
    if last.is_nan() {
        return Approach::Undefined;
    }
    if last.is_infinite() {
        return if last > 0.0 {
            Approach::PlusInfinity
        } else {
            Approach::MinusInfinity
        };
    }
    if values.iter().any(|v| !v.is_finite()) {
        return Approach::Undefined;
    }
    let first_step = (values[1] - values[0]).abs();
    let last_step = (values[6] - values[5]).abs();
    let scale = 1e-12 * (1.0 + last.abs());
    // A limit: the steps shrink, or the values barely move at all. The second case covers
    // rounding near a hole, such as sin(x)/(x - pi), whose float pi is not exactly pi.
    let total = (last - values[0]).abs();
    if last_step <= scale || last_step <= 0.1 * first_step || total <= 1e-4 * (1.0 + last.abs()) {
        // The most settled sample: closer ones lose digits to rounding.
        let settled = values
            .windows(2)
            .min_by(|a, b| (a[1] - a[0]).abs().total_cmp(&(b[1] - b[0]).abs()))
            .map_or(last, |w| w[1]);
        return Approach::Value(settled);
    }
    let growing = values.windows(2).all(|w| w[1].abs() >= w[0].abs());
    if growing && last_step >= 0.5 * first_step {
        if last > 0.0 {
            Approach::PlusInfinity
        } else {
            Approach::MinusInfinity
        }
    } else {
        Approach::Undefined
    }
}

/// Classifies the candidate at `x` from its one-sided limits; an inner `None` when it is not a
/// singular point (a smooth point, or the edge of an undefined region), an outer one when the
/// work runs out.
#[expect(
    clippy::option_option,
    reason = "running out of work is not the same as no singular point"
)]
fn classify(
    f: &Expr,
    candidate: Candidate,
    step: f64,
    meter: &mut Meter,
) -> Option<Option<Singularity>> {
    let x = candidate.x;
    let below = probe(f, x, step, -1.0, meter)?;
    let above = probe(f, x, step, 1.0, meter)?;
    let (left, right) = (approach_of(&below), approach_of(&above));
    let kind = match (left, right) {
        _ if left.is_infinite() || right.is_infinite() => SingularityKind::Pole,
        (Approach::Value(l), Approach::Value(r)) => {
            let same =
                (l - r).abs() <= 1e-6 * (1.0 + l.abs().max(r.abs())) || closing(&below, &above);
            if !same {
                SingularityKind::Jump
            } else if candidate.kind == GuardKind::Denominator || !meter.eval(f, x)?.is_finite() {
                SingularityKind::Hole
            } else {
                return Some(None);
            }
        }
        _ => return Some(None),
    };
    Some(Some(Singularity {
        x,
        kind,
        left,
        right,
    }))
}

/// Whether the two sides meet at the point, judged from their signed difference at the
/// two closest probes rather than from its size. The difference D(h) between the left and
/// the right value at probe distance h is, to first order, D₀ + C·h, both at a hole (where
/// D₀ = 0 and C = −2f′; the h² terms cancel) and at a jump (D₀ = the jump). The probes are
/// a decade apart (h₅ = 10·h₆), so the line through them meets h = 0 at
/// D₀ = (10·D₆ − D₅)/9. On a pole's steep slope C·h can dwarf a jump, so the gap alone can
/// shrink fivefold over two decades and still converge to the jump (Lane U's review of
/// #445); the extrapolated D₀ tells "converging to 0" from "converging to J" (F-201).
fn closing(below: &[f64; 7], above: &[f64; 7]) -> bool {
    let (Some(&l5), Some(&r5), Some(&l6), Some(&r6)) =
        (below.get(5), above.get(5), below.get(6), above.get(6))
    else {
        return false;
    };
    let (d5, d6) = (l5 - r5, l6 - r6);
    if !(d5.is_finite() && d6.is_finite()) {
        return false;
    }
    let limit = (10.0 * d6 - d5) / 9.0;
    let scale = l6.abs().max(r6.abs());
    limit.abs() <= 1e-6 * (1.0 + scale)
}

/// The last point between `defined` and `undefined` where `f` is not `NaN`; `None` when the
/// work runs out.
fn edge(f: &Expr, mut defined: f64, mut undefined: f64, meter: &mut Meter) -> Option<f64> {
    for _ in 0..200 {
        let m = f64::midpoint(defined, undefined);
        if m.to_bits() == defined.to_bits() || m.to_bits() == undefined.to_bits() {
            break;
        }
        if meter.eval(f, m)?.is_nan() {
            undefined = m;
        } else {
            defined = m;
        }
    }
    Some(defined)
}

/// Spans where `f` is `NaN`, found on `points` (with the values that are known) and the
/// midpoints between them, with their edges bisected. A single undefined point at a
/// singularity is not a span. Looks no further than the stop, because two undefined samples do
/// not make the function undefined between them.
fn undefined_spans(
    f: &Expr,
    points: &[(f64, Option<f64>)],
    singularities: &[Singularity],
    meter: &mut Meter,
    stopped: &mut Option<Stop>,
) -> Vec<Span> {
    let before = |x: f64, stopped: Option<Stop>| stopped.is_none_or(|stop| x <= stop.x);
    let mut dense: Vec<(f64, bool)> = Vec::with_capacity(points.len() * 2);
    for (i, &(p, known)) in points.iter().enumerate() {
        if !before(p, *stopped) {
            break;
        }
        let Some(value) = known.or_else(|| meter.eval(f, p)) else {
            *stopped = Stop::earlier(*stopped, stop_at(points, i));
            break;
        };
        dense.push((p, value.is_nan()));
        if let Some(&(q, _)) = points.get(i + 1)
            && before(q, *stopped)
        {
            let middle = f64::midpoint(p, q);
            let Some(value) = meter.eval(f, middle) else {
                *stopped = Stop::earlier(*stopped, stop_at(points, i + 1));
                break;
            };
            dense.push((middle, value.is_nan()));
        }
    }
    let (Some(&(min, _)), Some(&(max, _))) = (dense.first(), dense.last()) else {
        return Vec::new();
    };
    let tolerance = 1e-9 * (max - min);
    let mut spans = Vec::new();
    let mut i = 0;
    while let Some(&(first, nan)) = dense.get(i) {
        if !nan {
            i += 1;
            continue;
        }
        let mut j = i;
        while dense.get(j + 1).is_some_and(|&(_, nan)| nan) {
            j += 1;
        }
        let Some(&(last, _)) = dense.get(j) else {
            break;
        };
        // A run that is only the point of a pole or hole (perhaps several samples within a
        // float step of it) is that point, not a span.
        let near = singularities.partition_point(|s| s.x < last - tolerance);
        let at_singularity = singularities
            .get(near)
            .is_some_and(|s| s.x <= first + tolerance);
        // Nor does the point of a stop say anything of what is beside it: nobody has looked
        // whether it is a hole.
        let at_stop = stopped.is_some_and(|stop| first >= stop.x);
        if !at_singularity && !at_stop {
            let mut refine = |defined: f64, undefined: f64| {
                edge(f, defined, undefined, meter).unwrap_or_else(|| {
                    let x = defined.min(undefined);
                    let reason = Reason::WorkUsed;
                    *stopped = Stop::earlier(*stopped, Some(Stop { x, reason }));
                    undefined
                })
            };
            let start = match i.checked_sub(1).and_then(|k| dense.get(k)) {
                Some(&(before, _)) => refine(before, first),
                None => min,
            };
            let end = match dense.get(j + 1) {
                Some(&(after, _)) => refine(after, last),
                None => max,
            };
            spans.push(Span { start, end });
        }
        i = j + 1;
    }
    spans
}

/// The stop for work that ran out at point `i`: everything up to the point before.
fn stop_at(points: &[(f64, Option<f64>)], i: usize) -> Option<Stop> {
    points.get(i.saturating_sub(1)).map(|&(x, _)| Stop {
        x,
        reason: Reason::WorkUsed,
    })
}

/// Spans of `points` where `f` is defined but above or below `window`, with their edges
/// bisected against the window's bounds.
#[expect(
    clippy::many_single_char_names,
    reason = "the usual names of the numerical method"
)]
fn offscreen_spans(
    f: &Expr,
    points: &[(f64, Option<f64>)],
    window: [f64; 2],
    meter: &mut Meter,
    stopped: &mut Option<Stop>,
) -> Vec<Offscreen> {
    let [low, high] = window;
    let side = |v: f64| -> Option<bool> {
        if v.is_nan() {
            None
        } else if v > high {
            Some(true)
        } else if v < low {
            Some(false)
        } else {
            None
        }
    };
    let mut values = Vec::with_capacity(points.len());
    for (i, &(x, known)) in points.iter().enumerate() {
        let Some(value) = known.or_else(|| meter.eval(f, x)) else {
            *stopped = Stop::earlier(*stopped, stop_at(points, i));
            break;
        };
        values.push(value);
    }
    let points: Vec<f64> = points.iter().map(|&(x, _)| x).take(values.len()).collect();
    let mut spans: Vec<Offscreen> = Vec::new();
    let mut i = 0;
    while i < points.len() {
        let Some(above) = values.get(i).copied().and_then(side) else {
            i += 1;
            continue;
        };
        let mut j = i;
        while values.get(j + 1).copied().and_then(side) == Some(above) {
            j += 1;
        }
        // Where f crosses the window's bound; the point outside when the work runs out.
        let mut cross = |inside: f64, outside: f64| {
            let mut a = inside;
            let mut b = outside;
            for _ in 0..200 {
                let m = f64::midpoint(a, b);
                if m.to_bits() == a.to_bits() || m.to_bits() == b.to_bits() {
                    break;
                }
                let Some(v) = meter.eval(f, m) else {
                    let x = inside.min(outside);
                    let reason = Reason::WorkUsed;
                    *stopped = Stop::earlier(*stopped, Some(Stop { x, reason }));
                    return outside;
                };
                if side(v) == Some(above) {
                    b = m;
                } else if v.is_nan() {
                    break;
                } else {
                    a = m;
                }
            }
            b
        };
        let (Some(&first), Some(&last)) = (points.get(i), points.get(j)) else {
            break;
        };
        let start = match i.checked_sub(1) {
            Some(k) if values.get(k).is_some_and(|v| v.is_finite()) => {
                cross(points.get(k).copied().unwrap_or(first), first)
            }
            _ => first,
        };
        let end = match values.get(j + 1) {
            Some(v) if v.is_finite() => cross(points.get(j + 1).copied().unwrap_or(last), last),
            _ => last,
        };
        spans.push(Offscreen {
            span: Span { start, end },
            above,
        });
        i = j + 1;
    }
    spans
}

#[cfg(test)]
mod tests;
