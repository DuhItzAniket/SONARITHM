// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! ECHOMETRIC's robust z-scores against statrs's median (ADR-0031): the same moving medians of
//! both windows, the same median absolute deviation and smaller steps, so the same outliers,
//! within rounding. The values are never the same twice, so none count as rounded (F-320).

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::indexing_slicing,
    reason = "integration test; indices become rows"
)]

use proptest::prelude::*;
use sonarithm_echometric::detect::{Series, outliers};
use statrs::statistics::{Data, Median};

fn series(values: &[f64]) -> Series {
    Series::new(values.iter().enumerate().map(|(i, &v)| (i as u64, Some(v))))
}

fn median(values: &[f64]) -> f64 {
    Data::new(values.to_vec()).median()
}

/// `values` less their median.
fn centred(values: &[f64]) -> Vec<f64> {
    let centre = median(values);
    values.iter().map(|v| v - centre).collect()
}

fn sizes(values: &[f64]) -> Vec<f64> {
    values.iter().map(|v| v.abs()).collect()
}

/// The robust z-scores from statrs's medians (Iglewicz & Hoaglin 1993): each value's distance
/// from the nearer of the medians of its two windows, in units of the larger of the wide
/// window's MAD and the median of each value's smaller step to a neighbour, or of the scaled mean absolute deviation when both are 0.
fn reference_scores(values: &[f64]) -> Option<Vec<f64>> {
    if values.len() < outliers::MIN_VALUES {
        return None;
    }
    let residuals = |widest: usize| -> Vec<f64> {
        (0..values.len())
            .map(|at| {
                let half = widest.min(at).min(values.len() - 1 - at);
                values[at] - median(&values[(at - half)..=(at + half)])
            })
            .collect()
    };
    let wide = residuals(outliers::HALF_WINDOW);
    let nearer: Vec<f64> = wide
        .iter()
        .zip(residuals(outliers::INNER_HALF_WINDOW))
        .map(|(&wide, narrow)| {
            let same_side = wide * narrow > 0.0;
            f64::from(same_side) * wide.abs().min(narrow.abs()) * wide.signum()
        })
        .collect();
    let distances = centred(&nearer);
    let steps: Vec<f64> = values.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    let mad = median(&sizes(&centred(&wide)));
    let smaller: Vec<f64> = (0..values.len())
        .map(|at| {
            let before = at.checked_sub(1).and_then(|other| steps.get(other));
            let sides = before.into_iter().chain(steps.get(at));
            sides.copied().fold(f64::INFINITY, f64::min)
        })
        .collect();
    let mut scale = (mad / 0.6745).max(median(&smaller) / 0.5484);
    if scale <= 0.0 {
        let sizes = sizes(&distances);
        scale = sizes.iter().sum::<f64>() / sizes.len() as f64 * 1.253_314;
    }
    (scale > 0.0).then(|| distances.iter().map(|d| d / scale).collect())
}

proptest! {
    #[test]
    fn robust_z_scores_match_statrs(values in prop::collection::vec(-1e4f64..1e4, 0..80)) {
        let ours = outliers::scores(&series(&values));
        let theirs = reference_scores(&values);
        prop_assert_eq!(ours.is_some(), theirs.is_some());
        if let (Some(ours), Some(theirs)) = (ours, theirs) {
            for (a, b) in ours.iter().zip(&theirs) {
                prop_assert!((a - b).abs() <= 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
            }
        }
    }
}
