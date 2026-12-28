// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Questions about a compiled Score's series (C05-T06, keyboard §7, FR-082): the smallest
//! and largest value, the range, the statistics and the value at an x.
//!
//! ECHOMETRIC computes an answer over every row the series plays, and AUDAXIS words it;
//! this module joins the two, so `sonarithm query` and the desktop app's query menu say the
//! same. An answer cites its rows (A11Y-24) and says how many of its values are estimates
//! (AGENTS rule 7).
//!
//! ```
//! use sonarithm::query::{Question, Statistic};
//! use sonarithm::{Sonarithm, Spec};
//!
//! let snr = Sonarithm::builder().with_default_engines().with_navigation().build()?;
//! let spec = Spec::from_json_str(r#"{ "specVersion": "0.1",
//!     "data": { "source": { "kind": "inline", "values": [
//!         { "day": 1, "rain": 3 }, { "day": 2, "rain": 0 }, { "day": 3, "rain": 1.5 } ] } },
//!     "substrate": { "time": { "field": "day" } },
//!     "tracks": [{ "id": "rain", "mark": "tone", "channels": { "pitch": { "field": "rain" } } }] }"#)?;
//! let compiled = snr.compile(&spec)?;
//! let queries = compiled.queries()?;
//! let series = queries.series()[0];
//! let answer = queries.ask(series, &Question::Statistic(Statistic::Mean))?;
//! assert_eq!(answer.value, Some(1.5));
//! assert_eq!((answer.rows[0].start, answer.rows[0].end), (0, 3));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use serde::Serialize;
use sonarithm_audaxis::announce::{Composer, Query, Settings, Verbosity};
use sonarithm_audaxis::nav::{Cursor, XTarget};
use sonarithm_core::ids::{Generation, RowRange, TableId};
use sonarithm_core::nav::{AxisName, NavKind, NavTree, PointNode, SeriesNode};
pub use sonarithm_core::nav::{NavNodeId, XType, XValue};
pub use sonarithm_core::query::{Measure, StatAnswer, Statistic, Unavailable, ValueKind};
pub use sonarithm_echometric::query::{Extreme, Extremes, Scale, Scope, Value, answer, extremes};
use sonarithm_i18n::Localizer;

use crate::compiled::Compiled;

/// Milliseconds in a second, and in a day.
const SECOND_MS: f64 = 1e3;
const DAY_MS: f64 = 86_400_000.0;

/// A question about one series.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Question {
    /// Its smallest value, and where it is.
    Minimum,
    /// Its largest value, and where it is.
    Maximum,
    /// From its smallest to its largest value, and the span between them.
    Range,
    /// A statistic over its values.
    Statistic(Statistic),
    /// The value at the point nearest an x, written as the x field's values are: a number, a
    /// year, a date such as `2026-03-01`, an instant such as `2026-03-01T12:00`, or a
    /// category. A series without an x field takes the position of the point, from 1.
    ValueAt(String),
}

impl Question {
    /// Every question that needs no x, in the order of the query menu (keyboard §7).
    pub const ALL: [Self; 9] = [
        Self::Minimum,
        Self::Maximum,
        Self::Range,
        Self::Statistic(Statistic::Mean),
        Self::Statistic(Statistic::Median),
        Self::Statistic(Statistic::Mode),
        Self::Statistic(Statistic::StandardDeviation),
        Self::Statistic(Statistic::Sum),
        Self::Statistic(Statistic::Count),
    ];

    /// Its name, such as `standard-deviation`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Minimum => "minimum",
            Self::Maximum => "maximum",
            Self::Range => "range",
            Self::ValueAt(_) => "value-at",
            Self::Statistic(statistic) => match statistic {
                Statistic::Mean => "mean",
                Statistic::Median => "median",
                Statistic::Mode => "mode",
                Statistic::StandardDeviation => "standard-deviation",
                Statistic::Sum => "sum",
                Statistic::Count => "count",
                _ => "statistic",
            },
        }
    }
}

/// A half-open range of table rows, `start` to one before `end`, counted from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Rows {
    /// The first row.
    pub start: u64,
    /// One past the last row.
    pub end: u64,
}

impl From<RowRange> for Rows {
    fn from(rows: RowRange) -> Self {
        Self {
            start: rows.start,
            end: rows.end,
        }
    }
}

