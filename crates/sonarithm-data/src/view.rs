// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Pages of table rows for views (03 §7; B04-T03): the always-available data table reads a
//! table page by page, optionally sorted, without the UI ever holding the whole table.
//!
//! A page keeps each row's index (so the table view links rows to the cursor through
//! `RowRef`) and converts every column to one of a few plain types the UI can show:
//! 64-bit floats, 64-bit integers, numbers as text, text and booleans. Dates, timestamps and
//! times of day become ISO 8601 text, which a screen reader reads as a date.
//!
//! **A value that is there is never a missing one (F-330, B04-T09).** A cell is `None` only
//! where its row has no value. Numbers that neither a float nor a signed integer holds
//! exactly are text, and a list, a record or raw bytes, which a cell cannot show, are
//! [`PageValues::NotShown`], which names what they are.
//! Provenance columns are pages' text like any
//! other, so estimates are named in the table (03 §4, AGENTS.md rule 7).

use arrow_array::cast::AsArray as _;
use arrow_array::types::{
    Date32Type, Date64Type, Decimal32Type, Decimal64Type, Decimal128Type, Decimal256Type,
    DurationMicrosecondType, DurationMillisecondType, DurationNanosecondType, DurationSecondType,
    Float16Type, Float32Type, Float64Type, Int8Type, Int16Type, Int32Type, Int64Type,
    Time32MillisecondType, Time32SecondType, Time64MicrosecondType, Time64NanosecondType,
    TimestampMicrosecondType, TimestampMillisecondType, TimestampNanosecondType,
    TimestampSecondType, UInt8Type, UInt16Type, UInt32Type, UInt64Type,
};
use arrow_array::{Array, ArrayRef, ArrowPrimitiveType, Float64Array};
use arrow_ord::ord::make_comparator;
use arrow_schema::{DataType, SortOptions, TimeUnit};

use sonarithm_core::calendar::civil_from_days;
use sonarithm_core::provenance::{Confidence, ProvenanceClass};
use sonarithm_core::query::{Measure, Scale, ValueKind};

use crate::error::DataError;
use crate::infer::semantic::numbers;
use crate::meta::FieldType;
use crate::provenance::{CLASS_CODES, CONF_COLUMN, PROV_COLUMN, RowProvenance};
use crate::table::{Table, is_text};

fn has_provenance(table: &Table) -> bool {
    let schema = table.schema();
    schema.index_of(PROV_COLUMN).is_ok() || schema.index_of(CONF_COLUMN).is_ok()
}

/// A class's code: its position in the 03 §4 list.
fn class_code(class: ProvenanceClass) -> u8 {
    CLASS_CODES
        .iter()
        .position(|c| *c == class)
        .and_then(|i| u8::try_from(i).ok())
        .unwrap_or(0)
}

/// The most rows one page may hold.
pub const MAX_PAGE_ROWS: u32 = 10_000;

/// What a value is that a table cell cannot show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unshown {
    /// A list of values.
    List,
    /// A record with fields of its own.
    Record,
    /// Raw bytes.
    Raw,
    /// Anything else, such as a map or an interval.
    Other,
}

impl Unshown {
    /// Every kind, in the order of its code in a page (ADR-0017 §6).
    pub const ALL: [Self; 4] = [Self::List, Self::Record, Self::Raw, Self::Other];

    /// Its name in the protocol, such as `list`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Record => "record",
            Self::Raw => "raw",
            Self::Other => "other",
        }
    }
}

/// A column of a page.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum PageValues {
    /// Floats; `None` where a row has no value.
    F64(Vec<Option<f64>>),
    /// Integers.
    I64(Vec<Option<i64>>),
    /// Numbers that neither of these holds exactly, as plain decimal text with every digit
    /// they have (`-1234.50`): unsigned 64-bit integers, decimals and durations.
    Number(Vec<Option<String>>),
    /// Text.
    Text(Vec<Option<String>>),
    /// Values that a cell cannot show: what they are, and which rows have one.
    NotShown(Unshown, Vec<bool>),
    /// Booleans.
    Bool(Vec<Option<bool>>),
    /// Provenance class codes, the positions in `provenance::CLASS_CODES` (03 §4).
    Provenance(Vec<u8>),
    /// Confidences; `None` where not applicable.
    Confidence(Vec<Option<f32>>),
}

/// One page of a table.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Page {
    /// The table's row count.
    pub total_rows: u64,
    /// The row indices on the page, in display order.
    pub rows: Vec<u64>,
    /// Every column, in table order: name and values.
    pub columns: Vec<(String, PageValues)>,
}

/// How a page is ordered.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PageSort {
    /// The field to sort by.
    pub field: String,
    /// Largest first.
    pub descending: bool,
}

impl PageSort {
    /// An order by `field`.
    #[must_use]
    pub fn new(field: impl Into<String>, descending: bool) -> Self {
        Self {
            field: field.into(),
            descending,
        }
    }
}

