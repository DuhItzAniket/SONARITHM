// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The `outliers` detector (C05-T02; FR-080, A11Y-23): values far from their neighbours. Each
//! value's residual is its distance from the median of a window around it (a moving median,
//! which a single spike does not move). It is an outlier when that is far in units of a robust
//! scale of all residuals, the robust z-score of Iglewicz and Hoaglin (1993). Neither step uses
//! the mean or standard deviation, which outliers would pull (ADR-0031).
//!
//! Both halves matter (F-205, GEN-011's sine base over 100 seeds): a robust z over the raw
//! values let the base inflate the MAD and missed spikes that ran against it (recall 0.66);
//! a robust z inside each small window estimated the MAD from too few values and called
//! noise an outlier (precision 0.87). Residuals keep the base out and use every value.
//!
//! **The scale** (F-320) is the larger of two: the residuals' median absolute deviation (MAD),
//! and the usual step, the median of each value's smaller step to its two neighbours. Where data
//! rise or fall steadily, the value in the middle of a window is its median, so its residual is
//! 0. With nearly half of them 0 the MAD alone was almost 0, and every bend of a smooth curve was
//! an outlier. The step is not small there. It is the smaller of the two because a spike makes
//! two large steps, but mostly only one value whose smaller step is large. (A value between two
//! spikes, or an end next to one, has a large step too, so several spikes close together in a
//! table of up to about 10 values can hide each other.)
//!
//! **Two windows** (F-320). A value must be far from the median of a wide window and of a narrow
//! one ([`INNER_HALF_WINDOW`]). Just before a counter starts again, the wide window has many
//! values from after it, and ordinary values are far from its median.
//!
//! **Rounded readings** (F-320). Whole numbers have only a few distances, so their MAD can only
//! be 0, 1, 2 and so on, and says little about the noise. Both medians of the scale are therefore
//! taken from the mid-distribution, which was made for tied values (Ma, Genton and Parzen 2011)
//! and gives the usual median when none are tied; and a reading counts as far away only when all
//! values that round to it are ([`rounding_step`]). Readings that pile up at one end, such as
//! counts near 0 ([`PILE_SHARE`]), are no rounded noise and keep the usual medians.
//!
//! **The ends.** The windows are symmetric and shrink toward the ends, so the first and last
//! values' windows are only themselves. With [`EndFit::Skip`] they are never judged and a
//! spike in either is not reported (F-205); descriptions say so (C05-T05). With
//! [`EndFit::TheilSen`] (#507, experimental) each end is predicted from the robust line
//! through its next [`END_WINDOW`] values, and its residual is judged with the rest.
//! [`END_FIT`] is the default, chosen by measurement (F-207).

use super::{Finding, Param, Params, Series, median};

/// The robust z-score above which a value is an outlier (Iglewicz & Hoaglin 1993's
/// recommendation). INFER (ADR-0031): no design rule sets it for sonification.
pub const THRESHOLD: f64 = 3.5;

/// The normal distribution's 75th percentile, which scales the MAD to the standard deviation
/// for normal data (Iglewicz & Hoaglin 1993).
const MAD_SCALE: f64 = 0.6745;

/// When the scale is zero (more than half of the residuals and of the steps are 0), the mean
/// absolute deviation times this factor, √(π/2), stands in for it (Iglewicz & Hoaglin 1993).
const MEAN_AD_SCALE: f64 = 1.253_314;

/// The median of a value's smaller step to its two neighbours, for normal noise with a standard
/// deviation of 1. Simulated with 40 million values: 0.5484, with an error below 0.0002.
const STEP_SCALE: f64 = 0.5484;

/// On the fallback path (a scale of zero, as in counts or integer readings that rarely
/// change), a value is an outlier only if its residual is at
/// least this many times the largest residual among the other values. Without it, the
/// fallback's scale is tiny when few values differ, and every small step is an outlier: a
/// flat 20 °C with two 21s, or daily counts of mostly 0 with a few 1s and a 2 (#506 review,
/// F-208). Its cost: on that path a spike is not reported whenever another residual is at
/// least a third of its size (two equal spikes, or counts with a 12 and a 5). INFER
/// (ADR-0031).
pub const FALLBACK_SEPARATION: f64 = 3.0;

/// When at least this share of the readings is at their lowest or at their highest value, they
/// pile up there, as counts near 0 and grades do, and are not judged as rounded readings. INFER
/// (ADR-0031, F-320).
pub const PILE_SHARE: f64 = 0.1;

