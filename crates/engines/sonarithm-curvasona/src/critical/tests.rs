// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

use std::collections::BTreeMap;

use super::*;
use crate::expr::Limits;
use crate::scan::{ScanBudget, scan};
use crate::suite::{CURVES, Curve};
use crate::{Budgets, Grid};

fn features_of(text: &str, domain: [f64; 2], samples: u32) -> Vec<Feature> {
    let f = Expr::parse(text, &BTreeMap::new(), &Limits::DEFAULT).unwrap();
    let xs: Vec<f64> = Grid::new(domain, Some(samples), None, &Budgets::DEFAULT)
        .unwrap()
        .points()
        .collect();
    let found = scan(&f, &xs, None, &ScanBudget::DEFAULT);
    search(&Calculus::new(f), &xs, &found, &SearchBudget::DEFAULT)
}

fn search(calculus: &Calculus, xs: &[f64], scan: &Scan, budget: &SearchBudget) -> Vec<Feature> {
    let ys: Vec<f64> = xs.iter().map(|&x| calculus.f().eval(x)).collect();
    let ds: Vec<f64> = xs.iter().map(|&x| calculus.d1(x)).collect();
    let samples = Samples {
        xs,
        ys: &ys,
        ds: &ds,
    };
    features(calculus, samples, scan, budget)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * (1.0 + b.abs())
}

fn xs_of(features: &[Feature], kind: FeatureKind) -> Vec<f64> {
    features
        .iter()
        .filter(|f| f.kind == kind)
        .map(|f| f.x)
        .collect()
}

fn limit(features: &[Feature], right: bool) -> Option<f64> {
    features
        .iter()
        .find(|f| f.kind == FeatureKind::HorizontalAsymptote { right })
        .and_then(|f| f.y)
}

fn check(curve: &Curve, samples: u32) -> Vec<String> {
    let found = features_of(curve.expr, curve.domain, samples);
    let mut failures = Vec::new();
    let mut compare = |what: &str, got: Vec<f64>, want: &[f64]| {
        let same = got.len() == want.len() && got.iter().zip(want).all(|(&g, &w)| near(g, w));
        if !same {
            failures.push(format!(
                "{} ({}), {samples} samples: {what} {got:?}, expected {want:?}",
                curve.name, curve.expr
            ));
        }
    };
    compare("zeros", xs_of(&found, FeatureKind::Zero), curve.zeros);
    compare("maxima", xs_of(&found, FeatureKind::Maximum), curve.maxima);
    compare("minima", xs_of(&found, FeatureKind::Minimum), curve.minima);
    if let Some(inflections) = curve.inflections {
        compare(
            "inflections",
            xs_of(&found, FeatureKind::Inflection),
            inflections,
        );
    }
    compare(
        "vertical asymptotes",
        xs_of(&found, FeatureKind::VerticalAsymptote),
        curve.poles,
    );
    compare("holes", xs_of(&found, FeatureKind::Hole), curve.holes);
    compare("jumps", xs_of(&found, FeatureKind::Jump), curve.jumps);
    for (right, want) in [(false, curve.left), (true, curve.right)] {
        let got = limit(&found, right);
        let same = match (got, want) {
            (Some(g), Some(w)) => near(g, w),
            (None, None) => true,
            _ => false,
        };
        if !same {
            failures.push(format!(
                "{} ({}), {samples} samples: limit {} {got:?}, expected {want:?}",
                curve.name,
                curve.expr,
                if right { "right" } else { "left" }
            ));
        }
    }
    failures
}