/// The values of `field` as floats: numbers, dates, timestamps and durations (03 §7).
///
/// # Errors
///
/// [`DataError::UnknownField`], or [`DataError::FieldTypeMismatch`] for other types.
pub fn axis_values(table: &Table, field: &str) -> Result<Float64Array, DataError> {
    let column = table.column(field)?;
    numbers(&column).ok_or_else(|| DataError::FieldTypeMismatch {
        op: "view",
        field: field.to_owned(),
        expected: "numbers, dates or timestamps",
        found: column.data_type().to_string(),
    })
}

/// How two rows of a table, given by index, are ordered.
pub(crate) type RowOrder = Box<dyn Fn(usize, usize) -> std::cmp::Ordering + Send + Sync>;

/// The one order of a sorted table: by the field, missing values last whatever the
/// direction, and rows of the same value by their index. Two rows are never equal, so a
/// page and a search ([`crate::find`]) agree on where each row is.
///
/// # Errors
///
/// [`DataError::UnknownField`] or [`DataError::FieldTypeMismatch`] for a sort field that is
/// missing or cannot be ordered.
pub(crate) fn row_order(table: &Table, sort: &PageSort) -> Result<RowOrder, DataError> {
    let column = table.column(&sort.field)?;
    let options = SortOptions {
        descending: sort.descending,
        nulls_first: false,
    };
    let compare = make_comparator(column.as_ref(), column.as_ref(), options).map_err(|_| {
        DataError::FieldTypeMismatch {
            op: "sort",
            field: sort.field.clone(),
            expected: "comparable values",
            found: column.data_type().to_string(),
        }
    })?;
    Ok(Box::new(move |a, b| compare(a, b).then(a.cmp(&b))))
}

/// Rows `offset..offset + limit` of `table` in `sort` order (stable; missing values last),
/// or in table order.
///
/// # Errors
///
/// [`DataError::InvalidView`] for a limit above [`MAX_PAGE_ROWS`];
/// [`DataError::UnknownField`] or [`DataError::FieldTypeMismatch`] for a sort field that is
/// missing or cannot be ordered.
pub fn table_page(
    table: &Table,
    offset: u64,
    limit: u32,
    sort: Option<&PageSort>,
) -> Result<Page, DataError> {
    if limit > MAX_PAGE_ROWS {
        return Err(DataError::InvalidView {
            reason: format!("a page holds at most {MAX_PAGE_ROWS} rows"),
        });
    }
    let total = table.num_rows();
    let order: Vec<u64> = match sort {
        None => {
            let end = offset.saturating_add(u64::from(limit)).min(total);
            (offset.min(total)..end).collect()
        }
        Some(sort) => {
            let compare = row_order(table, sort)?;
            let mut rows: Vec<usize> = (0..usize::try_from(total).unwrap_or(usize::MAX)).collect();
            rows.sort_by(|&a, &b| compare(a, b));
            rows.into_iter()
                .skip(usize::try_from(offset).unwrap_or(usize::MAX))
                .take(limit as usize)
                .map(|r| r as u64)
                .collect()
        }
    };
    let mut columns = Vec::new();
    let provenance = has_provenance(table)
        .then(|| RowProvenance::read(table))
        .transpose()?;
    for field in table.schema().fields() {
        let name = field.name();
        let page_values = match (&provenance, name.as_str()) {
            (Some(rows), PROV_COLUMN) => PageValues::Provenance(
                order
                    .iter()
                    .map(|&r| class_code(rows.get(usize::try_from(r).unwrap_or(0)).class))
                    .collect(),
            ),
            (Some(rows), CONF_COLUMN) => PageValues::Confidence(
                order
                    .iter()
                    .map(|&r| {
                        rows.get(usize::try_from(r).unwrap_or(0))
                            .confidence
                            .map(Confidence::get)
                    })
                    .collect(),
            ),
            _ => values(&table.column(name)?, &order),
        };
        columns.push((name.clone(), page_values));
    }
    Ok(Page {
        total_rows: total,
        rows: order,
        columns,
    })
}