/// An answer: its words, its numbers and the rows it cites.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Answer {
    /// The track of the series.
    pub series: String,
    /// What the series is called in the answer: the field's label, or its name.
    pub name: String,
    /// [`Question::name`].
    pub question: &'static str,
    /// The answer in words, qualified when it rests on estimates (A11Y-02).
    pub text: String,
    /// The value: the extreme, the statistic, the value at x, or the span of a range. `None`
    /// when there is none.
    pub value: Option<f64>,
    /// Why there is no value.
    pub unavailable: Option<Unavailable>,
    /// The smallest and the largest value, of a range.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<[f64; 2]>,
    /// The x of the point an extreme or a value at x is at.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<XValue>,
    /// What `x` is: a date is in days, and a timestamp in seconds, since 1970-01-01.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_type: Option<XType>,
    /// The unit of the series' values, as the spec or the data declares it.
    pub unit: Option<String>,
    /// What the values measure. A standard deviation of `days` or `seconds` is a duration.
    pub measure: Measure,
    /// The rows it cites: every row that holds the extreme or the mode, the median's middle
    /// rows, the row at x, or all the rows used.
    pub rows: Vec<Rows>,
    /// How many values it used.
    pub count: u64,
    /// How many rows of the series have no value.
    pub missing: u64,
    /// How many of the `count` values are estimates (03 §4).
    pub estimated: u64,
    /// The other modes, when several values are as frequent.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ties: Vec<f64>,
}

/// Why a question could not be asked.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum QueryError {
    /// The spec was compiled without navigation.
    #[error("queries need a compile with navigation (`Builder::with_navigation`)")]
    NoNavigation,
    /// The Score has no data series.
    #[error("the Score has no data series to ask about")]
    NoSeries,
    /// No series has this name.
    #[error("no series is called `{name}`; the spec has {}", .known.join(", "))]
    UnknownSeries {
        /// The name asked for.
        name: String,
        /// The tracks there are.
        known: Vec<String>,
    },
    /// The x is not written as the x field's values are.
    #[error("`{text}` cannot be read as {expected}")]
    UnreadableX {
        /// What was given.
        text: String,
        /// What the x field holds.
        expected: &'static str,
    },
    /// The answer could not be worded (a broken catalogue).
    #[error("the answer could not be worded: {0}")]
    Wording(String),
}

/// Asks questions of a compiled Score ([`Compiled::queries`]).
#[derive(Debug)]
pub struct Queries<'a> {
    compiled: &'a Compiled,
    tree: &'a NavTree,
    localizer: Localizer,
}

impl Compiled {
    /// Questions about this Score's series, answered in English.
    ///
    /// # Errors
    ///
    /// [`QueryError::NoNavigation`] when the spec was compiled without
    /// [`Builder::with_navigation`](crate::Builder::with_navigation).
    pub fn queries(&self) -> Result<Queries<'_>, QueryError> {
        Ok(Queries {
            compiled: self,
            tree: self.nav().ok_or(QueryError::NoNavigation)?,
            localizer: Localizer::new(sonarithm_i18n::SOURCE_LOCALE)
                .map_err(|err| QueryError::Wording(err.to_string()))?,
        })
    }

    /// `statistic` over every row the series `series` of [`Compiled::nav`] plays (its
    /// track's own filter applies), computed by ECHOMETRIC (C05-T06). A node that is no
    /// series has no values.
    #[must_use]
    pub fn statistic(&self, series: NavNodeId, statistic: Statistic) -> StatAnswer {
        let Some(tree) = self.nav() else {
            return StatAnswer::unavailable(statistic, Unavailable::NoValues);
        };
        self.with_scope(tree, series, |scope| answer(scope, statistic))
    }

    /// Calls `ask` with the values of `series`, in row order.
    fn with_scope<T>(
        &self,
        tree: &NavTree,
        series: NavNodeId,
        ask: impl FnOnce(&Scope<'_>) -> T,
    ) -> T {
        let mut values = Vec::new();
        let mut table = None;
        for id in tree.points(series) {
            if let Some(point) = point(tree, id) {
                table.get_or_insert((point.row.table, point.row.generation));
                values.push(Value {
                    row: point.row.row,
                    value: point.value,
                    estimated: !point.provenance.class.states_plainly(),
                });
            }
        }
        values.sort_by_key(|value| value.row);
        let (table, generation) = table.unwrap_or((TableId(0), Generation(0)));
        let kind = series_node(tree, series)
            .map(|node| self.value_kind(&node.track))
            .unwrap_or_default();
        ask(&Scope {
            table,
            generation,
            scale: kind.scale,
            measure: kind.measure,
            values: &values,
        })
    }
}

