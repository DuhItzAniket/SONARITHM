// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! From a compile's spec, Score, data and annotations to its [`FactList`].
//!
//! A series is what an analyzer reads (RFC-0009 §1): one field over the rows a track plays,
//! in play order. Its statistics come from [`crate::query`], so a description agrees with the
//! query menu, and its trend from [`crate::detect::trends`], so it agrees with the insights.
//! Outliers, changes of level, periods and the place of a rise or fall are told only when
//! the spec asks for their detector: otherwise a description would name insights that the explorer does not have.

use std::collections::{BTreeMap, BTreeSet};

use arrow_schema::{DataType, TimeUnit};
use sonarithm_core::engine::{AnalyzedField, Annotation, AnnotationParam};
use sonarithm_core::ids::{AnalyzerId, RowRange, TableId, TrackId};
use sonarithm_core::provenance::{Confidence, Provenance, ProvenanceClass, median};
use sonarithm_core::query::{Measure, Statistic};
use sonarithm_core::score::{Mode, Score, ScoreEvent, ScoreTrack, TrackRole};
use sonarithm_core::units::Cents;
use sonarithm_data::view::category_labels;
use sonarithm_data::{DataBundle, RowProvenance, Table, Transform};
use sonarithm_spec::Spec;
use sonarithm_spec::data::{FieldType, Role};
use sonarithm_spec::sections::DescribeLevel;
use sonarithm_spec::track::{ChannelName, TrackSpec};

use super::facts::{Fact, FactKind, FactList, Level, Qualifier, Quantity, QuantityKind, UnitName};
use crate::detect::{self, Param, Params, Series};
use crate::engine::{CHANGEPOINTS, OUTLIERS, PERIODICITY, TREND_SEGMENTS, numbers};
use crate::query::{self, Scale, Scope, Value};

/// How many outliers, and how many changes of level, are told one by one: the ones with the
/// highest scores. The count always covers all of them.
pub const LISTED: usize = 3;

/// What a description is made from.
#[derive(Clone, Copy, Debug)]
pub struct Described<'a> {
    /// The spec with its defaults, after its template is expanded.
    pub spec: &'a Spec,
    /// What to call the sonification when the spec has no name.
    pub title: &'a str,
    /// The finished Score.
    pub score: &'a Score,
    /// The data after the spec's transforms, or `None` when it was not kept: then there is
    /// nothing to say at L2, and nothing about the x axis.
    pub data: Option<&'a DataBundle>,
    /// Every analyzer's annotations.
    pub annotations: &'a [Annotation],
    /// Each track's series, as the analyzers get them.
    pub fields: &'a [AnalyzedField],
    /// The keys of the experiments that are on.
    pub experiments: &'a [String],
}

impl Described<'_> {
    /// The levels `analysis.describe.levels` asks for; L1 and L2 without it. L3 gives no
    /// text before D04, and validation rejects L4 (A11Y-02).
    #[must_use]
    pub fn levels(&self) -> Vec<Level> {
        let asked = self
            .spec
            .analysis
            .as_ref()
            .and_then(|analysis| analysis.describe.as_ref())
            .and_then(|describe| describe.levels.as_ref());
        let Some(asked) = asked else {
            return vec![Level::L1, Level::L2];
        };
        [
            (DescribeLevel::L1, Level::L1),
            (DescribeLevel::L2, Level::L2),
        ]
        .into_iter()
        .filter(|(name, _)| asked.contains(name))
        .map(|(_, level)| level)
        .collect()
    }
}

/// The facts of a sonification, at every level this version has.
#[must_use]
pub fn facts(input: &Described<'_>) -> FactList {
    let tracks: Vec<&ScoreTrack> = input
        .score
        .tracks
        .iter()
        .filter(|track| track.role == TrackRole::Data)
        .collect();
    let axis = input
        .data
        .and_then(DataBundle::primary)
        .and_then(|table| Axis::of(input, table));
    let all: Vec<Told<'_>> = tracks
        .iter()
        .map(|track| Told::read(input, track, axis.as_ref()))
        .collect();

    let mut facts = vec![title(input, tracks.len())];
    if let Some(text) = &input.spec.description {
        facts.push(Fact::new(Level::L1, FactKind::Author).name("text", text));
    }
    for key in input.experiments {
        // RFC-0006 §4: no listener hears an experiment without being told.
        if let Some(experiment) = sonarithm_spec::experimental::experiment(key) {
            facts.push(
                Fact::new(Level::L1, FactKind::Experiment)
                    .word("key", experiment.key)
                    .word("summary", experiment.summary),
            );
        }
    }
    facts.extend(input.data.into_iter().flat_map(steps));
    facts.extend(axis.as_ref().and_then(|axis| axis.fact(&all)));
    for told in &all {
        facts.push(told.sounds());
        if let Some(filter) = told.spec.and_then(|spec| spec.filter.as_ref()) {
            facts.push(
                told.fact(Level::L1, FactKind::TrackFilter)
                    .name("expr", &filter.expr),
            );
        }
        facts.extend(told.channels(input));
    }
    for told in &all {
        told.statistics(input, &mut facts);
        told.insights(input, &mut facts);
    }
    // F-207: a listener who hears "no outliers" must know what was not looked at.
    if asks_for(input.spec, &OUTLIERS) && all.iter().any(|told| !told.finite.is_empty()) {
        let mut ends = Fact::new(Level::L2, FactKind::OutlierEnds);
        ends.method = method(detect::outliers::params());
        facts.push(ends);
    }
    FactList::new(facts)
}

fn title(input: &Described<'_>, series: usize) -> Fact {
    let name = input.spec.name.as_deref().unwrap_or(input.title);
    let mode = match input.score.header.mode {
        Mode::Analysis => "analysis",
        Mode::Presentation => "presentation",
        Mode::Monitoring => "monitoring",
    };
    Fact::new(Level::L1, FactKind::Title)
        .name("title", name)
        .number("series", Quantity::count(series))
        .number(
            "length",
            sound_time(input.score.header.duration.0, input.score.header.duration.0),
        )
        .word("mode", mode)
}

