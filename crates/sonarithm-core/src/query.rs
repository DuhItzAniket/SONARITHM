// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The answer to a statistics query (C05-T06; A11Y-22, A11Y-24, keyboard-and-navigation §7):
//! the core types ECHOMETRIC computes and AUDAXIS words, so neither engine depends on the
//! other (AGENTS rule 4). The app core's `nav_query` passes one from the first to the second.

use serde::{Deserialize, Serialize};

use crate::ids::RowRange;

/// A statistic of the query menu's "Statistics" section (keyboard §7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Statistic {
    /// The arithmetic mean.
    Mean,
    /// The middle value, or the mean of the two middle values.
    Median,
    /// The most frequent value, for discrete values only.
    Mode,
    /// The sample standard deviation (n − 1).
    StandardDeviation,
    /// The sum.
    Sum,
    /// How many values there are.
    Count,
}

/// Why a statistic has no value; each has its own message (keyboard §7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Unavailable {
    /// No usable values: all are missing, or the scope is empty.
    NoValues,
    /// The mode of continuous values: "Not meaningful for continuous values" (keyboard §7).
    NotMeaningful,
    /// Discrete values none of which occurs more than once: the mode is well defined, there
    /// just is none ("No value occurs more than once").
    NoRepeat,
    /// A standard deviation of fewer than two values ("needs at least two values").
    TooFew,
    /// A sum of values that do not add up: dates and instants, or temperatures on an
    /// interval scale such as °C or °F, whose zero is arbitrary.
    NotAdditive,
    /// The result is too large to compute: it overflowed to infinity.
    NonFinite,
    /// The value at an x: no point has this x (a category that is not there).
    NotFound,
}

/// Whether a field's values are measurements on a continuum or take repeated values, which
/// decides whether a mode means anything (keyboard §7: "Not meaningful for continuous
/// values"). Nominal and ordinal fields are discrete; quantitative, temporal and untyped
/// fields are continuous, counts and bins included, so a mode is never stated for an untyped
/// column of numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Scale {
    /// Continuous measurements.
    #[default]
    Continuous,
    /// Categories or ranks.
    Discrete,
}

/// What a field's numbers measure, which decides whether they add up and how a spread of
/// them is worded (C05-T06 review).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Measure {
    /// Amounts on a ratio scale, in the series' unit: they add up.
    #[default]
    Amount,
    /// Values on an interval scale (°C, °F): differences mean something, sums do not.
    Interval,
    /// Calendar dates as days since 1970-01-01: a spread is a number of days.
    Days,
    /// Instants as seconds since 1970-01-01T00:00:00 UTC: a spread is a duration.
    Seconds,
}

/// What a series' values are, as far as its statistics depend on it: the compiler reads it
/// from the field's type and unit, for the app core and the CLI alike.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ValueKind {
    /// Whether a mode applies.
    pub scale: Scale,
    /// Whether the values add up, and how a spread of them is worded.
    pub measure: Measure,
}

impl ValueKind {
    /// Values on `scale` that measure `measure`.
    #[must_use]
    pub const fn new(scale: Scale, measure: Measure) -> Self {
        Self { scale, measure }
    }
}

/// A statistic over a field's values, with what it cites (A11Y-24) and how much of it is
/// estimated (AGENTS rule 7).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StatAnswer {
    /// The statistic asked for.
    pub statistic: Statistic,
    /// Its value, or `None` with the reason in [`StatAnswer::unavailable`].
    pub value: Option<f64>,
    /// Why there is no value, when there is none.
    pub unavailable: Option<Unavailable>,
    /// The rows it cites: the median's middle row or rows, the mode's rows, or the rows it was
    /// computed over (as ranges).
    pub rows: Vec<RowRange>,
    /// The values it used.
    pub count: u64,
    /// The rows in scope without a usable value ("365 points (2 missing)").
    pub missing: u64,
    /// Of the values used, how many are estimates (not `exact`, `vector` or `user_edited`,
    /// 03 §4), so the answer can be qualified.
    pub estimated: u64,
    /// The mode's other values when several are as frequent, increasing.
    pub ties: Vec<f64>,
    /// What the values measure: a standard deviation of dates or instants is a duration.
    pub measure: Measure,
}

impl StatAnswer {
    /// An answer of `value`, citing `rows`.
    #[must_use]
    pub fn value(statistic: Statistic, value: f64, rows: Vec<RowRange>) -> Self {
        Self {
            statistic,
            value: Some(value),
            unavailable: None,
            rows,
            count: 0,
            missing: 0,
            estimated: 0,
            ties: Vec::new(),
            measure: Measure::Amount,
        }
    }

    /// An answer with no value, for `reason`.
    #[must_use]
    pub fn unavailable(statistic: Statistic, reason: Unavailable) -> Self {
        Self {
            statistic,
            value: None,
            unavailable: Some(reason),
            rows: Vec::new(),
            count: 0,
            missing: 0,
            estimated: 0,
            ties: Vec::new(),
            measure: Measure::Amount,
        }
    }
}