/// The fewest values a series needs before any is called an outlier: with fewer, the median
/// and MAD say little. INFER (ADR-0031).
pub const MIN_VALUES: usize = 5;

/// The values on each side of a value whose median it is measured from (21 in all, fewer at
/// the ends). INFER (ADR-0031, F-205).
pub const HALF_WINDOW: usize = 10;

/// The values on each side in the narrow window, 9 in all: the narrowest whose median an event
/// of 4 values does not move. A longer shift is one for the `changepoints` detector, whose
/// segments have at least 5 values. INFER (ADR-0031, F-320).
pub const INNER_HALF_WINDOW: usize = 4;

/// How the first and last values are judged (#507).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndFit {
    /// Not at all: their windows are only themselves.
    Skip,
    /// Against the Theil–Sen line through the next [`END_WINDOW`] values (the median of
    /// their pairwise slopes, then the median intercept), extrapolated to the end.
    /// Experimental: INFER.
    TheilSen,
}

impl EndFit {
    const fn name(self) -> &'static str {
        match self {
            Self::Skip => "none",
            Self::TheilSen => "theil-sen",
        }
    }
}

/// The end treatment the detector uses. INFER (ADR-0031): it stays [`EndFit::Skip`] unless
/// the ends-and-interior measurement supports a change (F-207, rule 5).
pub const END_FIT: EndFit = EndFit::Skip;

/// How many values next to an end its line is fitted to. INFER (ADR-0031, #507).
pub const END_WINDOW: usize = 10;

/// The parameters recorded with every `outliers` finding (RFC-0009 §1).
#[must_use]
pub fn params() -> Params {
    Params::from([
        ("method", Param::Text("moving-median-robust-z")),
        ("threshold", Param::Number(THRESHOLD)),
        ("minValues", Param::Number(MIN_VALUES as f64)),
        ("window", Param::Number((2 * HALF_WINDOW + 1) as f64)),
        (
            "innerWindow",
            Param::Number((2 * INNER_HALF_WINDOW + 1) as f64),
        ),
        ("scale", Param::Text("mad-or-smaller-step")),
        ("fallbackSeparation", Param::Number(FALLBACK_SEPARATION)),
        ("pileShare", Param::Number(PILE_SHARE)),
        ("endFit", Param::Text(END_FIT.name())),
        ("endWindow", Param::Number(END_WINDOW as f64)),
    ])
}

/// Each value's distance from the median of its window: [`HALF_WINDOW`] values on each side,
/// fewer near the ends, always the same number on both sides. A window cut short on one side
/// would not be centred, and on a slope its median would leave every value near the end
/// looking like an outlier; so the first and last values, whose windows are only themselves,
/// are never judged.
#[must_use]
pub fn residuals(values: &[f64]) -> Vec<f64> {
    residuals_with(values, END_FIT)
}

/// [`residuals`] with the end treatment `ends`.
#[must_use]
pub fn residuals_with(values: &[f64], ends: EndFit) -> Vec<f64> {
    residuals_within(values, HALF_WINDOW, ends)
}

/// [`residuals_with`] for windows of up to `widest` values on each side.
fn residuals_within(values: &[f64], widest: usize, ends: EndFit) -> Vec<f64> {
    let n = values.len();
    (0..n)
        .map(|at| {
            if ends == EndFit::TheilSen && n > END_WINDOW && (at == 0 || at == n - 1) {
                // The end's neighbours, by their distance from it: 1, 2, … END_WINDOW.
                let neighbours: Vec<(f64, f64)> = (1..=END_WINDOW)
                    .filter_map(|step| {
                        let index = if at == 0 { step } else { n - 1 - step };
                        values.get(index).map(|&v| (step as f64, v))
                    })
                    .collect();
                if let (Some(line), Some(&value)) = (theil_sen(&neighbours), values.get(at)) {
                    return value - line.1;
                }
            }
            let half = widest.min(at).min(values.len() - 1 - at);
            let start = at - half;
            let end = at + half + 1;
            let centre = values.get(start..end).map_or(f64::NAN, median);
            values.get(at).map_or(f64::NAN, |v| v - centre)
        })
        .collect()
}

