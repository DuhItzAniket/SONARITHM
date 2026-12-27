// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Pages of table rows for views (03 §7; B04-T03): the always-available data table reads a
//! table page by page, optionally sorted, without the UI ever holding the whole table.
//!
//! A page keeps each row's index (so the table view links rows to the cursor through
//! `RowRef`) and converts every column to one of four plain types the UI can show:
//! 64-bit floats, 64-bit integers, text and booleans. Dates and timestamps become ISO 8601
//! text, which a screen reader reads as a date. Provenance columns are pages' text like any
//! other, so estimates are named in the table (03 §4, AGENTS.md rule 7).

use arrow_array::cast::AsArray as _;
use arrow_array::types::{
    Date32Type, Date64Type, Float16Type, Float32Type, Float64Type, Int8Type, Int16Type, Int32Type,
    Int64Type, TimestampMicrosecondType, TimestampMillisecondType, TimestampNanosecondType,
    TimestampSecondType, UInt8Type, UInt16Type, UInt32Type, UInt64Type,
};
use arrow_array::{Array, ArrayRef, Float64Array};
use arrow_ord::ord::make_comparator;
use arrow_schema::{DataType, SortOptions, TimeUnit};

use sonarithm_core::provenance::{Confidence, ProvenanceClass};
use sonarithm_core::query::{Measure, Scale, ValueKind};

use crate::error::DataError;
use crate::infer::semantic::numbers;
use crate::meta::FieldType;
use crate::provenance::{CLASS_CODES, CONF_COLUMN, PROV_COLUMN, RowProvenance};
use crate::table::Table;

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

/// A column of a page.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum PageValues {
    /// Floats; `None` where a row has no value.
    F64(Vec<Option<f64>>),
    /// Integers.
    I64(Vec<Option<i64>>),
    /// Text.
    Text(Vec<Option<String>>),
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
    macro_rules! timestamps {
        ($t:ty, $unit:expr) => {{
            let a = column.as_primitive::<$t>();
            PageValues::Text(
                rows.iter()
                    .map(|&r| {
                        valid(r)
                            .then(|| timestamp_text(a.value(idx(r)), $unit))
                            .flatten()
                    })
                    .collect(),
            )
        }};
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
        DataType::UInt64 => ints!(UInt64Type),
        DataType::Boolean => {
            let a = column.as_boolean();
            PageValues::Bool(
                rows.iter()
                    .map(|&r| valid(r).then(|| a.value(idx(r))))
                    .collect(),
            )
        }
        DataType::Date32 => {
            let a = column.as_primitive::<Date32Type>();
            PageValues::Text(
                rows.iter()
                    .map(|&r| {
                        valid(r)
                            .then(|| date_text(i64::from(a.value(idx(r)))))
                            .flatten()
                    })
                    .collect(),
            )
        }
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
        _ => text(column, rows),
    }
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

/// Text columns, dictionaries of text (provenance) and anything else, as text.
fn text(column: &ArrayRef, rows: &[u64]) -> PageValues {
    let idx = |r: u64| usize::try_from(r).unwrap_or(usize::MAX);
    // A dictionary's keys, read once (#508): an empty dictionary has only null keys, and a
    // key outside the values shows as a missing cell instead of another row's value.
    let keys = match column.data_type() {
        DataType::Dictionary(_, _) => crate::table::dictionary_keys(column.as_ref()).ok(),
        _ => None,
    };
    // Any other type that has numbers, such as a duration: converted once, not per cell.
    let plain = match column.data_type() {
        DataType::Utf8 | DataType::LargeUtf8 | DataType::Utf8View | DataType::Dictionary(_, _) => {
            None
        }
        _ => numbers(column),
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
            _ => plain
                .as_ref()
                .and_then(|n| n.is_valid(i).then(|| n.value(i).to_string())),
        }
    };
    PageValues::Text(rows.iter().map(|&r| cell(r)).collect())
}

/// `days` since 1970-01-01 as `YYYY-MM-DD`.
fn date_text(days: i64) -> Option<String> {
    let epoch = jiff::civil::date(1970, 1, 1);
    let span = jiff::Span::new().try_days(days).ok()?;
    epoch.checked_add(span).ok().map(|d| d.to_string())
}

