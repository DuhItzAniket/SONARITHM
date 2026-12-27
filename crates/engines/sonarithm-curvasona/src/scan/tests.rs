// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

use std::collections::BTreeMap;

use proptest::prelude::*;

use super::*;
use crate::expr::Limits;
use crate::suite::{CURVES, Curve};
use crate::{Budgets, Grid};

fn parse(text: &str) -> Expr {
    Expr::parse(text, &BTreeMap::new(), &Limits::DEFAULT).unwrap()
}

fn grid(domain: [f64; 2], samples: u32) -> Vec<f64> {
    Grid::new(domain, Some(samples), None, &Budgets::DEFAULT)
        .unwrap()
        .points()
        .collect()
}

fn run(text: &str, domain: [f64; 2], samples: u32) -> Scan {
    scan(
        &parse(text),
        &grid(domain, samples),
        None,
        &ScanBudget::DEFAULT,
    )
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * (1.0 + b.abs())
}

fn of_kind(scan: &Scan, kind: SingularityKind) -> Vec<f64> {
    scan.singularities
        .iter()
        .filter(|s| s.kind == kind)
        .map(|s| s.x)
        .collect()
}

fn matches(found: &[f64], expected: &[f64]) -> bool {
    found.len() == expected.len() && found.iter().zip(expected).all(|(&f, &e)| near(f, e))
}

fn check(curve: &Curve, samples: u32) -> Result<(), String> {
    let scan = run(curve.expr, curve.domain, samples);
    let fail = |what: &str, found: &dyn std::fmt::Debug, expected: &dyn std::fmt::Debug| {
        Err(format!(
            "{} ({}), {samples} samples: {what} {found:?}, expected {expected:?}",
            curve.name, curve.expr
        ))
    };
    if scan.stopped.is_some() {
        return fail("stopped", &scan.stopped, &"within budget");
    }
    for (kind, expected, what) in [
        (SingularityKind::Pole, curve.poles, "poles"),
        (SingularityKind::Hole, curve.holes, "holes"),
        (SingularityKind::Jump, curve.jumps, "jumps"),
    ] {
        let found = of_kind(&scan, kind);
        if !matches(&found, expected) {
            return fail(what, &found, &expected);
        }
    }
    let spans: Vec<[f64; 2]> = scan.undefined.iter().map(|s| [s.start, s.end]).collect();
    let same = spans.len() == curve.undefined.len()
        && spans
            .iter()
            .zip(curve.undefined)
            .all(|(f, e)| near(f[0], e[0]) && near(f[1], e[1]));
    if !same {
        return fail("undefined spans", &spans, &curve.undefined);
    }
    Ok(())
}