/// The Theil–Sen line through `points` (x, y): the median of the pairwise slopes, then the
/// median of y − slope·x, as `(slope, intercept)`; the intercept is the prediction at x = 0.
/// `None` for fewer than two points.
#[must_use]
pub fn theil_sen(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    let mut slopes = Vec::with_capacity(points.len() * points.len() / 2);
    for (i, &(x1, y1)) in points.iter().enumerate() {
        for &(x2, y2) in points.iter().skip(i + 1) {
            if (x2 - x1).abs() > 0.0 {
                slopes.push((y2 - y1) / (x2 - x1));
            }
        }
    }
    if slopes.is_empty() {
        return None;
    }
    let slope = median(&slopes);
    let intercepts: Vec<f64> = points.iter().map(|&(x, y)| y - slope * x).collect();
    Some((slope, median(&intercepts)))
}

/// The step to which `values` are rounded: the smallest difference between two of them that is
/// more than the rounding of a calculation, as between 0.3 and 0.1 + 0.2. 0 when nothing
/// shows that they are rounded, since no two are the same, and when they pile up at one end
/// ([`PILE_SHARE`]).
fn rounding_step(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let (Some(&lowest), Some(&highest)) = (sorted.first(), sorted.last()) else {
        return 0.0;
    };
    let at_lowest = values.iter().filter(|v| **v <= lowest).count();
    let at_highest = values.iter().filter(|v| **v >= highest).count();
    let pile = at_lowest.max(at_highest) as f64 / values.len() as f64;
    let mut neighbours = sorted.iter().zip(sorted.iter().skip(1));
    let distinct = neighbours.all(|(a, b)| a < b);
    if distinct || pile >= PILE_SHARE {
        return 0.0;
    }
    let step = sorted
        .iter()
        .zip(sorted.iter().skip(1))
        .filter(|(a, b)| *b - *a > 4.0 * f64::EPSILON * a.abs().max(b.abs()))
        .map(|(a, b)| b - a)
        .fold(f64::INFINITY, f64::min);
    if step.is_finite() { step } else { 0.0 }
}

/// The median of `sizes` from their mid-distribution (Ma, Genton & Parzen 2011): tied values
/// share their rank, and between two of them it is interpolated. Without ties it is the usual
/// median. Sizes closer than a quarter of `step` are tied.
fn mid_median(sizes: &[f64], step: f64) -> f64 {
    let mut sorted = sizes.to_vec();
    sorted.sort_by(f64::total_cmp);
    // Twice the rank, so that all ranks are whole numbers: the median's is the length.
    let half = sorted.len();
    let mut below: Option<(usize, f64)> = None;
    let mut start = 0;
    while let Some(&size) = sorted.get(start) {
        let tied = sorted
            .iter()
            .skip(start)
            .take_while(|other| **other - size <= step / 4.0)
            .count();
        let rank = 2 * start + tied;
        if rank >= half {
            return match below {
                Some((before, smaller)) if rank > half => {
                    let part = (half - before) as f64 / (rank - before) as f64;
                    smaller + part * (size - smaller)
                }
                _ => size,
            };
        }
        below = Some((rank, size));
        start += tied;
    }
    below.map_or(f64::NAN, |(_, size)| size)
}

/// The typical size among `sizes` of readings rounded to `step`: their median, for tied values
/// from the mid-distribution ([`mid_median`]). 0 when the median is.
fn typical(sizes: &[f64], step: f64) -> f64 {
    let usual = median(sizes);
    if usual > 0.0 && step > 0.0 {
        mid_median(sizes, step)
    } else {
        usual
    }
}

/// `residuals` less their median.
fn centred(residuals: &[f64]) -> Vec<f64> {
    let centre = median(residuals);
    residuals.iter().map(|r| r - centre).collect()
}

/// Each value's distance from the nearer of the medians of its wide and its narrow window; 0
/// when it is between them.
fn nearer(wide: &[f64], narrow: &[f64]) -> Vec<f64> {
    wide.iter()
        .zip(narrow)
        .map(|(&wide, &narrow)| {
            if narrow.partial_cmp(&0.0) != wide.partial_cmp(&0.0) {
                0.0
            } else if wide.abs() < narrow.abs() {
                wide
            } else {
                narrow
            }
        })
        .collect()
}

/// Each value's smaller step to its two neighbours; the first and the last have one.
fn smaller_steps(values: &[f64]) -> Vec<f64> {
    let step = |from: usize, to: usize| match (values.get(from), values.get(to)) {
        (Some(a), Some(b)) => (b - a).abs(),
        _ => f64::INFINITY,
    };
    (0..values.len())
        .map(|at| {
            let before = at
                .checked_sub(1)
                .map_or(f64::INFINITY, |other| step(other, at));
            before.min(step(at, at + 1))
        })
        .collect()
}