/// The steps between the source and the values described, so that a mean is not taken for
/// the mean of the file: how many, then each one. None when the data are the source's own.
/// Sorting changes no value, so steps that only sort are listed without that warning.
fn steps(data: &DataBundle) -> Vec<Fact> {
    let log = data.transform_log();
    if log.is_empty() {
        return Vec::new();
    }
    let mut facts = Vec::with_capacity(log.len() + 1);
    let sorts = |transform: &Transform| matches!(transform, Transform::Sort { .. });
    if !log.iter().all(|record| sorts(&record.transform)) {
        let count = Quantity::count(log.len());
        facts.push(Fact::new(Level::L1, FactKind::Steps).number("count", count));
    }
    for (index, record) in log.iter().enumerate() {
        let rows = |n: u64| Quantity::new(n as f64, QuantityKind::Count);
        let fact = Fact::new(Level::L1, FactKind::Step)
            .number("index", Quantity::count(index + 1))
            .number("rowsBefore", rows(record.rows_in))
            .number("rowsAfter", rows(record.rows_out))
            .word("op", record.transform.op());
        facts.push(match &record.transform {
            Transform::Filter { expr } => fact.name("expr", expr),
            Transform::Derive { expr, output } => fact.name("expr", expr).name("field", output),
            Transform::Sort { field, .. }
            | Transform::Bin { field, .. }
            | Transform::Smooth { field, .. }
            | Transform::Resample { field, .. }
            | Transform::Normalize { field, .. } => fact.name("field", field),
            _ => fact,
        });
    }
    facts
}

/// A time in a sound of `length` seconds. A tenth of a second or more gets hundredths; a
/// shorter sound gets the digits its length needs.
fn sound_time(t: f64, length: f64) -> Quantity {
    let mut quantity = Quantity::new(t, QuantityKind::SoundTime);
    if length < 0.1 {
        quantity.digits = quantity.digits.max(digits_for(0.0, length));
    }
    quantity
}

/// Whether the spec's `analysis.detect` names `detector`.
fn asks_for(spec: &Spec, detector: &AnalyzerId) -> bool {
    use sonarithm_spec::sections::Detector;
    spec.analysis.as_ref().is_some_and(|analysis| {
        analysis.detect.iter().any(|asked| {
            let id = match asked {
                Detector::Outliers => &OUTLIERS,
                Detector::Changepoints => &CHANGEPOINTS,
                Detector::Periodicity => &PERIODICITY,
                Detector::TrendSegments => &TREND_SEGMENTS,
                _ => return false,
            };
            id == detector
        })
    })
}

/// A detector's parameters as a fact records them.
fn method(params: Params) -> BTreeMap<String, AnnotationParam> {
    params
        .into_iter()
        .map(|(name, value)| {
            let value = match value {
                Param::Number(n) => AnnotationParam::Number(n),
                Param::Text(t) => AnnotationParam::Text(t.to_owned()),
            };
            (name.to_owned(), value)
        })
        .collect()
}

/// A field's spoken name: the spec's label wins over the data's own, and the field's name
/// stands in for both (04 §3).
fn label_of(spec: &Spec, table: Option<&Table>, field: &str) -> String {
    spec.data
        .fields
        .get(field)
        .and_then(|declared| declared.label.clone())
        .or_else(|| table?.field_meta(field).ok()?.label)
        .unwrap_or_else(|| field.to_owned())
}

/// A field's unit, chosen as its label is.
fn unit_of(spec: &Spec, table: &Table, field: &str) -> Option<UnitName> {
    let own = table.field_meta(field).ok().and_then(|meta| meta.unit);
    let declared = spec.data.fields.get(field).and_then(|f| f.unit.clone());
    match (declared, own) {
        // The data's code belongs to the data's unit, not to one the spec puts in its place.
        (Some(text), own) => Some(UnitName {
            ucum: own.filter(|unit| unit.text == text).and_then(|u| u.ucum),
            text,
        }),
        (None, Some(own)) => Some(UnitName {
            text: own.text,
            ucum: own.ucum,
        }),
        (None, None) => None,
    }
}

/// A field's declared or inferred type (03 §3.1), as the spec's type.
fn type_of(spec: &Spec, table: &Table, field: &str) -> Option<FieldType> {
    let declared = spec.data.fields.get(field).and_then(|f| f.field_type);
    declared.or_else(|| {
        use sonarithm_data::FieldType as Own;
        match table.field_meta(field).ok()?.ftype? {
            Own::Quantitative => Some(FieldType::Quantitative),
            Own::Temporal => Some(FieldType::Temporal),
            Own::Ordinal => Some(FieldType::Ordinal),
            Own::Nominal => Some(FieldType::Nominal),
            _ => None,
        }
    })
}

/// A numeric field's finite values by row, and what they are. Dates become days and
/// instants seconds since 1970, and durations seconds.
struct Column {
    values: Vec<Option<f64>>,
    /// What the raw numbers were divided by.
    divisor: f64,
    kind: QuantityKind,
    unit: Option<UnitName>,
}