/// C03-T02 acceptance: on the 40-curve suite no known pole, hole, jump or undefined span is
/// missed, and nothing else is reported, at the default 1000 samples and at coarse grids.
#[test]
fn a11y_28_the_suite_finds_every_singularity_and_undefined_span() {
    let mut failures = Vec::new();
    for curve in &CURVES {
        for samples in [1000, 101, 37] {
            if let Err(message) = check(curve, samples) {
                failures.push(message);
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn poles_say_how_the_function_approaches_them() {
    let tangent = run("tan(x)", [0.0, 3.0], 100);
    let pole = tangent.singularities[0];
    assert_eq!(
        (pole.left, pole.right),
        (Approach::PlusInfinity, Approach::MinusInfinity)
    );
    let log = run("ln(x)", [-1.0, 1.0], 100).singularities[0];
    assert_eq!(
        (log.left, log.right),
        (Approach::Undefined, Approach::MinusInfinity)
    );
    let one_sided = run("exp(1/x)", [-1.0, 1.0], 100).singularities[0];
    assert_eq!(one_sided.left, Approach::Value(0.0));
    assert_eq!(one_sided.right, Approach::PlusInfinity);
    let hole = run("sin(x)/x", [-1.0, 1.0], 100).singularities[0];
    assert!(matches!(hole.left, Approach::Value(v) if (v - 1.0).abs() < 1e-9));
    let jump = run("floor(x)", [0.5, 1.5], 100).singularities[0];
    assert_eq!(
        (jump.left, jump.right),
        (Approach::Value(0.0), Approach::Value(1.0))
    );
}

#[test]
fn offscreen_spans_follow_the_window() {
    let f = parse("x^2");
    let scan = scan(
        &f,
        &grid([-3.0, 3.0], 61),
        Some([0.0, 4.0]),
        &ScanBudget::DEFAULT,
    );
    let spans: Vec<(f64, f64, bool)> = scan
        .offscreen
        .iter()
        .map(|o| (o.span.start, o.span.end, o.above))
        .collect();
    assert_eq!(spans.len(), 2, "{spans:?}");
    assert!(near(spans[0].0, -3.0) && near(spans[0].1, -2.0) && spans[0].2);
    assert!(near(spans[1].0, 2.0) && near(spans[1].1, 3.0) && spans[1].2);
    let pole = scan_with_window("1/x", [-2.0, 2.0], [-1.0, 1.0]);
    let sides: Vec<bool> = pole.offscreen.iter().map(|o| o.above).collect();
    assert_eq!(sides, [false, true], "{:?}", pole.offscreen);
    assert!(near(pole.offscreen[0].span.start, -1.0));
    assert!(near(pole.offscreen[1].span.end, 1.0));
}

fn scan_with_window(text: &str, domain: [f64; 2], window: [f64; 2]) -> Scan {
    scan(
        &parse(text),
        &grid(domain, 200),
        Some(window),
        &ScanBudget::DEFAULT,
    )
}

#[test]
fn the_budget_holds_and_is_reported() {
    let text = "tan(x) + 1/(x - 1)";
    let budget = ScanBudget {
        max_work: 500 * parse(text).work(),
        max_features: 1000,
    };
    let cut = scan(&parse(text), &grid([-5.0, 5.0], 400), None, &budget);
    assert_eq!(cut.stopped.unwrap().reason, Reason::WorkUsed);
    assert!(cut.work <= budget.max_work);
    let few = ScanBudget {
        max_features: 3,
        ..ScanBudget::DEFAULT
    };
    let floor = scan_budget("floor(x)", [-10.5, 10.5], &few);
    assert_eq!(floor.stopped.unwrap().reason, Reason::ListFull);
    assert_eq!(floor.singularities.len(), 3);
}

/// F-316: what a scan that stopped found is the start of the whole result, and it says
/// nothing about the rest, wherever the work ends.
#[test]
fn f_316_a_scan_that_stops_is_right_up_to_there() {
    let text = "1/(x + 7) + 1/(x + 2) + floor(x) + sqrt(x^2 - 5)";
    let whole = scan_budget(text, [-10.0, 10.0], &ScanBudget::DEFAULT);
    assert_eq!(whole.stopped, None);
    assert_eq!(whole.undefined.len(), 1);
    let (mut some, mut most) = (0, 0);
    for part in 0..60 {
        let budget = ScanBudget {
            max_work: whole.work * part / 60,
            ..ScanBudget::DEFAULT
        };
        let cut = scan_budget(text, [-10.0, 10.0], &budget);
        let stop = cut.stopped.expect("less work than the whole scan");
        assert!(cut.work <= budget.max_work);
        let before: Vec<_> = whole
            .singularities
            .iter()
            .filter(|s| s.x < stop.x)
            .collect();
        assert_eq!(cut.singularities.iter().collect::<Vec<_>>(), before);
        assert_eq!(cut.undefined, clipped(&whole.undefined, stop.x), "{stop:?}");
        some += usize::from(!before.is_empty());
        most = most.max(before.len());
    }
    assert!(
        some > 20 && most > 10,
        "{some} scans found something, {most} at most"
    );
}

/// F-316 review: a scan whose work ends while it still looks for zeros has kept enough to say
/// what the ones it found are.
#[test]
fn f_316_the_zeros_that_were_found_are_classified() {
    let text = "1/sin(150*x) + 1/sin(130*x)";
    let xs = grid([-10.0, 10.0], 2000);
    let most = ScanBudget {
        max_features: 100_000,
        ..ScanBudget::DEFAULT
    };
    let whole = scan(&parse(text), &xs, None, &most);
    assert_eq!(whole.stopped, None);
    let budget = ScanBudget {
        max_work: whole.work * 6 / 10,
        ..most
    };
    let cut = scan(&parse(text), &xs, None, &budget);
    let stop = cut.stopped.unwrap();
    assert!(stop.x > -9.0 && stop.x < 9.0, "{stop:?}");
    let before = whole.singularities.iter().filter(|s| s.x < stop.x);
    assert_eq!(cut.singularities.len(), before.count());
    assert!(cut.singularities.len() > 80, "{}", cut.singularities.len());
}

/// F-316 review: samples that are all undefined do not make the function undefined between
/// them where nobody looked.
#[test]
fn f_316_two_undefined_samples_are_not_a_span() {
    let f = parse("sqrt(-cos(2*pi*x))");
    let xs: Vec<f64> = (0..1000).map(f64::from).collect();
    let whole = scan(&f, &xs, None, &ScanBudget::DEFAULT);
    assert_eq!(whole.undefined.len(), 1000);
    let none = ScanBudget {
        max_work: 0,
        ..ScanBudget::DEFAULT
    };
    assert_eq!(scan(&f, &xs, None, &none).undefined, []);
    // Nor is a single sample at a hole, also when there is work left to look beside it.
    let some = ScanBudget {
        max_work: 1_000,
        ..ScanBudget::DEFAULT
    };
    let xs: Vec<f64> = (-20..=20).map(f64::from).collect();
    for work in 0..60 {
        let budget = ScanBudget {
            max_work: 100 * work,
            ..some
        };
        let found = scan(&parse("sin(x)/x"), &xs, None, &budget);
        assert_eq!(found.undefined, [], "{work}");
    }
    let hole = scan(&parse("sin(x)/x"), &[-1.0, 0.0, 1.0], None, &none);
    assert_eq!(hole.undefined, []);
}

fn scan_budget(text: &str, domain: [f64; 2], budget: &ScanBudget) -> Scan {
    scan(&parse(text), &grid(domain, 500), None, budget)
}

/// A pole exactly on a grid point does not hide a hole in the next grid step (the case
/// proptest shrank to on CI run 41224538690: a = 0 on the grid -4, 0, 4).
#[test]
fn a_zero_on_the_grid_does_not_hide_a_second_one_beside_it() {
    for b in [0.5, 1.0, 3.0, -2.5] {
        let text = format!("(x - ({b}))/((x - 0)*(x - ({b})))");
        let found = scan(
            &parse(&text),
            &grid([-4.0, 4.0], 3),
            None,
            &ScanBudget::DEFAULT,
        );
        assert!(
            matches(&of_kind(&found, SingularityKind::Pole), &[0.0]),
            "{found:?}"
        );
        assert!(
            matches(&of_kind(&found, SingularityKind::Hole), &[b]),
            "{b}: {found:?}"
        );
    }
}

/// F-201: a hole 0.004 from a pole lies on the pole's steep slope, so its two sides differ
/// by more than a relative 1e-6 at the probe distances; it is still a hole, not a jump.
/// The counterexample of `poles_and_holes_are_never_missed` on #438 (CI job 124726369301).
#[test]
fn f_201_a_hole_beside_a_pole_is_not_a_jump() {
    let (a, b) = (2.079_013_712_648_796_6_f64, 2.074_858_542_461_836_7_f64);
    let f = parse(&format!("(x - ({b}))/((x - ({a}))*(x - ({b})))"));
    let found = scan(&f, &grid([-4.0, 4.0], 3), None, &ScanBudget::DEFAULT);
    assert!(
        matches(&of_kind(&found, SingularityKind::Pole), &[a]),
        "{found:?}"
    );
    assert!(
        matches(&of_kind(&found, SingularityKind::Hole), &[b]),
        "{found:?}"
    );
    assert!(
        of_kind(&found, SingularityKind::Jump).is_empty(),
        "{found:?}"
    );
}

/// F-201: the closing-gap test does not turn a jump into a hole. A jump of 1 at x = 2,
/// 0.004 from a pole, keeps a gap of about 1 however close the probes come.
#[test]
fn f_201_a_jump_beside_a_pole_is_still_a_jump() {
    let f = parse("floor(x) + 1/(x - 2.004)");
    let found = scan(&f, &grid([-4.0, 4.0], 101), None, &ScanBudget::DEFAULT);
    let at_two = |kind| of_kind(&found, kind).iter().any(|&x| near(x, 2.0));
    assert!(at_two(SingularityKind::Jump), "{found:?}");
    assert!(!at_two(SingularityKind::Hole), "{found:?}");
    assert!(
        matches(&of_kind(&found, SingularityKind::Pole), &[2.004]),
        "{found:?}"
    );
}

/// F-201, Lane U's review of #445: a jump on a pole's steep slope stays a jump even when
/// the slope term dwarfs the jump at the probe distances, so the gap between the sides
/// shrinks before it settles at the jump: a pole 1e-4 from the jump (the review's repro),
/// 5e-5 from it (where the gap halves at every decade and still converges to the jump),
/// and 1e-3 from it on a wide domain.
#[test]
fn f_201_a_jump_on_a_steep_slope_stays_a_jump() {
    for (text, domain, jump, pole) in [
        ("floor(x) + 1/(x - 2.0001)", [-4.0, 4.0], 2.0, 2.0001),
        ("floor(x) + 1/(x - 2.00005)", [-4.0, 4.0], 2.0, 2.000_05),
        (
            "floor(x/100) + 1/(x - 200.001)",
            [-400.0, 400.0],
            200.0,
            200.001,
        ),
    ] {
        let found = scan(&parse(text), &grid(domain, 101), None, &ScanBudget::DEFAULT);
        let at = |kind, x: f64| of_kind(&found, kind).iter().any(|&f| near(f, x));
        assert!(at(SingularityKind::Jump, jump), "{text}: {found:?}");
        assert!(!at(SingularityKind::Hole, jump), "{text}: {found:?}");
        assert!(at(SingularityKind::Pole, pole), "{text}: {found:?}");
    }
}

proptest! {
    /// A pole and a hole anywhere in the domain are found at any grid size, and the scan is
    /// the same every time (C03-T02).
    #[test]
    fn poles_and_holes_are_never_missed(a in -4.0..4.0_f64, b in -4.0..4.0_f64, samples in 2_u32..1500) {
        prop_assume!((a - b).abs() > 1e-3 && a.abs() < 3.99 && b.abs() < 3.99);
        let text = format!("(x - ({b}))/((x - ({a}))*(x - ({b})))");
        let f = parse(&text);
        let xs = grid([-4.0, 4.0], samples.max(3));
        let first = scan(&f, &xs, None, &ScanBudget::DEFAULT);
        prop_assert_eq!(&first, &scan(&f, &xs, None, &ScanBudget::DEFAULT));
        prop_assert_eq!(first.stopped, None);
        prop_assert!(matches(&of_kind(&first, SingularityKind::Pole), &[a]), "{:?}", first);
        prop_assert!(matches(&of_kind(&first, SingularityKind::Hole), &[b]), "{:?}", first);
        prop_assert!(first.undefined.is_empty());
    }

    /// A narrow undefined span anywhere is found with its edges.
    #[test]
    fn narrow_undefined_spans_are_never_missed(c in -3.0..3.0_f64, width in 1e-4..0.5_f64, samples in 3_u32..400) {
        let text = format!("sqrt((x - ({c}))^2 - {})", width * width);
        let scan = run(&text, [-4.0, 4.0], samples);
        prop_assert_eq!(scan.undefined.len(), 1, "{:?}", scan);
        let span = scan.undefined[0];
        prop_assert!((span.start - (c - width)).abs() < 1e-7 && (span.end - (c + width)).abs() < 1e-7, "{:?}", span);
    }
}