/// How the values of a series are judged.
struct Judged {
    /// Each one's robust z-score.
    scores: Vec<f64>,
    /// Whether each one is an outlier.
    outlier: Vec<bool>,
}

/// Judges the values of `series`. `None` when there are fewer than [`MIN_VALUES`] or they have
/// no spread.
fn judge(series: &Series, ends: EndFit) -> Option<Judged> {
    let values = series.values();
    if values.len() < MIN_VALUES {
        return None;
    }
    let wide = residuals_with(values, ends);
    let far = centred(&nearer(
        &wide,
        &residuals_within(values, INNER_HALF_WINDOW, ends),
    ));
    let sizes = |of: &[f64]| -> Vec<f64> { of.iter().map(|x| x.abs()).collect() };
    let rounded = rounding_step(values);
    // For normal noise both are its standard deviation.
    let spread = typical(&sizes(&centred(&wide)), rounded) / MAD_SCALE;
    let step = typical(&smaller_steps(values), rounded) / STEP_SCALE;
    let scale = spread.max(step);
    if scale > 0.0 {
        // A rounded reading stands for all values within half a step: the nearest one counts.
        let scores: Vec<f64> = far
            .iter()
            .map(|r| r.signum() * (r.abs() - rounded / 2.0).max(0.0) / scale)
            .collect();
        let outlier = scores.iter().map(|z| z.abs() > THRESHOLD).collect();
        return scale.is_finite().then_some(Judged { scores, outlier });
    }
    let sizes = sizes(&far);
    let scale = sizes.iter().sum::<f64>() / sizes.len() as f64 * MEAN_AD_SCALE;
    (scale.is_finite() && scale > 0.0).then(|| {
        let scores: Vec<f64> = far.iter().map(|r| r / scale).collect();
        let outlier = scores
            .iter()
            .zip(separated(&sizes))
            .map(|(z, apart)| apart && z.abs() > THRESHOLD)
            .collect();
        Judged { scores, outlier }
    })
}

/// Each value's robust z-score ([`judge`]), or `None` when the series is too short or has no
/// spread. For a rounded reading it is the score of the nearest value that rounds to it.
#[must_use]
pub fn scores(series: &Series) -> Option<Vec<f64>> {
    scores_with(series, END_FIT)
}

/// [`scores`] with the end treatment `ends`.
#[must_use]
pub fn scores_with(series: &Series, ends: EndFit) -> Option<Vec<f64>> {
    judge(series, ends).map(|judged| judged.scores)
}

/// Whether each residual stands apart from the others on the fallback path: at least
/// [`FALLBACK_SEPARATION`] times the largest of the other `sizes`.
fn separated(sizes: &[f64]) -> Vec<bool> {
    // The largest and second-largest sizes, so each value's "largest among the others" is
    // one comparison.
    let (mut first, mut second, mut at) = (0.0_f64, 0.0_f64, usize::MAX);
    for (i, &size) in sizes.iter().enumerate() {
        if size > first {
            (second, first, at) = (first, size, i);
        } else if size > second {
            second = size;
        }
    }
    sizes
        .iter()
        .enumerate()
        .map(|(i, &size)| {
            let others = if i == at { second } else { first };
            size >= FALLBACK_SEPARATION * others
        })
        .collect()
}

/// The outliers of `series`, in row order: each value whose robust z-score exceeds
/// [`THRESHOLD`] in size, with the score. When the scale is zero, a value must also stand apart
/// from the other residuals ([`FALLBACK_SEPARATION`]).
#[must_use]
pub fn detect(series: &Series) -> Vec<Finding> {
    detect_with(series, END_FIT)
}