impl Column {
    fn read(spec: &Spec, table: &Table, field: &str) -> Option<Self> {
        let column = table.column(field).ok()?;
        let raw = numbers(column.as_ref())?;
        let per_second = |unit: &TimeUnit| match unit {
            TimeUnit::Second => 1.0,
            TimeUnit::Millisecond => 1e3,
            TimeUnit::Microsecond => 1e6,
            TimeUnit::Nanosecond => 1e9,
        };
        let (kind, divisor) = match column.data_type() {
            DataType::Date32 => (QuantityKind::Date, 1.0),
            DataType::Date64 => (QuantityKind::Instant, 1e3),
            DataType::Timestamp(unit, _) => (QuantityKind::Instant, per_second(unit)),
            DataType::Duration(unit) => (QuantityKind::Duration, per_second(unit)),
            // Plain numbers on a temporal field are years, as AUDAXIS reads them.
            _ if type_of(spec, table, field) == Some(FieldType::Temporal) => {
                (QuantityKind::Year, 1.0)
            }
            _ => (QuantityKind::Value, 1.0),
        };
        Some(Self {
            values: raw
                .into_iter()
                .map(|v| v.map(|v| v / divisor).filter(|v| v.is_finite()))
                .collect(),
            divisor,
            kind,
            unit: (kind == QuantityKind::Value)
                .then(|| unit_of(spec, table, field))
                .flatten(),
        })
    }

    fn at(&self, row: u64) -> Option<f64> {
        self.values.get(usize::try_from(row).ok()?).copied()?
    }
}

/// The x axis: the time field, else a field that names the rows.
struct Axis {
    label: String,
    places: Places,
}

enum Places {
    Numbers(Column),
    Names(Vec<Option<String>>),
}

impl Axis {
    /// The time field as the encoders choose it (the substrate's, else the spec's field with
    /// role `x`, else the data's own), else the first field with role `category` or `label`.
    fn of(input: &Described<'_>, table: &Table) -> Option<Self> {
        let spec = input.spec;
        let schema = table.schema();
        let with_role = |wanted: &[Role], own: &[sonarithm_data::Role]| {
            let declared = spec
                .data
                .fields
                .iter()
                .find(|(name, field)| {
                    field.role.as_ref().is_some_and(|r| wanted.contains(r))
                        && table.field_index(name).is_ok()
                })
                .map(|(name, _)| name.clone());
            declared.or_else(|| {
                schema
                    .fields()
                    .iter()
                    .map(|field| field.name().clone())
                    .find(|name| {
                        table
                            .field_meta(name)
                            .is_ok_and(|meta| meta.role.is_some_and(|role| own.contains(&role)))
                    })
            })
        };
        let time = spec
            .substrate
            .as_ref()
            .and_then(|substrate| substrate.time.as_ref())
            .and_then(|time| time.field.clone())
            .filter(|field| table.field_index(field).is_ok())
            .or_else(|| with_role(&[Role::X], &[sonarithm_data::Role::X]));
        let field = time.or_else(|| {
            with_role(
                &[Role::Category, Role::Label],
                &[sonarithm_data::Role::Category, sonarithm_data::Role::Label],
            )
        })?;
        let places = match Column::read(spec, table, &field) {
            Some(column) => Places::Numbers(column),
            None => Places::Names(category_labels(table, &field)?),
        };
        Some(Self {
            label: label_of(spec, Some(table), &field),
            places,
        })
    }

    /// The axis with its range over the rows the series play.
    fn fact(&self, all: &[Told<'_>]) -> Option<Fact> {
        let points: Vec<&Point> = all.iter().flat_map(|told| &told.points).collect();
        let mut fact = Fact::new(Level::L1, FactKind::XAxis).name("field", &self.label);
        match &self.places {
            Places::Numbers(column) => {
                let xs = points.iter().filter_map(|p| match &p.place {
                    Place::At(x) => Some(x.value),
                    _ => None,
                });
                let (low, high) = bounds(xs)?;
                let digits = digits_for(low, high);
                for (name, value) in [("from", low), ("to", high)] {
                    fact = fact.number(name, column.quantity(value, digits));
                }
            }
            Places::Names(_) => {
                let names: BTreeSet<&str> = points
                    .iter()
                    .filter_map(|p| match &p.place {
                        Place::Named(name) => Some(name.as_str()),
                        _ => None,
                    })
                    .collect();
                if names.is_empty() {
                    return None;
                }
                fact = fact.number("categories", Quantity::count(names.len()));
            }
        }
        fact.qualifier = qualifier(points.iter().map(|p| p.provenance));
        Some(fact)
    }
}

impl Column {
    fn quantity(&self, value: f64, digits: u8) -> Quantity {
        let mut quantity = Quantity::new(value, self.kind);
        quantity.unit.clone_from(&self.unit);
        quantity.digits = quantity.digits.max(digits);
        quantity
    }