fn point(tree: &NavTree, id: NavNodeId) -> Option<&PointNode> {
    match &tree.node(id)?.kind {
        NavKind::Point(point) => Some(point),
        _ => None,
    }
}

fn series_node(tree: &NavTree, id: NavNodeId) -> Option<&SeriesNode> {
    match &tree.node(id)?.kind {
        NavKind::Series(series) => Some(series),
        _ => None,
    }
}

impl Queries<'_> {
    /// The series there are, in Score order.
    #[must_use]
    pub fn series(&self) -> Vec<NavNodeId> {
        self.tree.series().collect()
    }

    /// The series called `name`: the one whose track has this ID, else every series whose
    /// field has this name or label.
    ///
    /// # Errors
    ///
    /// [`QueryError::NoSeries`] and [`QueryError::UnknownSeries`].
    pub fn named(&self, name: &str) -> Result<Vec<NavNodeId>, QueryError> {
        let all: Vec<(NavNodeId, &SeriesNode)> = self
            .tree
            .series()
            .filter_map(|id| Some((id, series_node(self.tree, id)?)))
            .collect();
        if all.is_empty() {
            return Err(QueryError::NoSeries);
        }
        if let Some((id, _)) = all.iter().find(|(_, node)| node.track.as_str() == name) {
            return Ok(vec![*id]);
        }
        let found: Vec<NavNodeId> = all
            .iter()
            .filter(|(id, node)| node.field.as_deref() == Some(name) || self.label(*id) == name)
            .map(|(id, _)| *id)
            .collect();
        if found.is_empty() {
            return Err(QueryError::UnknownSeries {
                name: name.to_owned(),
                known: all
                    .iter()
                    .map(|(_, node)| format!("`{}`", node.track))
                    .collect(),
            });
        }
        Ok(found)
    }

    fn label(&self, series: NavNodeId) -> &str {
        self.tree
            .node(series)
            .and_then(|node| node.label.as_deref())
            .unwrap_or_default()
    }

    /// The answer to `question` about `series`.
    ///
    /// # Errors
    ///
    /// [`QueryError::NoSeries`] when `series` is no series of this Score, and
    /// [`QueryError::UnreadableX`] for an x that is not written as the x field's values are.
    pub fn ask(&self, series: NavNodeId, question: &Question) -> Result<Answer, QueryError> {
        let node = series_node(self.tree, series).ok_or(QueryError::NoSeries)?;
        let cursor = Cursor::at(self.tree, series).ok_or(QueryError::NoSeries)?;
        let x_type = self.x_type();
        // What ECHOMETRIC finds over the table: the count says how much was used, whatever
        // the question.
        let (used, extremes) =
            self.compiled
                .with_scope(self.tree, series, |scope| match question {
                    Question::Statistic(statistic) => (answer(scope, *statistic), None),
                    _ => (answer(scope, Statistic::Count), extremes(scope)),
                });
        let query = match question {
            Question::Minimum => Query::Minimum,
            Question::Maximum => Query::Maximum,
            Question::Range => Query::Range,
            Question::Statistic(_) => Query::Statistic(used.clone()),
            Question::ValueAt(text) => Query::ValueAt(x_target(text, x_type)?),
        };
        // Verbose: an answer on a page has the room to say what kind of estimate it is.
        let settings = Settings {
            verbosity: Verbosity::Verbose,
            ..Settings::default()
        };
        let said = Composer::new(&self.localizer, settings)
            .query(self.tree, &cursor, &query)
            .map_err(|err| QueryError::Wording(err.to_string()))?;
        let mut out = Answer {
            series: node.track.to_string(),
            name: self.label(series).to_owned(),
            question: question.name(),
            text: said.display,
            value: None,
            unavailable: None,
            range: None,
            x: None,
            x_type: None,
            unit: node.unit.clone(),
            measure: used.measure,
            rows: Vec::new(),
            count: used.count,
            missing: used.missing,
            estimated: used.estimated,
            ties: Vec::new(),
        };
        // The point the words name, for the questions that name one.
        let target = said.node.and_then(|id| point(self.tree, id));
        match question {
            Question::Statistic(_) => {
                out.value = used.value;
                out.unavailable = used.unavailable;
                out.rows = used.rows.into_iter().map(Rows::from).collect();
                out.ties = used.ties;
            }
            Question::Minimum | Question::Maximum | Question::Range => {
                let Some(found) = extremes else {
                    out.unavailable = Some(Unavailable::NoValues);
                    return Ok(out);
                };
                let (low, high) = (found.minimum.value, found.maximum.value);
                let mut rows = match question {
                    Question::Minimum => {
                        out.value = Some(low);
                        found.minimum.rows
                    }
                    Question::Maximum => {
                        out.value = Some(high);
                        found.maximum.rows
                    }
                    _ => {
                        out.value = Some(high - low).filter(|span| span.is_finite());
                        out.range = Some([low, high]);
                        let mut rows = found.minimum.rows;
                        rows.extend(found.maximum.rows);
                        rows
                    }
                };
                rows.sort_unstable();
                rows.dedup();
                out.rows = rows.into_iter().map(Rows::from).collect();
                if *question != Question::Range {
                    out.x = target.and_then(|point| point.x.clone());
                }
            }
            Question::ValueAt(_) => {
                let Some(point) = target else {
                    out.unavailable = Some(Unavailable::NotFound);
                    (out.count, out.missing, out.estimated) = (0, 0, 0);
                    return Ok(out);
                };
                let known = point.value.is_some();
                out.value = point.value;
                out.unavailable = (!known).then_some(Unavailable::NoValues);
                out.x.clone_from(&point.x);
                out.rows = vec![Rows {
                    start: point.row.row,
                    end: point.row.row + 1,
                }];
                out.count = u64::from(known);
                out.missing = u64::from(!known);
                out.estimated = u64::from(known && !point.provenance.class.states_plainly());
            }
        }
        out.x_type = out.x.as_ref().map(|_| x_type);
        Ok(out)
    }

    /// What the x values are.
    fn x_type(&self) -> XType {
        self.tree
            .iter()
            .find_map(|(_, node)| match &node.kind {
                NavKind::Axis(axis) if axis.axis == AxisName::X => Some(axis.values),
                _ => None,
            })
            .unwrap_or(XType::RowOrder)
    }
}