/// [`detect`] with the end treatment `ends`, for measuring it (F-207).
#[must_use]
pub fn detect_with(series: &Series, ends: EndFit) -> Vec<Finding> {
    let Some(judged) = judge(series, ends) else {
        return Vec::new();
    };
    series
        .rows()
        .iter()
        .zip(series.values())
        .zip(judged.scores.into_iter().zip(judged.outlier))
        .filter(|(_, (_, outlier))| *outlier)
        .map(|((&row, &value), (z, _))| Finding {
            label: "outlier",
            first: row,
            last: row,
            value,
            score: Some(z),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(values: &[f64]) -> Series {
        Series::new(values.iter().enumerate().map(|(i, &v)| (i as u64, Some(v))))
    }

    #[test]
    fn a_spike_is_an_outlier_and_the_rest_are_not() {
        let found = detect(&series(&[10.0, 11.0, 9.0, 10.5, 9.5, 40.0, 10.2]));
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].first, found[0].value), (5, 40.0));
        assert!(found[0].score.is_some_and(|z| z > THRESHOLD));
    }

    #[test]
    fn a_short_or_constant_series_has_no_outliers() {
        assert_eq!(detect(&series(&[1.0, 100.0, 1.0])), [], "too short");
        assert_eq!(detect(&series(&[2.0; 8])), [], "no spread");
    }

    /// #506 review, F-208: a flat integer reading with two one-degree steps has no outliers.
    #[test]
    fn f_208_a_flat_integer_series_with_small_steps_has_no_outliers() {
        let mut values = vec![20.0; 60];
        values[17] = 21.0;
        values[41] = 21.0;
        assert_eq!(detect(&series(&values)), []);
    }

    /// #506 review, F-208: 60 days of incident counts, mostly 0 with seven 1s and a 2, have
    /// no outliers.
    #[test]
    fn f_208_sparse_counts_have_no_outliers() {
        let mut values = vec![0.0; 60];
        for at in [5, 12, 19, 26, 33, 40, 47] {
            values[at] = 1.0;
        }
        values[30] = 2.0;
        assert_eq!(detect(&series(&values)), []);
    }

    /// F-208's cost: on the fallback path, two equal spikes in a flat series do not stand
    /// apart from each other, so neither is reported.
    #[test]
    fn f_208_two_equal_spikes_in_a_flat_series_are_not_separated() {
        let found = detect(&series(&[5.0, 5.0, 50.0, 5.0, 5.0, 5.0, 50.0, 5.0, 5.0]));
        assert_eq!(found, []);
    }

    /// F-208's cost, stated exactly: a spike within three times another residual is not
    /// reported, whether or not the two are equal (counts with a 12 and a 5).
    #[test]
    fn f_208_a_spike_within_three_times_another_is_not_separated() {
        let mut values = vec![0.0; 60];
        values[20] = 12.0;
        values[40] = 5.0;
        assert_eq!(detect(&series(&values)), [], "12 < 3 × 5");
        values[40] = 3.0;
        let found: Vec<u64> = detect(&series(&values)).iter().map(|f| f.first).collect();
        assert_eq!(found, [20], "12 ≥ 3 × 3: the 12 stands apart");
    }

    #[test]
    fn a_zero_mad_falls_back_to_the_mean_absolute_deviation() {
        // Most values equal: the MAD is 0, but the one far value is still found.
        let found = detect(&series(&[5.0, 5.0, 5.0, 50.0, 5.0, 5.0, 5.0]));
        assert_eq!(found.iter().map(|f| f.first).collect::<Vec<_>>(), [3]);
    }

    #[test]
    fn theil_sen_ends_find_an_end_spike_on_a_slope_and_leave_a_plain_slope_alone() {
        let mut values: Vec<f64> = (0..40).map(|i| f64::from(i) * 2.0).collect();
        // A small deterministic wiggle, so the residuals have a spread.
        for (i, v) in values.iter_mut().enumerate() {
            *v += [0.3, -0.2, 0.1, -0.4][i % 4];
        }
        let plain = detect_with(&series(&values), EndFit::TheilSen);
        assert_eq!(plain, [], "a slope's ends are on its line");
        values[0] = 40.0;
        let found = detect_with(&series(&values), EndFit::TheilSen);
        assert_eq!(found.iter().map(|f| f.first).collect::<Vec<_>>(), [0]);
        assert_eq!(
            detect_with(&series(&values), EndFit::Skip),
            [],
            "skipped ends"
        );
    }

    #[test]
    fn theil_sen_ignores_one_spike_among_its_points() {
        let mut points: Vec<(f64, f64)> = (1..=10)
            .map(|i| (f64::from(i), 3.0 * f64::from(i) + 1.0))
            .collect();
        points[4].1 = 500.0;
        let (slope, intercept) = theil_sen(&points).unwrap();
        assert!(
            (slope - 3.0).abs() < 1e-9 && (intercept - 1.0).abs() < 1e-9,
            "{slope} {intercept}"
        );
    }

    #[test]
    fn a_spike_against_a_slope_is_found() {
        // A steady rise with one value dropped well below it: over the raw values the slope
        // would inflate the MAD (F-205).
        let mut values: Vec<f64> = (0..60).map(|i| f64::from(i) * 2.0).collect();
        values[30] = 20.0;
        let found = detect(&series(&values));
        assert_eq!(found.iter().map(|f| f.first).collect::<Vec<_>>(), [30]);
    }
}