    /// A spread of the column's values: of dates, instants and durations it is a duration.
    fn spread(&self, value: f64, digits: u8) -> Quantity {
        match self.kind {
            QuantityKind::Date => Quantity::new(value * 86_400.0, QuantityKind::Duration),
            QuantityKind::Instant | QuantityKind::Duration => {
                Quantity::new(value, QuantityKind::Duration)
            }
            _ => {
                let mut quantity = Quantity::new(value, QuantityKind::Value);
                quantity.unit.clone_from(&self.unit);
                quantity.digits = quantity.digits.max(digits);
                quantity
            }
        }
    }
}

/// Where a value is.
#[derive(Clone, Debug)]
enum Place {
    /// On an axis of numbers, dates or instants.
    At(Quantity),
    /// At a category.
    Named(String),
    /// Without an axis: by [`Point::number`].
    Counted,
}

/// One row a track plays.
#[derive(Clone, Debug)]
struct Point {
    row: u64,
    place: Place,
    /// Its number, from 1: its row as the app's table shows it (`row`) or, when the data are
    /// no longer the source's rows, its place in the series (`nth`).
    number: (Quantity, &'static str),
    value: Option<f64>,
    provenance: Provenance,
    /// When it is heard, and at which pitch.
    heard: Option<Quantity>,
    pitch: Option<Cents>,
}

/// One data track with the series it plays.
struct Told<'a> {
    track: &'a ScoreTrack,
    spec: Option<&'a TrackSpec>,
    /// What the listener calls it.
    name: String,
    field: Option<&'a str>,
    /// The field's label, when an axis of places needs it.
    axis: Option<String>,
    column: Option<Column>,
    scale: Scale,
    nominal: bool,
    table: Option<(TableId, sonarithm_core::ids::Generation)>,
    /// Every row it plays, in play order.
    points: Vec<Point>,
    /// The indices in `points` of the finite values, in play order.
    finite: Vec<usize>,
    digits: u8,
    /// Whether a place on the x axis has several of the values, so that it does not name one.
    repeats: bool,
    /// Whether the values follow one another along x, each at a place of its own.
    ordered: bool,
}

impl<'a> Told<'a> {
    fn read(input: &Described<'a>, track: &'a ScoreTrack, axis: Option<&Axis>) -> Self {
        let spec = input.spec.tracks.iter().find(|t| t.id == track.id.as_str());
        let pitch = spec
            .and_then(|spec| spec.channels.pitch.as_ref())
            .and_then(|pitch| pitch.field.as_deref());
        let analyzed = input.fields.iter().find(|field| field.track == track.id);
        let mut told = Self {
            track,
            spec,
            name: sonarithm_spec::track_name(track.id.as_str(), pitch).to_owned(),
            field: analyzed.map(|analyzed| analyzed.field.as_str()),
            axis: axis.map(|axis| axis.label.clone()),
            column: None,
            scale: Scale::Continuous,
            nominal: false,
            table: None,
            points: Vec::new(),
            finite: Vec::new(),
            digits: 0,
            repeats: false,
            ordered: true,
        };
        let (Some(analyzed), Some(data)) = (analyzed, input.data) else {
            return told;
        };
        let Some(table) = data.primary() else {
            return told;
        };
        let length = input.score.header.duration.0;
        let column = Column::read(input.spec, table, &analyzed.field);
        let ftype = type_of(input.spec, table, &analyzed.field);
        told.nominal = ftype == Some(FieldType::Nominal);
        if matches!(ftype, Some(FieldType::Nominal | FieldType::Ordinal)) {
            told.scale = Scale::Discrete;
        }
        told.table = Some((table.id(), table.generation()));
        let provenance = RowProvenance::read(table).ok();
        // A template can compute its own table (box plots), which no transform records: its
        // rows are derived, and not the ones the app's table shows.
        let computed = provenance.as_ref().is_some_and(|p| {
            p.rows()
                .iter()
                .any(|row| row.class == ProvenanceClass::Derived)
        });
        let source_rows = data.transform_log().is_empty() && !computed;
        let heard = row_sounds(track);
        let rows = analyzed
            .rows
            .clone()
            .unwrap_or_else(|| (0..table.num_rows()).collect());
        told.points = rows
            .into_iter()
            .enumerate()
            .map(|(index, row)| {
                let number = if source_rows {
                    (Quantity::new((row + 1) as f64, QuantityKind::Count), "row")
                } else {
                    (Quantity::count(index + 1), "nth")
                };
                let at = usize::try_from(row).unwrap_or(usize::MAX);
                let place = match axis.map(|axis| &axis.places) {
                    Some(Places::Numbers(xs)) => xs
                        .at(row)
                        .map_or(Place::Counted, |x| Place::At(xs.quantity(x, 0))),
                    Some(Places::Names(names)) => names
                        .get(at)
                        .cloned()
                        .flatten()
                        .map_or(Place::Counted, Place::Named),
                    None => Place::Counted,
                };
                let sound = heard.get(&(table.id(), row));
                Point {
                    row,
                    place,
                    number,
                    value: column.as_ref().and_then(|column| column.at(row)),
                    provenance: provenance.as_ref().map_or(Provenance::EXACT, |p| p.get(at)),
                    heard: sound.map(|sound| sound_time(sound.t, length)),
                    pitch: sound.and_then(|sound| sound.pitch),
                }
            })
            .collect();
        told.finite = (0..told.points.len())
            .filter(|&index| told.value(index).is_some())
            .collect();
        if let Some((low, high)) = bounds(told.finite.iter().filter_map(|&i| told.value(i))) {
            told.digits = digits_for(low, high);
        }
        let xs = told.points.iter().filter_map(|p| match &p.place {
            Place::At(x) => Some(x.value),
            _ => None,
        });
        let x_digits = bounds(xs).map_or(0, |(low, high)| digits_for(low, high));
        for point in &mut told.points {
            if let Place::At(x) = &mut point.place {
                x.digits = x.digits.max(x_digits);
            }
        }
        told.column = column;
        told.order();
        told.time_audified();
        told
    }

    /// How the places of the values lie on the x axis.
    fn order(&mut self) {
        let places = || self.points.iter().map(|p| &p.place);
        let xs: Vec<f64> = places()
            .filter_map(|place| match place {
                Place::At(x) => Some(x.value),
                _ => None,
            })
            .collect();
        let names: Vec<&str> = places()
            .filter_map(|place| match place {
                Place::Named(name) => Some(name.as_str()),
                _ => None,
            })
            .collect();
        self.ordered = names.is_empty() && xs.windows(2).all(|pair| pair[0] < pair[1]);
        let mut sorted = xs.clone();
        sorted.sort_by(f64::total_cmp);
        let distinct: BTreeSet<&str> = names.iter().copied().collect();
        self.repeats =
            sorted.windows(2).any(|pair| pair[0] >= pair[1]) || distinct.len() < names.len();
    }