/// `text` as an x of a field that holds `x_type`.
fn x_target(text: &str, x_type: XType) -> Result<XTarget, QueryError> {
    let trimmed = text.trim();
    let unreadable = |expected| QueryError::UnreadableX {
        text: text.to_owned(),
        expected,
    };
    let number = || trimmed.parse::<f64>().ok().filter(|x| x.is_finite());
    #[expect(
        clippy::cast_precision_loss,
        reason = "milliseconds of the years 1000 to 2999 are far below 2^53"
    )]
    let instant_ms =
        || sonarithm_plotsona::calibrate::ticks::parse_date(trimmed).map(|ms| ms as f64);
    match x_type {
        XType::Category => Ok(XTarget::Category(trimmed.to_owned())),
        XType::Date => instant_ms()
            .map(|ms| XTarget::Number((ms / DAY_MS).floor()))
            .ok_or_else(|| unreadable("a date, such as 2026-03-01")),
        XType::Timestamp => instant_ms()
            .map(|ms| XTarget::Number(ms / SECOND_MS))
            .ok_or_else(|| unreadable("a date and time, such as 2026-03-01T12:00")),
        // Points without an x field are said and asked for from 1, and kept from 0.
        XType::RowOrder => number()
            .map(|position| XTarget::Number(position - 1.0))
            .ok_or_else(|| unreadable("the position of a point, such as 3")),
        _ => number()
            .map(XTarget::Number)
            .ok_or_else(|| unreadable("a number")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_x_is_read_as_the_x_field_writes_it() {
        let number = |text: &str, kind| x_target(text, kind).ok();
        assert_eq!(number("1980", XType::Year), Some(XTarget::Number(1980.0)));
        // 1 January 2026 is day 20454 since 1970.
        assert_eq!(
            number("2026-01-02", XType::Date),
            Some(XTarget::Number(20455.0))
        );
        assert_eq!(
            number("1970-01-02T01:00", XType::Timestamp),
            Some(XTarget::Number(90_000.0))
        );
        assert_eq!(number("3", XType::RowOrder), Some(XTarget::Number(2.0)));
        assert_eq!(
            number(" North ", XType::Category),
            Some(XTarget::Category("North".to_owned()))
        );
        for (text, kind) in [
            ("noon", XType::Number),
            ("NaN", XType::Number),
            ("20455", XType::Date),
            ("third", XType::RowOrder),
        ] {
            assert!(x_target(text, kind).is_err(), "{text}");
        }
    }
}