/// The values of `rows` in `column`, in one of the page types.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per type, so that none is called missing by accident"
)]
pub(crate) fn values(column: &ArrayRef, rows: &[u64]) -> PageValues {
    let idx = |r: u64| usize::try_from(r).unwrap_or(usize::MAX);
    let valid = |r: u64| idx(r) < column.len() && column.is_valid(idx(r));
    macro_rules! ints {
        ($t:ty) => {{
            let a = column.as_primitive::<$t>();
            PageValues::I64(
                rows.iter()
                    .map(|&r| {
                        valid(r)
                            .then(|| i64::try_from(a.value(idx(r))).ok())
                            .flatten()
                    })
                    .collect(),
            )
        }};
    }
    macro_rules! floats {
        ($t:ty) => {{
            let a = column.as_primitive::<$t>();
            PageValues::F64(
                rows.iter()
                    .map(|&r| valid(r).then(|| f64::from(a.value(idx(r)))))
                    .collect(),
            )
        }};
    }
    // Values as text: `$write` makes it, and it has one for every value of the type.
    macro_rules! written {
        ($page:ident, $t:ty, $write:expr) => {{
            let a = column.as_primitive::<$t>();
            let write = $write;
            PageValues::$page(
                rows.iter()
                    .map(|&r| valid(r).then(|| write(a.value(idx(r)))))
                    .collect(),
            )
        }};
    }
    macro_rules! timestamps {
        ($t:ty, $unit:expr) => {
            written!(Text, $t, |v| timestamp_text(v, $unit))
        };
    }
    macro_rules! decimals {
        ($t:ty, $scale:expr) => {
            written!(Number, $t, |v: <$t as ArrowPrimitiveType>::Native| {
                decimal_text(&v.to_string(), *$scale)
            })
        };
    }
    match column.data_type() {
        DataType::Float64 => floats!(Float64Type),
        DataType::Float32 => floats!(Float32Type),
        DataType::Float16 => {
            let a = column.as_primitive::<Float16Type>();
            PageValues::F64(
                rows.iter()
                    .map(|&r| valid(r).then(|| f64::from(a.value(idx(r)))))
                    .collect(),
            )
        }
        DataType::Int8 => ints!(Int8Type),
        DataType::Int16 => ints!(Int16Type),
        DataType::Int32 => ints!(Int32Type),
        DataType::Int64 => ints!(Int64Type),
        DataType::UInt8 => ints!(UInt8Type),
        DataType::UInt16 => ints!(UInt16Type),
        DataType::UInt32 => ints!(UInt32Type),
        // One type for the whole column, whatever this page's rows hold.
        DataType::UInt64 => written!(Number, UInt64Type, |v: u64| v.to_string()),
        DataType::Decimal32(_, scale) => decimals!(Decimal32Type, scale),
        DataType::Decimal64(_, scale) => decimals!(Decimal64Type, scale),
        DataType::Decimal128(_, scale) => decimals!(Decimal128Type, scale),
        DataType::Decimal256(_, scale) => decimals!(Decimal256Type, scale),
        DataType::Boolean => {
            let a = column.as_boolean();
            PageValues::Bool(
                rows.iter()
                    .map(|&r| valid(r).then(|| a.value(idx(r))))
                    .collect(),
            )
        }
        DataType::Date32 => written!(Text, Date32Type, |v| date_text(i64::from(v))),
        DataType::Date64 => timestamps!(Date64Type, TimeUnit::Millisecond),
        DataType::Timestamp(TimeUnit::Second, _) => {
            timestamps!(TimestampSecondType, TimeUnit::Second)
        }
        DataType::Timestamp(TimeUnit::Millisecond, _) => {
            timestamps!(TimestampMillisecondType, TimeUnit::Millisecond)
        }
        DataType::Timestamp(TimeUnit::Microsecond, _) => {
            timestamps!(TimestampMicrosecondType, TimeUnit::Microsecond)
        }
        DataType::Timestamp(TimeUnit::Nanosecond, _) => {
            timestamps!(TimestampNanosecondType, TimeUnit::Nanosecond)
        }
        DataType::Time32(TimeUnit::Second) => {
            written!(Text, Time32SecondType, |v| time_text(
                i64::from(v),
                TimeUnit::Second
            ))
        }
        DataType::Time32(_) => written!(Text, Time32MillisecondType, |v| time_text(
            i64::from(v),
            TimeUnit::Millisecond
        )),
        DataType::Time64(TimeUnit::Microsecond) => {
            written!(Text, Time64MicrosecondType, |v| time_text(
                v,
                TimeUnit::Microsecond
            ))
        }
        DataType::Time64(_) => written!(Text, Time64NanosecondType, |v| time_text(
            v,
            TimeUnit::Nanosecond
        )),
        // In the column's own unit, which its heading names.
        DataType::Duration(unit) => {
            let write = |v: i64| v.to_string();
            match unit {
                TimeUnit::Second => written!(Number, DurationSecondType, write),
                TimeUnit::Millisecond => written!(Number, DurationMillisecondType, write),
                TimeUnit::Microsecond => written!(Number, DurationMicrosecondType, write),
                TimeUnit::Nanosecond => written!(Number, DurationNanosecondType, write),
            }
        }
        // Categories stored as anything but text: each row has the value its key stands for.
        DataType::Dictionary(_, stored) if !is_text(stored) => {
            let keys = crate::table::dictionary_keys(column.as_ref()).unwrap_or_default();
            let at: Vec<u64> = rows
                .iter()
                .map(|&r| {
                    let key = keys.get(idx(r)).copied().flatten();
                    key.and_then(|key| u64::try_from(key).ok())
                        .unwrap_or(u64::MAX)
                })
                .collect();
            values(column.as_any_dictionary().values(), &at)
        }
        DataType::Utf8
        | DataType::LargeUtf8
        | DataType::Utf8View
        | DataType::Dictionary(_, _)
        | DataType::Null => text(column, rows),
        other => PageValues::NotShown(unshown(other), rows.iter().map(|&r| valid(r)).collect()),
    }
}