    /// When each row of an audification is heard. The waveform is the series on an even grid
    /// from its first to its last row, so a row has a moment of its own only when the rows
    /// are that grid. With uneven rows, such as those a filter leaves, the times are left
    /// out (C05-T13).
    fn time_audified(&mut self) {
        let [ScoreEvent::Audify(audify)] = self.track.events.as_slice() else {
            return;
        };
        let count = self.points.len();
        let playable = audify.rate > 0.0 && audify.rate.is_finite();
        if count < 2 || audify.samples.len() != count || !playable {
            return;
        }
        let xs: Option<Vec<f64>> = self
            .points
            .iter()
            .map(|p| match &p.place {
                Place::At(x) => Some(x.value),
                _ => None,
            })
            .collect();
        if let Some(xs) = xs {
            let first = xs.first().copied().unwrap_or(0.0);
            let last = xs.last().copied().unwrap_or(0.0);
            let step = (last - first) / (count - 1) as f64;
            let even = xs
                .iter()
                .enumerate()
                .all(|(i, x)| (x - (first + step * i as f64)).abs() <= step.abs() * 1e-6);
            if !even {
                return;
            }
        }
        // One digit more than the length needs, because its rows follow each other fast.
        let digits = digits_for(0.0, audify.duration().0).saturating_add(1);
        for (index, point) in self.points.iter_mut().enumerate() {
            let t = audify.t.0 + index as f64 / audify.rate;
            let mut heard = Quantity::new(t, QuantityKind::SoundTime);
            heard.digits = heard.digits.max(digits);
            point.heard = Some(heard);
        }
    }

    fn value(&self, index: usize) -> Option<f64> {
        self.points.get(index)?.value
    }

    fn fact(&self, level: Level, kind: FactKind) -> Fact {
        let mut fact = Fact::new(level, kind).name("series", &self.name);
        fact.series = Some(TrackId::clone(&self.track.id));
        fact
    }

    /// `value` as a value of the series.
    fn quantity(&self, value: f64) -> Quantity {
        self.column.as_ref().map_or_else(
            || Quantity::new(value, QuantityKind::Value),
            |column| column.quantity(value, self.digits),
        )
    }

    /// The qualifier of everything that rests on the whole series: on its finite values.
    fn whole(&self) -> Option<Qualifier> {
        qualifier(
            self.finite
                .iter()
                .filter_map(|&i| self.points.get(i))
                .map(|p| p.provenance),
        )
    }

    fn cite(&self, rows: impl IntoIterator<Item = u64>) -> Vec<RowRange> {
        let Some((table, generation)) = self.table else {
            return Vec::new();
        };
        let mut rows: Vec<u64> = rows.into_iter().collect();
        rows.sort_unstable();
        let mut out: Vec<RowRange> = Vec::new();
        for row in rows {
            match out.last_mut() {
                Some(last) if last.end == row => last.end = row + 1,
                _ => out.push(RowRange {
                    table,
                    generation,
                    start: row,
                    end: row + 1,
                }),
            }
        }
        out
    }

    /// What the track sounds as, and from when to when.
    fn sounds(&self) -> Fact {
        let mut fact = self.fact(Level::L1, FactKind::Sounds);
        let (mut tones, mut glides, mut audified) = (0_usize, 0_usize, 0_usize);
        let mut times: Option<(f64, f64)> = None;
        for event in &self.track.events {
            let (from, to) = match event {
                ScoreEvent::Note(note) => {
                    tones += 1;
                    (note.t.0, note.t.0 + note.dur.0)
                }
                ScoreEvent::Glide(glide) => {
                    glides += 1;
                    (glide.t0.0, glide.t1.0)
                }
                ScoreEvent::Audify(audify) => {
                    audified += 1;
                    (audify.t.0, audify.t.0 + audify.duration().0)
                }
                other => (other.start().0, other.start().0),
            };
            times = Some(times.map_or((from, to), |(a, b)| (a.min(from), b.max(to))));
        }
        let kind = match (tones, glides, audified) {
            (0, 0, 0) => "none",
            (0, 0, _) => "audified",
            (_, 0, _) => "tones",
            (0, _, _) => "glides",
            _ => "both",
        };
        fact = fact
            .word("kind", kind)
            .number("tones", Quantity::count(tones))
            .number("glides", Quantity::count(glides));
        if let Some((from, to)) = times.filter(|(a, b)| a.is_finite() && b.is_finite()) {
            fact = fact
                .number("from", sound_time(from, to))
                .number("to", sound_time(to, to));
        }
        fact
    }

    /// What each channel follows; for pitch also its range and what a higher value does.
    fn channels(&self, input: &Described<'_>) -> Vec<Fact> {
        let Some(spec) = self.spec else {
            return Vec::new();
        };
        let table = input.data.and_then(DataBundle::primary);
        let mut facts = Vec::new();
        for (channel, mapping) in spec.channels.present() {
            let Some(field) = mapping.field.as_deref() else {
                continue;
            };
            let mut fact = self
                .fact(Level::L1, FactKind::Channel)
                .word("channel", channel.key())
                .name("field", label_of(input.spec, table, field));
            if channel == ChannelName::Pitch {
                if let Some(range) = self.track.pitch_range {
                    for (name, pitch) in [("low", range.low), ("high", range.high)] {
                        let hertz = Quantity::new(pitch.to_hz().0, QuantityKind::Frequency);
                        fact = fact.number(name, hertz);
                    }
                }
                if self.field == Some(field)
                    && let Some(polarity) = self.polarity()
                {
                    fact = fact.word("polarity", polarity);
                }
            }
            facts.push(fact);
        }
        // A11Y-13: the pitch field, once more on another channel.
        if let Some(field) = spec
            .channels
            .pitch
            .as_ref()
            .and_then(|p| p.field.as_deref())
        {
            for redundant in &spec.redundant {
                let channel = match redundant {
                    sonarithm_spec::track::Redundant::Taps => ChannelName::Taps,
                    sonarithm_spec::track::Redundant::Duration => ChannelName::Duration,
                    _ => continue,
                };
                facts.push(
                    self.fact(Level::L1, FactKind::Channel)
                        .word("channel", channel.key())
                        .name("field", label_of(input.spec, table, field)),
                );
            }
        }
        facts
    }