/// C03 exit (C03-T03): the 40-curve suite's analytically known zeros, extrema,
/// inflections, asymptotes, holes and jumps are found within 1e-9 (relative to 1 + |x|),
/// and nothing else is reported, at 1000 and 101 samples.
#[test]
fn a11y_28_the_suite_finds_every_critical_point() {
    let mut failures = Vec::new();
    for curve in &CURVES {
        for samples in [1000, 101] {
            failures.extend(check(curve, samples));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A zero exactly on a grid point does not hide a second zero in the next grid step.
#[test]
fn a_zero_on_the_grid_does_not_hide_its_neighbour() {
    let found = features_of("x*(x - 1)", [-4.0, 4.0], 3);
    let zeros = xs_of(&found, FeatureKind::Zero);
    assert_eq!(zeros.len(), 2, "{zeros:?}");
    assert!(near(zeros[0], 0.0) && near(zeros[1], 1.0), "{zeros:?}");
}

#[test]
fn extrema_and_inflections_carry_their_values() {
    let found = features_of("x^3 - 3*x", [-3.0, 3.0], 1000);
    let max = found
        .iter()
        .find(|f| f.kind == FeatureKind::Maximum)
        .unwrap();
    assert!(near(max.y.unwrap(), 2.0));
    let inflection = found
        .iter()
        .find(|f| f.kind == FeatureKind::Inflection)
        .unwrap();
    assert!(near(inflection.y.unwrap(), 0.0));
    let hole = features_of("sin(x)/x", [-1.0, 1.0], 100);
    let hole = hole.iter().find(|f| f.kind == FeatureKind::Hole).unwrap();
    assert!(near(hole.y.unwrap(), 1.0));
}

#[test]
fn every_label_is_a_short_text_equivalent() {
    for kind in [
        FeatureKind::Zero,
        FeatureKind::Maximum,
        FeatureKind::Minimum,
        FeatureKind::Inflection,
        FeatureKind::VerticalAsymptote,
        FeatureKind::HorizontalAsymptote { right: false },
        FeatureKind::HorizontalAsymptote { right: true },
        FeatureKind::Hole,
        FeatureKind::Jump,
        FeatureKind::Undefined,
        FeatureKind::Offscreen { above: true },
        FeatureKind::Offscreen { above: false },
    ] {
        let label = kind.label();
        assert!(!label.is_empty() && label.len() <= 40, "{label}");
    }
}

/// F-316 review: a search that ends at a point does not claim that point, whose extremum it
/// cannot see without the next one; and every shorter list is the start of the whole one.
#[test]
fn f_316_a_shorter_search_lists_the_start_of_the_whole() {
    for (text, samples) in [
        ("x^2", 1001_u32),
        ("x*sin(3*x)", 501),
        ("abs(x) - 1/(x + 4)", 401),
    ] {
        let f = Expr::parse(text, &BTreeMap::new(), &Limits::DEFAULT).unwrap();
        let xs: Vec<f64> = Grid::new([-10.0, 10.0], Some(samples), None, &Budgets::DEFAULT)
            .unwrap()
            .points()
            .collect();
        let found = scan(&f, &xs, None, &ScanBudget::DEFAULT);
        let calculus = Calculus::new(f);
        let whole = search(&calculus, &xs, &found, &SearchBudget::DEFAULT);
        let all = calculus.d2_work() * u64::from(samples) * 3 / 2;
        for part in 0..=100 {
            let budget = SearchBudget {
                max_work: all * part / 100,
                ..SearchBudget::DEFAULT
            };
            let cut = search(&calculus, &xs, &found, &budget);
            let Some(rest) = cut.last().filter(|f| f.kind.label().starts_with("not ")) else {
                assert_eq!(cut, whole);
                continue;
            };
            let start: Vec<&Feature> = whole.iter().filter(|f| f.x < rest.x).collect();
            assert_eq!(cut.len() - 1, start.len(), "{text} up to {}", rest.x);
            // The noise floor depends on the points looked at, so the last digits may differ.
            for (a, b) in cut.iter().zip(start) {
                assert!(a.kind == b.kind && near(a.x, b.x), "{text}: {a:?}, {b:?}");
            }
        }
    }
}

/// F-316 review: a full list ends between two places, never between two features of one.
#[test]
fn f_316_a_full_list_has_all_of_its_last_place() {
    let f = Expr::parse("sin(100*x)", &BTreeMap::new(), &Limits::DEFAULT).unwrap();
    let xs: Vec<f64> = Grid::new([-10.0, 10.0], Some(1000), None, &Budgets::DEFAULT)
        .unwrap()
        .points()
        .collect();
    let found = scan(&f, &xs, None, &ScanBudget::DEFAULT);
    let calculus = Calculus::new(f);
    let list = |most| {
        let budget = SearchBudget {
            max_features: most,
            ..SearchBudget::DEFAULT
        };
        search(&calculus, &xs, &found, &budget)
    };
    let whole = list(100_000);
    for most in 995..=1003 {
        let cut = list(most);
        let rest = cut.last().unwrap();
        assert_eq!(rest.kind.label(), "not listed");
        let start: Vec<Feature> = whole
            .iter()
            .filter(|f| f.x <= rest.x + 2e-8)
            .copied()
            .collect();
        assert_eq!(cut[..cut.len() - 1], start, "at most {most}");
        assert!(cut.len() - 1 <= most && cut.len() + 2 > most);
    }
}