/// What a value of a type is that no cell can show.
fn unshown(data_type: &DataType) -> Unshown {
    match data_type {
        DataType::List(_)
        | DataType::LargeList(_)
        | DataType::ListView(_)
        | DataType::LargeListView(_)
        | DataType::FixedSizeList(_, _) => Unshown::List,
        DataType::Struct(_) => Unshown::Record,
        DataType::Binary
        | DataType::LargeBinary
        | DataType::BinaryView
        | DataType::FixedSizeBinary(_) => Unshown::Raw,
        _ => Unshown::Other,
    }
}

/// A column's numbers for drawing: as [`numbers`], and decimals through `f64`, which is enough
/// for a plot. Their exact text is in a page.
pub(crate) fn drawn(column: &ArrayRef) -> Option<Float64Array> {
    if !matches!(
        column.data_type(),
        DataType::Decimal32(_, _)
            | DataType::Decimal64(_, _)
            | DataType::Decimal128(_, _)
            | DataType::Decimal256(_, _)
    ) {
        return numbers(column);
    }
    let rows: Vec<u64> = (0..u64::try_from(column.len()).unwrap_or(0)).collect();
    match values(column, &rows) {
        PageValues::Number(texts) => Some(
            texts
                .into_iter()
                .map(|text| text.and_then(|text| text.parse::<f64>().ok()))
                .collect(),
        ),
        _ => None,
    }
}

/// The values of `field` for a plot's axis: as [`axis_values`], and decimals.
///
/// # Errors
///
/// As [`axis_values`].
pub fn plot_values(table: &Table, field: &str) -> Result<Float64Array, DataError> {
    let column = table.column(field)?;
    drawn(&column).ok_or_else(|| DataError::FieldTypeMismatch {
        op: "view",
        field: field.to_owned(),
        expected: "numbers, dates or timestamps",
        found: column.data_type().to_string(),
    })
}

/// A field's numbers by table row, `None` where a row has no finite value, or `None` when
/// the field is absent or not numeric or temporal (the lint pass's facts, ADR-0032).
#[must_use]
pub fn field_numbers(table: &Table, field: &str) -> Option<Vec<Option<f64>>> {
    let values = axis_values(table, field).ok()?;
    Some(
        (0..values.len())
            .map(|row| {
                (values.is_valid(row))
                    .then(|| values.value(row))
                    .filter(|v| v.is_finite())
            })
            .collect(),
    )
}

/// A categorical field's labels by table row (text, a dictionary of text, or booleans),
/// `None` where missing; `None` for other fields (the lint pass's facts, ADR-0032).
#[must_use]
pub fn category_labels(table: &Table, field: &str) -> Option<Vec<Option<String>>> {
    let column = table.column(field).ok()?;
    let rows: Vec<u64> = (0..u64::try_from(column.len()).unwrap_or(0)).collect();
    match column.data_type() {
        DataType::Boolean => Some(
            column
                .as_boolean()
                .iter()
                .map(|b| b.map(|b| b.to_string()))
                .collect(),
        ),
        DataType::Utf8 | DataType::LargeUtf8 | DataType::Utf8View | DataType::Dictionary(_, _) => {
            match text(&column, &rows) {
                PageValues::Text(values) => Some(values),
                _ => None,
            }
        }
        _ => None,
    }
}

/// How many distinct values a categorical field has, missing values aside; `None` for other
/// fields (the lint pass's facts, ADR-0032).
#[must_use]
pub fn category_count(table: &Table, field: &str) -> Option<usize> {
    let labels = category_labels(table, field)?;
    Some(
        labels
            .into_iter()
            .flatten()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
    )
}

/// What `field`'s values are, for the statistics over them (C05-T06, keyboard §7): `declared`
/// (the spec's type for the field) wins over the field's own metadata (03 §3). A nominal or
/// ordinal field is discrete, and any other continuous, one without a type included. A date
/// column holds days, another date or time column seconds, and a temporal field of plain
/// numbers (years) values that do not add up; anything else is an amount. `None` when the
/// table has no such field.
#[must_use]
pub fn value_kind(table: &Table, field: &str, declared: Option<FieldType>) -> Option<ValueKind> {
    let column = table.column(field).ok()?;
    let own = || table.field_meta(field).ok().and_then(|meta| meta.ftype);
    let ftype = declared.or_else(own);
    let scale = match ftype {
        Some(FieldType::Nominal | FieldType::Ordinal) => Scale::Discrete,
        _ => Scale::Continuous,
    };
    let measure = match column.data_type() {
        DataType::Date32 => Measure::Days,
        dtype if dtype.is_temporal() => Measure::Seconds,
        _ if ftype == Some(FieldType::Temporal) => Measure::Interval,
        _ => Measure::Amount,
    };
    Some(ValueKind::new(scale, measure))
}