    /// Whether the largest value sounds higher or lower than the smallest.
    fn polarity(&self) -> Option<&'static str> {
        let played = || {
            self.points
                .iter()
                .filter_map(|p| Some((p.value?, p.pitch?.0)))
        };
        let low = played().reduce(|a, b| if b.0 < a.0 { b } else { a })?;
        let high = played().reduce(|a, b| if b.0 > a.0 { b } else { a })?;
        match high.1.total_cmp(&low.1) {
            std::cmp::Ordering::Greater => Some("positive"),
            std::cmp::Ordering::Less => Some("negative"),
            std::cmp::Ordering::Equal => None,
        }
    }

    /// Adds the place of point `index` to `fact`: under `key` as a number, or as a name.
    fn place(&self, mut fact: Fact, key: &'static str, index: usize) -> Fact {
        let Some(point) = self.points.get(index) else {
            return fact;
        };
        if let (Some(axis), Place::At(_)) = (&self.axis, &point.place) {
            fact = fact.name("xField", axis);
        }
        match &point.place {
            Place::At(x) => fact.number(key, x.clone()),
            Place::Named(name) => fact.name(key, name),
            Place::Counted => fact
                .number(key, point.number.0.clone())
                .word("place", point.number.1),
        }
    }

    /// A fact about the one value at `index`: its value, its place and when it is heard.
    fn single(&self, kind: FactKind, index: usize) -> Option<Fact> {
        let point = self.points.get(index)?;
        let mut fact = self
            .fact(Level::L2, kind)
            .number("value", self.quantity(point.value?));
        fact = self.place(fact, "x", index);
        if self.repeats && !matches!(point.place, Place::Counted) {
            let (number, what) = &point.number;
            fact = fact.number("nth", number.clone()).word("place", what);
        }
        if let Some(heard) = &point.heard {
            fact = fact.number("heard", heard.clone());
        }
        fact.rows = self.cite([point.row]);
        fact.qualifier = qualifier([point.provenance]);
        Some(fact)
    }

    /// The counts, the extremes, the averages, the trend and where confidence is lowest.
    fn statistics(&self, input: &Described<'_>, facts: &mut Vec<Fact>) {
        if self.column.is_none() {
            return;
        }
        let mut values = self
            .fact(Level::L2, FactKind::Values)
            .number("values", Quantity::count(self.finite.len()))
            .number(
                "missing",
                Quantity::count(self.points.len() - self.finite.len()),
            );
        values.rows = self.cite(self.finite.iter().map(|&i| self.points[i].row));
        values.qualifier = self.whole();
        facts.push(values);

        // Strict comparisons keep the first of equal extremes.
        let extreme = |better: fn(f64, f64) -> bool| {
            self.finite.iter().copied().reduce(|best, index| {
                match (self.value(index), self.value(best)) {
                    (Some(a), Some(b)) if better(a, b) => index,
                    _ => best,
                }
            })
        };
        if let (Some(low), Some(high)) = (extreme(|a, b| a < b), extreme(|a, b| a > b)) {
            facts.extend(self.single(FactKind::Minimum, low));
            facts.extend(self.single(FactKind::Maximum, high));
        }
        facts.extend(self.average());
        if !self.nominal {
            self.trend(input, facts);
        }
        facts.extend(self.lowest_confidence());
    }

    /// The mean, median and standard deviation of measurements, or the most frequent value
    /// of categories and ranks, as the query menu answers them.
    fn average(&self) -> Option<Fact> {
        let (table, generation) = self.table?;
        // In row order, as the query menu sums, so both give the same last digit.
        let mut values: Vec<Value> = self
            .points
            .iter()
            .map(|p| Value {
                row: p.row,
                value: p.value,
                estimated: !p.provenance.class.states_plainly(),
            })
            .collect();
        values.sort_by_key(|v| v.row);
        let scope = Scope {
            table,
            generation,
            scale: self.scale,
            measure: Measure::Amount,
            values: &values,
        };
        let mut fact = match self.scale {
            Scale::Discrete => {
                let mode = query::answer(&scope, Statistic::Mode);
                // With ties, no one value is the most frequent.
                let value = mode.value.filter(|_| mode.ties.is_empty())?;
                let times: u64 = mode.rows.iter().map(RowRange::len).sum();
                let mut fact = self
                    .fact(Level::L2, FactKind::Mode)
                    .number("value", self.quantity(value))
                    .number("times", Quantity::new(times as f64, QuantityKind::Count));
                fact.rows = mode.rows;
                fact
            }
            // `Scale` can grow; an average is what every scale of numbers has.
            _ => {
                let of = |statistic| query::answer(&scope, statistic).value;
                let mut fact = self
                    .fact(Level::L2, FactKind::Average)
                    .number("mean", self.quantity(of(Statistic::Mean)?))
                    .number("median", self.quantity(of(Statistic::Median)?));
                if let (Some(column), Some(sd)) = (&self.column, of(Statistic::StandardDeviation)) {
                    fact = fact.number("standardDeviation", column.spread(sd, self.digits));
                }
                fact
            }
        };
        fact.qualifier = self.whole();
        Some(fact)
    }

    /// The finite values as the detectors read them.
    fn series(&self) -> Series {
        Series::new(
            self.finite
                .iter()
                .filter_map(|&i| self.points.get(i))
                .map(|p| (p.row, p.value)),
        )
    }