/// A timestamp in `unit` since the epoch as RFC 3339 UTC text. `None` outside the calendar,
/// which ends with the years -9999 and 9999.
///
/// Through the calendar and not through `jiff::Timestamp`, whose range stops 26 hours before
/// the calendar's, so that every time zone has a date there: 9999-12-31, which databases write
/// for "no end", has none in it (F-289).
fn timestamp_text(value: i64, unit: TimeUnit) -> Option<String> {
    let per_second: i64 = match unit {
        TimeUnit::Second => 1,
        TimeUnit::Millisecond => 1_000,
        TimeUnit::Microsecond => 1_000_000,
        TimeUnit::Nanosecond => 1_000_000_000,
    };
    // The rest is not negative and below a second, so it fits.
    let rest = value.rem_euclid(per_second) * (1_000_000_000 / per_second);
    let since = jiff::SignedDuration::new(value.div_euclid(per_second), i32::try_from(rest).ok()?);
    let epoch = jiff::civil::date(1970, 1, 1).at(0, 0, 0, 0);
    let at = epoch.checked_add(since).ok()?;
    Some(format!("{at}Z"))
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

    /// F-289: the whole calendar has a text, and nothing beyond it. The texts are written out
    /// and not made with jiff, whose timestamps end before the calendar does. jiff before 0.2.39
    /// could also panic beyond it.
    #[test]
    fn f_289_a_timestamp_has_a_text_in_the_whole_calendar() {
        use TimeUnit::{Microsecond, Millisecond, Nanosecond, Second};
        for (value, unit, expected) in [
            (0, Second, Some("1970-01-01T00:00:00Z")),
            (-1, Second, Some("1969-12-31T23:59:59Z")),
            (-1, Millisecond, Some("1969-12-31T23:59:59.999Z")),
            (-1, Microsecond, Some("1969-12-31T23:59:59.999999Z")),
            (-1, Nanosecond, Some("1969-12-31T23:59:59.999999999Z")),
            (1_500, Millisecond, Some("1970-01-01T00:00:01.5Z")),
            (-86_400, Second, Some("1969-12-31T00:00:00Z")),
            (-62_135_596_800, Second, Some("0001-01-01T00:00:00Z")),
            // The last day, and the end of each unit in it.
            (253_402_214_400, Second, Some("9999-12-31T00:00:00Z")),
            (
                253_402_214_400_000,
                Millisecond,
                Some("9999-12-31T00:00:00Z"),
            ),
            (
                253_402_214_400_000_000,
                Microsecond,
                Some("9999-12-31T00:00:00Z"),
            ),
            (253_402_300_799, Second, Some("9999-12-31T23:59:59Z")),
            (
                253_402_300_799_999,
                Millisecond,
                Some("9999-12-31T23:59:59.999Z"),
            ),
            (
                253_402_300_799_999_999,
                Microsecond,
                Some("9999-12-31T23:59:59.999999Z"),
            ),
            (253_402_300_800, Second, None),
            (253_402_300_800_000_000, Microsecond, None),
            // The first day.
            (-377_705_116_800, Second, Some("-009999-01-01T00:00:00Z")),
            (-377_705_116_801, Second, None),
            // The smallest and the largest value of each unit.
            (i64::MIN, Second, None),
            (i64::MAX, Second, None),
            (i64::MIN, Millisecond, None),
            (i64::MAX, Millisecond, None),
            (i64::MIN, Microsecond, None),
            (i64::MAX, Microsecond, None),
            (i64::MIN, Nanosecond, Some("1677-09-21T00:12:43.145224192Z")),
            (i64::MAX, Nanosecond, Some("2262-04-11T23:47:16.854775807Z")),
        ] {
            assert_eq!(
                timestamp_text(value, unit).as_deref(),
                expected,
                "{value} {unit:?}"
            );
        }
        for (days, expected) in [
            (-1, Some("1969-12-31")),
            (2_932_896, Some("9999-12-31")),
            (2_932_897, None),
            (i64::from(i32::MIN), None),
            (i64::from(i32::MAX), None),
        ] {
            assert_eq!(date_text(days).as_deref(), expected, "{days}");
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