/// Text columns and dictionaries of text (provenance).
fn text(column: &ArrayRef, rows: &[u64]) -> PageValues {
    let idx = |r: u64| usize::try_from(r).unwrap_or(usize::MAX);
    // A dictionary's keys, read once (#508): an empty dictionary has only null keys, and a
    // key outside the values shows as a missing cell instead of another row's value.
    let keys = match column.data_type() {
        DataType::Dictionary(_, _) => crate::table::dictionary_keys(column.as_ref()).ok(),
        _ => None,
    };
    let cell = |r: u64| -> Option<String> {
        let i = idx(r);
        if i >= column.len() || column.is_null(i) {
            return None;
        }
        match column.data_type() {
            DataType::Utf8 => Some(column.as_string::<i32>().value(i).to_owned()),
            DataType::LargeUtf8 => Some(column.as_string::<i64>().value(i).to_owned()),
            DataType::Utf8View => Some(column.as_string_view().value(i).to_owned()),
            DataType::Dictionary(_, _) => {
                let dict = column.as_any_dictionary();
                let key = keys.as_ref()?.get(i).copied().flatten()?;
                let values = dict.values();
                match values.data_type() {
                    DataType::Utf8 => Some(values.as_string::<i32>().value(key).to_owned()),
                    DataType::LargeUtf8 => Some(values.as_string::<i64>().value(key).to_owned()),
                    DataType::Utf8View => Some(values.as_string_view().value(key).to_owned()),
                    _ => None,
                }
            }
            _ => None,
        }
    };
    PageValues::Text(rows.iter().map(|&r| cell(r)).collect())
}

/// `days` since 1970-01-01 as `YYYY-MM-DD`. Every day has one (F-330): after the year 9999 the
/// year has the digits it needs, without the sign that ISO 8601 asks for, which a screen reader
/// would read as a part of a sum (INFER); before the year 0 it has a minus sign and six digits.
fn date_text(days: i64) -> String {
    let (year, month, day) = civil_from_days(days);
    if year < 0 {
        format!("-{:06}-{month:02}-{day:02}", year.unsigned_abs())
    } else {
        format!("{year:04}-{month:02}-{day:02}")
    }
}

/// How many of `unit` make a second.
const fn per_second(unit: TimeUnit) -> i64 {
    match unit {
        TimeUnit::Second => 1,
        TimeUnit::Millisecond => 1_000,
        TimeUnit::Microsecond => 1_000_000,
        TimeUnit::Nanosecond => 1_000_000_000,
    }
}

/// `seconds` and `rest` in `unit` as `HH:MM:SS`, with the fraction's digits if there is one.
fn clock_text(seconds: u64, rest: u64, unit: TimeUnit) -> String {
    let width = per_second(unit).ilog10() as usize;
    let digits = format!("{rest:0width$}");
    let fraction = digits.trim_end_matches('0');
    format!(
        "{:02}:{:02}:{:02}{}{fraction}",
        seconds / 3_600,
        seconds / 60 % 60,
        seconds % 60,
        if fraction.is_empty() { "" } else { "." },
    )
}

/// A timestamp in `unit` since the epoch as RFC 3339 UTC text. Every one has a text, also
/// 9999-12-31, which databases write for "no end" (F-289), and any date after it (F-330).
fn timestamp_text(value: i64, unit: TimeUnit) -> String {
    const DAY_S: i64 = 86_400;
    let per_second = per_second(unit);
    let (seconds, rest) = (value.div_euclid(per_second), value.rem_euclid(per_second));
    let clock = clock_text(
        seconds.rem_euclid(DAY_S).unsigned_abs(),
        rest.unsigned_abs(),
        unit,
    );
    format!("{}T{clock}Z", date_text(seconds.div_euclid(DAY_S)))
}

/// A time of day in `unit` since midnight. A file can hold one outside the day: it is shown as
/// it is, never as another time.
fn time_text(value: i64, unit: TimeUnit) -> String {
    let per_second = per_second(unit).unsigned_abs();
    let size = value.unsigned_abs();
    let sign = if value < 0 { "-" } else { "" };
    format!(
        "{sign}{}",
        clock_text(size / per_second, size % per_second, unit)
    )
}