    /// From the first to the last value, with the number of changes of direction. Where the
    /// largest rise or fall is, is told only when the spec asks for `trend-segments`.
    /// Nothing is said when the values do not follow one another along x: categories have no
    /// order to rise in, and in a heat map or several series in one, x starts again.
    fn trend(&self, input: &Described<'_>, facts: &mut Vec<Fact>) {
        if !self.ordered {
            return;
        }
        let series = self.series();
        let segments = detect::trends::detect(&series);
        let (Some(&first), Some(&last)) = (self.finite.first(), self.finite.last()) else {
            return;
        };
        let (Some(from), Some(to)) = (self.value(first), self.value(last)) else {
            return;
        };
        if segments.is_empty() {
            return;
        }
        let band = detect::extrema::robust_range(&series)
            .map_or(0.0, |range| detect::extrema::HYSTERESIS * range);
        let change = to - from;
        let direction = if change > band {
            "rising"
        } else if change < -band {
            "falling"
        } else {
            "flat"
        };
        let mut fact = self
            .fact(Level::L2, FactKind::Trend)
            .word("direction", direction)
            .number("turns", Quantity::count(segments.len() - 1))
            .number("from", self.quantity(from))
            .number("to", self.quantity(to));
        fact = self.place(fact, "xFrom", first);
        fact = self.place(fact, "xTo", last);
        fact.qualifier = self.whole();
        fact.method = method(detect::trends::params());
        facts.push(fact);

        if !asks_for(input.spec, &TREND_SEGMENTS) {
            return;
        }
        // Each segment runs from its first row to the first row of the next one, which is
        // the turn between them; the last runs to the last value.
        let index: BTreeMap<u64, usize> = self
            .finite
            .iter()
            .filter_map(|&i| self.points.get(i).map(|p| (p.row, i)))
            .collect();
        let largest = segments
            .iter()
            .enumerate()
            .reduce(|best, next| {
                if next.1.value.abs() > best.1.value.abs() {
                    next
                } else {
                    best
                }
            })
            .filter(|(_, segment)| segments.len() > 1 && segment.label != "flat");
        let Some((at, segment)) = largest else {
            return;
        };
        let end = segments.get(at + 1).map_or(segment.last, |next| next.first);
        let (Some(&start), Some(&end)) = (index.get(&segment.first), index.get(&end)) else {
            return;
        };
        let (Some(from), Some(to)) = (self.value(start), self.value(end)) else {
            return;
        };
        let covered = || {
            self.finite
                .iter()
                .filter(|&&i| (start..=end).contains(&i))
                .filter_map(|&i| self.points.get(i))
        };
        let mut fact = self
            .fact(Level::L2, FactKind::LargestChange)
            .word("direction", segment.label)
            .number("from", self.quantity(from))
            .number("to", self.quantity(to));
        fact = self.place(fact, "xFrom", start);
        fact = self.place(fact, "xTo", end);
        fact.rows = self.cite(covered().map(|p| p.row));
        fact.qualifier = qualifier(covered().map(|p| p.provenance));
        fact.method = method(detect::trends::params());
        facts.push(fact);
    }

    /// Where the values that are not stated plainly are least certain, relative to the
    /// others (C02-T09, OD-07: no absolute cut-off).
    fn lowest_confidence(&self) -> Option<Fact> {
        let rated: Vec<(usize, f32)> = self
            .finite
            .iter()
            .filter_map(|&i| {
                let provenance = self.points.get(i)?.provenance;
                (!provenance.class.states_plainly())
                    .then_some(provenance.confidence)
                    .flatten()
                    .map(|confidence| (i, confidence.get()))
            })
            .collect();
        let confidences: Vec<f32> = rated.iter().map(|(_, c)| *c).collect();
        let stretch = sonarithm_core::lowest_confidence_stretch(&confidences)?;
        let &(index, _) = rated.get(stretch.middle())?;
        let median = Quantity::new(f64::from(stretch.median), QuantityKind::Confidence);
        let mut fact = self
            .fact(Level::L2, FactKind::LowestConfidence)
            .number("confidence", median);
        fact = self.place(fact, "x", index);
        fact.rows = self.cite([self.points.get(index)?.row]);
        Some(fact)
    }

    /// What the detectors the spec asks for found, or that they found nothing.
    fn insights(&self, input: &Described<'_>, facts: &mut Vec<Fact>) {
        if self.finite.is_empty() {
            return;
        }
        let found = |detector: &AnalyzerId| -> Option<Vec<&Annotation>> {
            asks_for(input.spec, detector).then(|| {
                input
                    .annotations
                    .iter()
                    .filter(|a| a.source == *detector && !a.is_rest())
                    .filter(|a| a.track.as_ref() == Some(&self.track.id))
                    .collect()
            })
        };
        if let Some(outliers) = found(&OUTLIERS) {
            let mut fact = self.fact(Level::L2, FactKind::Outliers);
            if self.finite.len() < detect::outliers::MIN_VALUES {
                // Not "none found": the detector did not look. This says nothing about the
                // values, so it needs no qualifier.
                let needed = Quantity::count(detect::outliers::MIN_VALUES);
                fact = fact.word("judged", "no").number("needed", needed);
            } else {
                fact = fact.number("count", Quantity::count(outliers.len()));
                fact.qualifier = self.whole();
            }
            fact.method = method(detect::outliers::params());
            facts.push(fact);
            for outlier in listed(outliers, "robustZ") {
                if let Some(index) = self.index_of(outlier.range.start)
                    && let Some(mut fact) = self.single(FactKind::Outlier, index)
                {
                    fact.method.clone_from(&outlier.params);
                    facts.push(fact);
                }
            }
        }
        if let Some(changes) = found(&CHANGEPOINTS) {
            let mut fact = self
                .fact(Level::L2, FactKind::ChangePoints)
                .number("count", Quantity::count(changes.len()));
            fact.qualifier = self.whole();
            fact.method = method(detect::changepoints::params());
            facts.push(fact);
            for change in listed(changes, "shift") {
                let (Some(index), Some(level)) = (
                    self.index_of(change.range.start),
                    change.value.filter(|v| v.is_finite()),
                ) else {
                    continue;
                };
                let mut fact = self
                    .fact(Level::L2, FactKind::ChangePoint)
                    .number("mean", self.quantity(self.scaled(level)));
                fact = self.place(fact, "x", index);
                fact.rows = self.cite([change.range.start]);
                // The mean after the change rests on many values, not on the one it starts at.
                fact.qualifier = self.whole();
                fact.method.clone_from(&change.params);
                facts.push(fact);
            }
        }
        if let Some(periods) = found(&PERIODICITY) {
            let period = periods.first().and_then(|p| Some((p, p.value?)));
            let mut fact = self.fact(Level::L2, FactKind::Period);
            fact.method = method(detect::periodicity::params());
            if let Some((annotation, rows)) = period {
                fact = fact.number("period", Quantity::new(rows, QuantityKind::Count));
                fact.method.clone_from(&annotation.params);
            }
            fact.qualifier = self.whole();
            facts.push(fact);
        }
    }

