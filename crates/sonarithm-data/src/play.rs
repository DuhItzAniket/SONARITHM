// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The rows a track plays, in the order it plays them (RFC-0009 §1): the rows its filter
//! keeps, without the rows that have no time value, ordered by the time field. NUMISONA's
//! encoders select and order a track's rows the same way (`encode.rs`, steps 1 and 2); an
//! analyzer that reads a track's series reads it in this order, so what it finds is what the
//! listener hears. A test in ECHOMETRIC checks the two agree on every encoded note.

use std::sync::Arc;

use arrow_array::cast::AsArray;
use arrow_array::types::Int64Type;
use arrow_array::{Array, ArrayRef, Int64Array, RecordBatch};
use arrow_schema::{DataType, Field, Schema};
use sonarithm_core::diagnostic::Diagnostics;

use crate::error::DataError;
use crate::meta::Role;
use crate::table::Table;
use crate::transform::{Transform, apply};
use crate::view::axis_values;

/// The column that carries each row's index through the filter.
const ROW_COLUMN: &str = "__snr_play_row";

/// The rows of `table` that an audification plays, in play order, each with the place where it
/// sounds, counted in samples: 0 is the first and one less than their number the last
/// (RFC-0007 §3, RFC-0009 §2). CURVASONA puts the series on an even grid over time, so a row
/// sounds at its share of the time between the first and the last row, and not at its number:
/// in hourly rows with a month missing, that month has its place too. Without a time field
/// that is numeric or temporal, or with no time between the rows, they are evenly spread.
///
/// The compiler times the insights of an audification with it, because the `Audify` event
/// names its first and last rows only (C05-T13). A test in the facade compares it with where
/// the encoder really puts a spike.
///
/// # Errors
///
/// As [`play_rows`].
pub fn play_positions(
    table: &Table,
    filter: Option<&str>,
    time: Option<&str>,
) -> Result<Vec<(u64, f64)>, DataError> {
    let rows = play_rows(table, filter, time)?;
    let values = time
        .map(str::to_owned)
        .or_else(|| x_field(table))
        .and_then(|field| axis_values(table, &field).ok());
    let at = |row: u64| {
        let values = values.as_ref()?;
        let row = usize::try_from(row).ok()?;
        (row < values.len() && values.is_valid(row)).then(|| values.value(row))
    };
    let ends = rows
        .first()
        .zip(rows.last())
        .and_then(|(&first, &last)| Some((at(first)?, at(last)?)))
        .filter(|(first, last)| last - first > 0.0 && (last - first).is_finite());
    #[expect(clippy::cast_precision_loss, reason = "row counts stay far below 2^53")]
    let count = |rows: usize| rows as f64;
    let last_place = count(rows.len().saturating_sub(1));
    Ok(rows
        .iter()
        .enumerate()
        .map(|(i, &row)| {
            let even = count(i);
            let place = ends.zip(at(row)).map_or(even, |((first, last), x)| {
                (x - first) / (last - first) * last_place
            });
            // Evenly spaced rows are at whole samples, whatever the division leaves over.
            let place = if (place - even).abs() < 1e-6 {
                even
            } else {
                place
            };
            (row, place)
        })
        .collect())
}

/// The rows of `table` a track plays, in play order: those `filter` (the data layer's
/// expression language) keeps, in table order; then, when `time` names a field or the table
/// has a field with role `x`, without the rows whose time value is missing, ordered by it
/// (stable, so rows with equal times keep their table order). A time field that is not
/// numeric or temporal leaves the table order.
///
/// # Errors
///
/// The filter's [`DataError`] when it cannot be applied.
pub fn play_rows(
    table: &Table,
    filter: Option<&str>,
    time: Option<&str>,
) -> Result<Vec<u64>, DataError> {
    let mut rows = filtered(table, filter)?;
    let time = time.map(str::to_owned).or_else(|| x_field(table));
    if let Some(field) = time
        && let Ok(values) = axis_values(table, &field)
    {
        let value = |row: u64| {
            usize::try_from(row)
                .ok()
                .filter(|&at| at < values.len() && values.is_valid(at))
                .map(|at| values.value(at))
                .filter(|v| !v.is_nan())
        };
        rows.retain(|&row| value(row).is_some());
        rows.sort_by(|&a, &b| {
            let (a, b) = (value(a).unwrap_or(f64::NAN), value(b).unwrap_or(f64::NAN));
            a.total_cmp(&b)
        });
    }
    Ok(rows)
}

