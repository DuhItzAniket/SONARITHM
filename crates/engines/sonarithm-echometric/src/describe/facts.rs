// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The fact list: everything a description may say, as data (10 §4).

use std::collections::BTreeMap;

use serde::Serialize;
use sonarithm_core::engine::AnnotationParam;
use sonarithm_core::ids::{RowRange, TrackId};
use sonarithm_core::provenance::ProvenanceClass;

/// The format of a serialized [`FactList`]. **Experimental:** version 0 may change without
/// notice until phase D04 has used it.
pub const FORMAT: &str = "sonarithm-facts/0";

/// What a description may say about one sonification, in the order it says it.
///
/// **Experimental**, as its [`FORMAT`] is.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct FactList {
    /// [`FORMAT`].
    pub format: &'static str,
    /// The facts.
    pub facts: Vec<Fact>,
}

impl FactList {
    /// A list of `facts`.
    #[must_use]
    pub fn new(facts: Vec<Fact>) -> Self {
        Self {
            format: FORMAT,
            facts,
        }
    }

    /// Every number of the list: the only numbers a text about it may state. The numbers in
    /// the author's own words ([`FactKind::Author`]) and in names are not among them.
    pub fn quantities(&self) -> impl Iterator<Item = Quantity> + '_ {
        self.facts.iter().flat_map(Fact::quantities)
    }
}

/// The level of a fact (Lundgard & Satyanarayan 2021). There is no variant for L3, which is
/// a wording of these facts (D04), nor for L4, which is never automatic (A11Y-02).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[non_exhaustive]
pub enum Level {
    /// What is encoded and how.
    L1,
    /// Statistics and trends of the data.
    L2,
}

/// What a fact is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum FactKind {
    /// The title, the number of series, the length and the mode.
    Title,
    /// The spec author's own description. Its words and numbers are the author's: nothing
    /// here has checked them.
    Author,
    /// An experiment that is on (RFC-0006 §4).
    Experiment,
    /// How many steps (the spec's and its template's transforms) lie between the source and
    /// the values described.
    Steps,
    /// One of those steps.
    Step,
    /// The x axis and its range.
    XAxis,
    /// What a series sounds as, and when.
    Sounds,
    /// Which rows a series plays, when it does not play all of them.
    TrackFilter,
    /// What a channel of a series follows.
    Channel,
    /// How many values a series has and how many are missing.
    Values,
    /// The smallest value.
    Minimum,
    /// The largest value.
    Maximum,
    /// The mean, the median and the standard deviation.
    Average,
    /// The most frequent value of a series of categories or ranks.
    Mode,
    /// The first and the last value, and how often the direction changes between them.
    Trend,
    /// The largest rise or fall between two changes of direction.
    LargestChange,
    /// Where the confidence is lowest, relative to the series (OD-07).
    LowestConfidence,
    /// How many outliers there are.
    Outliers,
    /// One outlier.
    Outlier,
    /// That the detector never judges the first and the last value (F-207).
    OutlierEnds,
    /// How many changes of level there are.
    ChangePoints,
    /// One change of level.
    ChangePoint,
    /// After how many values the series repeats.
    Period,
}

/// What a number is, which decides how it is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum QuantityKind {
    /// A number of things: series, values, places in a series.
    Count,
    /// A value of the data, in its unit when it has one.
    Value,
    /// A year, written without a grouping separator.
    Year,
    /// A calendar date, as days since 1970-01-01.
    Date,
    /// An instant, as seconds since 1970-01-01T00:00:00 UTC.
    Instant,
    /// A span of time in the data, in seconds.
    Duration,
    /// A time in the sound, in seconds from its start.
    SoundTime,
    /// A frequency in hertz.
    Frequency,
    /// A confidence in [0, 1].
    Confidence,
}

/// A unit as the data gives it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UnitName {
    /// As written, such as `°C`.
    pub text: String,
    /// The UCUM code, such as `Cel`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ucum: Option<String>,
}

/// One number of a fact, unrounded.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Quantity {
    /// The number. Always finite.
    pub value: f64,
    /// What it is.
    pub kind: QuantityKind,
    /// Its unit, for a [`QuantityKind::Value`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<UnitName>,
    /// The most fraction digits it is written with.
    pub digits: u8,
}

impl Quantity {
    /// `value` as a `kind`, without a unit.
    #[must_use]
    pub const fn new(value: f64, kind: QuantityKind) -> Self {
        let digits = match kind {
            QuantityKind::Count | QuantityKind::Year | QuantityKind::Frequency => 0,
            QuantityKind::SoundTime | QuantityKind::Confidence => 2,
            _ => 3,
        };
        Self {
            value,
            kind,
            unit: None,
            digits,
        }
    }

    /// A number of things.
    #[must_use]
    pub fn count(n: usize) -> Self {
        Self::new(n as f64, QuantityKind::Count)
    }
}

/// How far the values behind a fact are estimates or computed (03 §4 rule 3).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Qualifier {
    /// How many of the values must not be stated plainly.
    pub qualified: u64,
    /// How many values there are.
    pub of: u64,
    /// Their class, or `None` when there are several.
    pub class: Option<ProvenanceClass>,
    /// The confidence of one value, or the median of several, when any is stated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
}

/// One fact.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Fact {
    /// The level.
    pub level: Level,
    /// What it is about.
    pub kind: FactKind,
    /// The series it is about, by its track.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series: Option<TrackId>,
    /// Its numbers, by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub numbers: BTreeMap<&'static str, Quantity>,
    /// Its names from the data and the spec (series, fields, categories), by name. A digit
    /// in one of them is part of the name and no number.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<&'static str, String>,
    /// Its words from a fixed set, such as `direction`: `rising`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub words: BTreeMap<&'static str, &'static str>,
    /// The rows it cites (A11Y-24), counted from 0 as in every [`RowRange`]. The app's table
    /// and the row numbers in [`Fact::numbers`] count from 1.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<RowRange>,
    /// How far it rests on estimates or computed values; `None` when it may be stated
    /// plainly.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qualifier: Option<Qualifier>,
    /// The detector and its thresholds, for a fact that rests on them (RFC-0009 §1).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub method: BTreeMap<String, AnnotationParam>,
}

impl Fact {
    /// A fact with nothing but its level and kind.
    #[must_use]
    pub const fn new(level: Level, kind: FactKind) -> Self {
        Self {
            level,
            kind,
            series: None,
            numbers: BTreeMap::new(),
            names: BTreeMap::new(),
            words: BTreeMap::new(),
            rows: Vec::new(),
            qualifier: None,
            method: BTreeMap::new(),
        }
    }

    pub(super) fn number(mut self, name: &'static str, quantity: Quantity) -> Self {
        self.numbers.insert(name, quantity);
        self
    }

    pub(super) fn name(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.names.insert(name, value.into());
        self
    }

    pub(super) fn word(mut self, name: &'static str, value: &'static str) -> Self {
        self.words.insert(name, value);
        self
    }

    /// The fact's numbers, its qualifier's among them.
    pub fn quantities(&self) -> impl Iterator<Item = Quantity> + '_ {
        let qualifier = self.qualifier.iter().flat_map(|q| {
            [
                Some(Quantity::new(q.qualified as f64, QuantityKind::Count)),
                Some(Quantity::new(q.of as f64, QuantityKind::Count)),
                q.confidence
                    .map(|c| Quantity::new(c, QuantityKind::Confidence)),
            ]
            .into_iter()
            .flatten()
        });
        self.numbers.values().cloned().chain(qualifier)
    }
}