    /// A value an analyzer reports, which reads the column's raw numbers, in the units of
    /// [`Column`]: the two differ for instants and durations only.
    fn scaled(&self, raw: f64) -> f64 {
        self.column
            .as_ref()
            .map_or(raw, |column| raw / column.divisor)
    }

    fn index_of(&self, row: u64) -> Option<usize> {
        self.finite
            .iter()
            .copied()
            .find(|&i| self.points.get(i).is_some_and(|p| p.row == row))
    }
}

/// When a row is heard, and at which pitch.
#[derive(Clone, Copy, Debug)]
struct RowSound {
    t: f64,
    pitch: Option<Cents>,
}

/// Each row's sound on `track`, from the events that name their rows, timed as the insight
/// markers are (RFC-0009 §2): a note's onset, or a glide's breakpoint for the row (its last
/// breakpoint is a hold and no row, F-203). [`Told::time_audified`] times audifications.
fn row_sounds(track: &ScoreTrack) -> BTreeMap<(TableId, u64), RowSound> {
    let mut sounds = BTreeMap::new();
    for event in &track.events {
        match event {
            ScoreEvent::Note(note) => {
                if let Some(src) = note.src {
                    sounds.entry((src.table, src.row)).or_insert(RowSound {
                        t: note.t.0,
                        pitch: Some(note.pitch),
                    });
                }
            }
            ScoreEvent::Glide(glide) => {
                let Some(src) = glide.src else { continue };
                let count = u64::try_from(glide.curve.len()).unwrap_or(0);
                if count != src.len() + 1 && count != src.len() {
                    continue;
                }
                for (row, point) in (src.start..src.end).zip(&glide.curve) {
                    sounds.entry((src.table, row)).or_insert(RowSound {
                        t: point.t.0,
                        pitch: Some(point.pitch),
                    });
                }
            }
            _ => {}
        }
    }
    sounds
}

/// The [`LISTED`] annotations with the largest `score`, in row order.
fn listed<'a>(mut found: Vec<&'a Annotation>, score: &str) -> Vec<&'a Annotation> {
    let size = |a: &Annotation| match a.params.get(score) {
        Some(AnnotationParam::Number(n)) => n.abs(),
        _ => 0.0,
    };
    found.sort_by(|a, b| {
        size(b)
            .total_cmp(&size(a))
            .then(a.range.start.cmp(&b.range.start))
    });
    found.truncate(LISTED);
    found.sort_by_key(|a| a.range.start);
    found
}

/// How far `values` must be qualified, or `None` when all may be stated plainly.
fn qualifier(values: impl IntoIterator<Item = Provenance>) -> Option<Qualifier> {
    let mut of = 0_u64;
    let mut classes: BTreeSet<ProvenanceClass> = BTreeSet::new();
    let mut qualified = 0_u64;
    let mut confidences: Vec<f32> = Vec::new();
    for provenance in values {
        of += 1;
        if !provenance.class.states_plainly() {
            qualified += 1;
            classes.insert(provenance.class);
            confidences.extend(provenance.confidence.map(Confidence::get));
        }
    }
    (qualified > 0).then(|| Qualifier {
        qualified,
        of,
        class: (classes.len() == 1)
            .then(|| classes.first().copied())
            .flatten(),
        confidence: median(&confidences).map(f64::from),
    })
}

fn bounds(values: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    values.fold(None, |found, v| {
        Some(found.map_or((v, v), |(low, high): (f64, f64)| (low.min(v), high.max(v))))
    })
}

/// The most fraction digits for values between `low` and `high`: enough for three
/// significant digits of their range (of their size, when all are equal), so that data in
/// thousandths are not all told as 0. At most 15.
fn digits_for(low: f64, high: f64) -> u8 {
    let range = high - low;
    let mut size = if range > 0.0 { range } else { high.abs() };
    if size <= 0.0 || !size.is_finite() {
        return 0;
    }
    let mut digits = 2;
    while size < 1.0 && digits < 15 {
        size *= 10.0;
        digits += 1;
    }
    digits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_data_get_more_digits_and_other_data_do_not() {
        assert_eq!(digits_for(0.0, 40.0), 2);
        assert_eq!(digits_for(0.0, 0.5), 3);
        assert_eq!(digits_for(0.0, 0.000_4), 6);
        assert_eq!(digits_for(100.000_1, 100.000_5), 6);
        assert_eq!(digits_for(0.002, 0.002), 5);
        assert_eq!(digits_for(0.0, 0.0), 0);
    }

    #[test]
    fn a_qualifier_counts_what_is_not_stated_plainly() {
        use ProvenanceClass as C;
        let of = |classes: &[C]| {
            let values = classes.iter().map(|&class| Provenance {
                class,
                ..Provenance::EXACT
            });
            qualifier(values).map(|q| (q.qualified, q.of, q.class))
        };
        assert_eq!(of(&[C::Exact, C::Vector, C::UserEdited]), None);
        assert_eq!(
            of(&[C::Exact, C::CvEstimate, C::CvEstimate]),
            Some((2, 3, Some(C::CvEstimate)))
        );
        assert_eq!(of(&[C::MlEstimate, C::Derived]), Some((2, 2, None)));
    }
}
