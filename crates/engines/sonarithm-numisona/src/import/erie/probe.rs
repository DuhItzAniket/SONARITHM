// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Looking at the data while importing.
//!
//! Some Erie constructs say something about the data that a SONARITHM spec has to say in
//! numbers: how long a second-long tone lies on the time axis, which values a `repeat` runs
//! over, where "nice" bins start. For data written in the Erie spec the importer reads it as
//! the compiler will, and runs each imported transform on it. Nothing it works out is written
//! back as data, so a value never loses its provenance (03 §4). Data in a file is not opened;
//! what depends on it is then approximated or left out, and the report says so.

use serde_json::Value;
use sonarithm_data::{Format, ReadOptions, Table, Transform};

use crate::encode::columns;

/// The imported data after the transforms imported so far.
#[derive(Clone, Debug)]
pub(super) struct Probe {
    table: Table,
}

/// One value of a field that groups rows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Group {
    /// The value as a person reads it.
    pub(super) label: String,
    /// The value in the expression language.
    pub(super) literal: String,
}

impl Group {
    /// A group for a text or number written in the Erie spec.
    pub(super) fn of(value: &Value) -> Option<Self> {
        match value {
            Value::String(text) => Some(Self {
                label: text.clone(),
                literal: quoted(text),
            }),
            Value::Number(_) | Value::Bool(_) => Some(Self {
                label: value.to_string(),
                literal: value.to_string(),
            }),
            _ => None,
        }
    }
}

impl Probe {
    /// Reads records as an `inline` source is read; `None` when they cannot be.
    pub(super) fn new(values: &[Value]) -> Option<Self> {
        let bytes = serde_json::to_vec(values).ok()?;
        let loaded =
            sonarithm_data::read_bytes(&bytes, Format::Json, "inline.json", &ReadOptions::new())
                .ok()?;
        let table = loaded.bundle.primary()?.clone();
        Some(Self { table })
    }

    /// The data after one imported transform; `None` when it cannot run.
    pub(super) fn after(&self, transform: &Value) -> Option<Self> {
        let transform: Transform = serde_json::from_value(transform.clone()).ok()?;
        let mut ignored = sonarithm_core::Diagnostics::new();
        let table = sonarithm_data::apply(&self.table, &transform, &mut ignored).ok()?;
        Some(Self { table })
    }

    /// Whether the data has this field.
    pub(super) fn has(&self, field: &str) -> bool {
        self.table.column(field).is_ok()
    }

    /// Whether the field holds plain numbers (not dates, whose unit the spec does not show).
    pub(super) fn is_numeric(&self, field: &str) -> bool {
        self.table
            .column(field)
            .is_ok_and(|column| column.data_type().is_numeric())
    }

    /// The field's numbers by row, in the units the encoder uses; NaN where missing.
    pub(super) fn numbers(&self, field: &str) -> Option<Vec<f64>> {
        columns::numbers_of(&self.table.column(field).ok()?)
    }

    /// The smallest and the largest of the field's numbers.
    pub(super) fn extent(&self, field: &str) -> Option<[f64; 2]> {
        extent(self.numbers(field)?)
    }

    /// The group each row belongs to; `None` for a field of dates, which have no literal in
    /// the expression language.
    pub(super) fn groups(&self, field: &str) -> Option<Vec<Option<Group>>> {
        let column = self.table.column(field).ok()?;
        let labels = columns::texts_of(&column)?;
        let data_type = column.data_type();
        if data_type.is_temporal() {
            return None;
        }
        let bare = data_type.is_numeric() || *data_type == arrow_schema::DataType::Boolean;
        Some(
            labels
                .into_iter()
                .map(|label| {
                    label.map(|label| Group {
                        literal: if bare { label.clone() } else { quoted(&label) },
                        label,
                    })
                })
                .collect(),
        )
    }
}

/// The smallest and the largest finite value.
pub(super) fn extent(values: impl IntoIterator<Item = f64>) -> Option<[f64; 2]> {
    values
        .into_iter()
        .filter(|v| v.is_finite())
        .fold(None, |extent, v| {
            Some(extent.map_or([v, v], |[low, high]: [f64; 2]| [low.min(v), high.max(v)]))
        })
}

/// Text as a string literal of the expression language.
pub(super) fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A field in the expression language, whatever its name.
pub(super) fn col(field: &str) -> String {
    format!("col({})", quoted(field))
}