/// The field a track with no field channel plays: CURVASONA's `audify`, whose only channel
/// is `loudness`. It is the field with role `y` when that is numeric, else the first numeric
/// field that is not the time field (`time`, else the field with role `x`) and not a provenance column (`__snr_…`). Numeric means
/// `Float64`, `Int64` or `Int32`, the columns `audify` reads. The encoder and the compiler's
/// analyzed fields both use this, so the detectors analyze the series that sounds
/// (RFC-0009 §1; #506 review).
#[must_use]
pub fn default_series(table: &Table, time: Option<&str>) -> Option<String> {
    // The time field, else the role-`x` field, as `play_rows` resolves it.
    let time = time.map(str::to_owned).or_else(|| x_field(table));
    let time = time.as_deref();
    let numeric = |name: &str| {
        table.column(name).is_ok_and(|column| {
            matches!(
                column.data_type(),
                DataType::Float64 | DataType::Int64 | DataType::Int32
            )
        })
    };
    let names = || table.schema().fields().iter().map(|field| field.name());
    names()
        .find(|name| {
            table
                .field_meta(name)
                .is_ok_and(|meta| meta.role == Some(Role::Y))
        })
        .filter(|name| numeric(name))
        .or_else(|| {
            names().find(|name| {
                Some(name.as_str()) != time && !name.starts_with("__snr_") && numeric(name)
            })
        })
        .cloned()
}

/// The field whose metadata gives it role `x`, if any.
fn x_field(table: &Table) -> Option<String> {
    table
        .schema()
        .fields()
        .iter()
        .find(|field| {
            table
                .field_meta(field.name())
                .is_ok_and(|meta| meta.role == Some(Role::X))
        })
        .map(|field| field.name().clone())
}

/// The rows `filter` keeps, in table order; every row without one.
fn filtered(table: &Table, filter: Option<&str>) -> Result<Vec<u64>, DataError> {
    let count = table.num_rows();
    let Some(expr) = filter else {
        return Ok((0..count).collect());
    };
    let batch = table.to_batch()?;
    let schema = batch.schema();
    let mut fields: Vec<Arc<Field>> = schema.fields().iter().cloned().collect();
    fields.push(Arc::new(Field::new(ROW_COLUMN, DataType::Int64, false)));
    let tagged_schema = Arc::new(Schema::new(fields).with_metadata(schema.metadata().clone()));
    let numbers = Int64Array::from_iter_values(0..i64::try_from(count).unwrap_or(i64::MAX));
    let mut columns: Vec<ArrayRef> = batch.columns().to_vec();
    columns.push(Arc::new(numbers));
    let tagged = RecordBatch::try_new(Arc::clone(&tagged_schema), columns).map_err(|err| {
        DataError::InvalidView {
            reason: err.to_string(),
        }
    })?;
    let tagged = table.next_generation(tagged_schema, vec![tagged])?;
    let kept = apply(
        &tagged,
        &Transform::Filter {
            expr: expr.to_owned(),
        },
        &mut Diagnostics::new(),
    )?;
    let rows = kept.column(ROW_COLUMN)?;
    Ok(rows
        .as_primitive_opt::<Int64Type>()
        .map(|rows| {
            rows.values()
                .iter()
                .filter_map(|&row| u64::try_from(row).ok())
                .collect()
        })
        .unwrap_or_default())
}