/// The integer `digits` with `scale` of them after the point: `-5` with 2 is `-0.05`. A
/// negative scale adds zeros.
fn decimal_text(digits: &str, scale: i8) -> String {
    let (sign, digits) = digits
        .strip_prefix('-')
        .map_or(("", digits), |rest| ("-", rest));
    let places = usize::from(scale.unsigned_abs());
    if scale <= 0 {
        let zeros = if digits == "0" { 0 } else { places };
        return format!("{sign}{digits}{}", "0".repeat(zeros));
    }
    let digits = format!("{digits:0>width$}", width = places + 1);
    let (whole, fraction) = digits.split_at(digits.len() - places);
    format!("{sign}{whole}.{fraction}")
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow_array::{
        BooleanArray, Date32Array, Int64Array, RecordBatch, StringArray, TimestampMillisecondArray,
    };
    use arrow_schema::{Field, Schema};
    use sonarithm_core::TableId;

    use super::*;

    fn table() -> Table {
        let schema = Arc::new(Schema::new(vec![
            Field::new("x", DataType::Float64, true),
            Field::new("n", DataType::Int64, true),
            Field::new("name", DataType::Utf8, true),
            Field::new("ok", DataType::Boolean, true),
            Field::new("day", DataType::Date32, true),
            Field::new("at", DataType::Timestamp(TimeUnit::Millisecond, None), true),
        ]));
        let batch = RecordBatch::try_new(
            schema,
            vec![
                Arc::new(Float64Array::from(vec![Some(3.0), None, Some(1.0)])),
                Arc::new(Int64Array::from(vec![Some(30), Some(10), Some(20)])),
                Arc::new(StringArray::from(vec![Some("c"), Some("a"), None])),
                Arc::new(BooleanArray::from(vec![Some(true), Some(false), None])),
                Arc::new(Date32Array::from(vec![Some(0), Some(19_000), None])),
                Arc::new(TimestampMillisecondArray::from(vec![
                    Some(1_500),
                    None,
                    Some(0),
                ])),
            ],
        )
        .unwrap();
        Table::from_batch(TableId(1), "t", batch)
    }

    /// RFC-0008 §3: a dictionary of string views reads as text, like one of plain strings.
    #[test]
    fn dictionaries_of_every_string_layout_read_as_text() {
        use arrow_array::types::Int8Type;
        use arrow_array::{DictionaryArray, Int8Array, LargeStringArray, StringViewArray};

        let keys = Int8Array::from(vec![Some(1), None, Some(0)]);
        let values: [ArrayRef; 3] = [
            Arc::new(StringArray::from(vec!["low", "high"])),
            Arc::new(LargeStringArray::from(vec!["low", "high"])),
            Arc::new(StringViewArray::from(vec!["low", "high"])),
        ];
        for values in values {
            let column: ArrayRef =
                Arc::new(DictionaryArray::<Int8Type>::try_new(keys.clone(), values).unwrap());
            assert_eq!(
                text(&column, &[0, 1, 2]),
                PageValues::Text(vec![Some("high".into()), None, Some("low".into())]),
                "{}",
                column.data_type()
            );
        }
    }

    #[test]
    fn a_page_converts_every_type_and_keeps_row_indices() {
        let page = table_page(&table(), 1, 5, None).unwrap();
        assert_eq!(page.total_rows, 3);
        assert_eq!(page.rows, [1, 2]);
        assert_eq!(page.columns[0].1, PageValues::F64(vec![None, Some(1.0)]));
        assert_eq!(page.columns[1].1, PageValues::I64(vec![Some(10), Some(20)]));
        assert_eq!(
            page.columns[2].1,
            PageValues::Text(vec![Some("a".into()), None])
        );
        assert_eq!(page.columns[3].1, PageValues::Bool(vec![Some(false), None]));
        assert_eq!(
            page.columns[4].1,
            PageValues::Text(vec![Some("2022-01-08".into()), None])
        );
        assert_eq!(
            page.columns[5].1,
            PageValues::Text(vec![None, Some("1970-01-01T00:00:00Z".into())])
        );
    }

    /// F-330: a value that is there is never a missing one, whatever its column's type is.
    /// Each column has a value in its first row and none in its second.
    #[test]
    fn f_330_only_a_row_without_a_value_is_missing() {
        use arrow_array::types::Int32Type;
        use arrow_array::{
            BinaryArray, Decimal128Array, Decimal256Array, DictionaryArray, DurationSecondArray,
            FixedSizeBinaryArray, Int32Array, ListArray, StructArray, Time32SecondArray,
            Time64MicrosecondArray, UInt64Array,
        };
        let number = |text: &str| PageValues::Number(vec![Some(text.into()), None]);
        let text = |text: &str| PageValues::Text(vec![Some(text.into()), None]);
        let not_shown = |what| PageValues::NotShown(what, vec![true, false]);
        let keys = || Int32Array::from(vec![Some(1), None]);
        // One digit more than an i128 has room for.
        let wide = <Decimal256Type as ArrowPrimitiveType>::Native::from_string(
            "1701411834604692317316873037158841057270",
        );
        let cases: Vec<(ArrayRef, PageValues)> = vec![
            (
                Arc::new(UInt64Array::from(vec![Some(u64::MAX), None])),
                number("18446744073709551615"),
            ),
            (
                Arc::new(
                    Decimal128Array::from(vec![Some(-123_450), None])
                        .with_precision_and_scale(10, 2)
                        .unwrap(),
                ),
                number("-1234.50"),
            ),
            (
                Arc::new(
                    Decimal256Array::from(vec![wide, None])
                        .with_precision_and_scale(50, 1)
                        .unwrap(),
                ),
                number("170141183460469231731687303715884105727.0"),
            ),
            (
                Arc::new(DurationSecondArray::from(vec![Some(-90), None])),
                number("-90"),
            ),
            (
                Arc::new(Date32Array::from(vec![Some(i32::MAX), None])),
                text("5881580-07-11"),
            ),
            (
                Arc::new(Time32SecondArray::from(vec![Some(52_200), None])),
                text("14:30:00"),
            ),
            (
                Arc::new(Time64MicrosecondArray::from(vec![Some(1_500_000), None])),
                text("00:00:01.5"),
            ),
            // Categories stored as numbers and as dates have their own type.
            (
                Arc::new(DictionaryArray::<Int32Type>::new(
                    keys(),
                    Arc::new(Int64Array::from(vec![10, 20])),
                )),
                PageValues::I64(vec![Some(20), None]),
            ),
            (
                Arc::new(DictionaryArray::<Int32Type>::new(
                    keys(),
                    Arc::new(Date32Array::from(vec![0, 1])),
                )),
                text("1970-01-02"),
            ),
            (
                Arc::new(ListArray::from_iter_primitive::<Int32Type, _, _>([
                    Some(vec![Some(1), None]),
                    None,
                ])),
                not_shown(Unshown::List),
            ),
            (
                Arc::new(StructArray::new(
                    vec![Field::new("a", DataType::Int64, true)].into(),
                    vec![Arc::new(Int64Array::from(vec![1, 2]))],
                    Some(vec![true, false].into()),
                )),
                not_shown(Unshown::Record),
            ),
            (
                Arc::new(BinaryArray::from_opt_vec(vec![Some(b"ab"), None])),
                not_shown(Unshown::Raw),
            ),
            (
                Arc::new(
                    FixedSizeBinaryArray::try_from_sparse_iter_with_size(
                        [Some([1_u8; 16]), None].into_iter(),
                        16,
                    )
                    .unwrap(),
                ),
                not_shown(Unshown::Raw),
            ),
        ];
        for (column, expected) in cases {
            assert_eq!(values(&column, &[0, 1]), expected, "{}", column.data_type());
        }
    }

    #[test]
    fn decimals_and_times_of_day_are_written_out() {
        for (digits, scale, expected) in [
            ("0", 2, "0.00"),
            ("-5", 2, "-0.05"),
            ("5", 0, "5"),
            ("-12", 3, "-0.012"),
            ("12345", 2, "123.45"),
            ("12", -3, "12000"),
            ("0", -3, "0"),
        ] {
            assert_eq!(decimal_text(digits, scale), expected, "{digits} {scale}");
        }
        for (value, unit, expected) in [
            (0, TimeUnit::Second, "00:00:00"),
            (86_399_999, TimeUnit::Millisecond, "23:59:59.999"),
            (1, TimeUnit::Nanosecond, "00:00:00.000000001"),
            // Outside a day, as it is in the file.
            (90_000, TimeUnit::Second, "25:00:00"),
            (-1, TimeUnit::Second, "-00:00:01"),
        ] {
            assert_eq!(time_text(value, unit), expected, "{value} {unit:?}");
        }
    }

    /// A plot takes decimals as floats; what reads the data's numbers for their meaning is not
    /// changed.
    #[test]
    fn decimals_are_drawn() {
        use arrow_array::Decimal128Array;
        let column: ArrayRef = Arc::new(
            Decimal128Array::from(vec![Some(123_456), None])
                .with_precision_and_scale(10, 2)
                .unwrap(),
        );
        let drawn = drawn(&column).unwrap();
        assert_eq!(drawn.iter().collect::<Vec<_>>(), [Some(1234.56), None]);
        assert!(numbers(&column).is_none());
    }

    /// F-289, F-330: every timestamp has a text, to the last one a column can hold.
    #[test]
    fn f_289_every_timestamp_has_a_text() {
        use TimeUnit::{Microsecond, Millisecond, Nanosecond, Second};
        for (value, unit, expected) in [
            (0, Second, "1970-01-01T00:00:00Z"),
            (-1, Second, "1969-12-31T23:59:59Z"),
            (-1, Millisecond, "1969-12-31T23:59:59.999Z"),
            (-1, Microsecond, "1969-12-31T23:59:59.999999Z"),
            (-1, Nanosecond, "1969-12-31T23:59:59.999999999Z"),
            (1_500, Millisecond, "1970-01-01T00:00:01.5Z"),
            (-86_400, Second, "1969-12-31T00:00:00Z"),
            (-62_135_596_800, Second, "0001-01-01T00:00:00Z"),
            // The last day, and the end of each unit in it.
            (253_402_214_400, Second, "9999-12-31T00:00:00Z"),
            (253_402_214_400_000, Millisecond, "9999-12-31T00:00:00Z"),
            (253_402_214_400_000_000, Microsecond, "9999-12-31T00:00:00Z"),
            (253_402_300_799, Second, "9999-12-31T23:59:59Z"),
            (253_402_300_799_999, Millisecond, "9999-12-31T23:59:59.999Z"),
            (
                253_402_300_799_999_999,
                Microsecond,
                "9999-12-31T23:59:59.999999Z",
            ),
            (253_402_300_800, Second, "10000-01-01T00:00:00Z"),
            (
                253_402_300_800_000_000,
                Microsecond,
                "10000-01-01T00:00:00Z",
            ),
            // The first day.
            (-377_705_116_800, Second, "-009999-01-01T00:00:00Z"),
            (-377_705_116_801, Second, "-010000-12-31T23:59:59Z"),
            // The smallest and the largest value of each unit.
            (i64::MIN, Second, "-292277022657-01-27T08:29:52Z"),
            (i64::MAX, Second, "292277026596-12-04T15:30:07Z"),
            (i64::MIN, Millisecond, "-292275055-05-16T16:47:04.192Z"),
            (i64::MAX, Millisecond, "292278994-08-17T07:12:55.807Z"),
            (i64::MIN, Microsecond, "-290308-12-21T19:59:05.224192Z"),
            (i64::MAX, Microsecond, "294247-01-10T04:00:54.775807Z"),
            (i64::MIN, Nanosecond, "1677-09-21T00:12:43.145224192Z"),
            (i64::MAX, Nanosecond, "2262-04-11T23:47:16.854775807Z"),
        ] {
            assert_eq!(timestamp_text(value, unit), expected, "{value} {unit:?}");
        }
        for (days, expected) in [
            (-1, "1969-12-31"),
            (2_932_896, "9999-12-31"),
            (2_932_897, "10000-01-01"),
            (i64::from(i32::MIN), "-5877641-06-23"),
            (i64::from(i32::MAX), "5881580-07-11"),
        ] {
            assert_eq!(date_text(days), expected, "{days}");
        }
    }

    /// F-289: what the table and its search get for "no end", with a time zone and without one,
    /// from every type that can hold it.
    #[test]
    fn f_289_the_last_day_of_the_calendar_is_not_missing_in_a_page() {
        use arrow_array::{Date64Array, TimestampMicrosecondArray, TimestampSecondArray};
        let last_day = 253_402_214_400_i64;
        let millis = last_day * 1_000;
        let micros = TimestampMicrosecondArray::from(vec![last_day * 1_000_000]);
        let columns: [(ArrayRef, &str); 6] = [
            (Arc::new(Date32Array::from(vec![2_932_896])), "9999-12-31"),
            (
                Arc::new(Date64Array::from(vec![millis])),
                "9999-12-31T00:00:00Z",
            ),
            (
                Arc::new(TimestampSecondArray::from(vec![last_day])),
                "9999-12-31T00:00:00Z",
            ),
            (Arc::new(micros.clone()), "9999-12-31T00:00:00Z"),
            (
                Arc::new(micros.clone().with_timezone("UTC")),
                "9999-12-31T00:00:00Z",
            ),
            // The instant, in UTC as every other.
            (
                Arc::new(micros.with_timezone("+05:30")),
                "9999-12-31T00:00:00Z",
            ),
        ];
        for (column, expected) in columns {
            assert_eq!(
                values(&column, &[0]),
                PageValues::Text(vec![Some(expected.into())]),
                "{}",
                column.data_type()
            );
        }
    }

    #[test]
    fn sorted_pages_put_missing_values_last() {
        let sort = PageSort {
            field: "x".into(),
            descending: false,
        };
        assert_eq!(
            table_page(&table(), 0, 10, Some(&sort)).unwrap().rows,
            [2, 0, 1]
        );
        let sort = PageSort {
            field: "n".into(),
            descending: true,
        };
        assert_eq!(table_page(&table(), 1, 1, Some(&sort)).unwrap().rows, [2]);
        assert!(table_page(&table(), 0, MAX_PAGE_ROWS + 1, None).is_err());
        assert!(axis_values(&table(), "name").is_err());
    }
}
