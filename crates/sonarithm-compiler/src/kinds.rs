// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What the values of each series are (C05-T06): whether they are categories or a
//! continuum, and whether they add up. The app core and the CLI both ask statistics of a
//! compiled Score, and both read the answer here, so a mode or a sum means the same in each.

use std::collections::BTreeMap;

use sonarithm_core::ids::TrackId;
use sonarithm_core::nav::{NavKind, NavTree};
use sonarithm_core::query::{Measure, ValueKind};
use sonarithm_spec::Spec;

use crate::pipeline::CompilerData;

/// The kind of every series' values, by track, in the table its points come from.
pub(crate) fn of_series<D: CompilerData>(
    spec: &Spec,
    tree: &NavTree,
    data: &D,
) -> BTreeMap<TrackId, ValueKind> {
    tree.series()
        .filter_map(|id| {
            let NavKind::Series(series) = &tree.node(id)?.kind else {
                return None;
            };
            let table = tree
                .points(id)
                .first()
                .and_then(|&point| match &tree.node(point)?.kind {
                    NavKind::Point(point) => Some(point.row.table),
                    _ => None,
                });
            let mut kind = series
                .field
                .as_deref()
                .and_then(|field| {
                    let declared = spec.data.fields.get(field).and_then(|f| f.field_type);
                    data.value_kind(table, field, declared)
                })
                .unwrap_or_default();
            if kind.measure == Measure::Amount
                && interval_unit(series.unit.as_deref(), series.ucum.as_deref())
            {
                kind.measure = Measure::Interval;
            }
            Some((series.track.clone(), kind))
        })
        .collect()
}

/// Whether a unit is a temperature on an interval scale (°C, °F), whose zero is arbitrary,
/// so a sum of its values means nothing. Kelvin is a ratio scale and adds up.
fn interval_unit(unit: Option<&str>, ucum: Option<&str>) -> bool {
    matches!(ucum, Some("Cel" | "[degF]"))
        || unit.is_some_and(|u| matches!(u.trim(), "°C" | "℃" | "degC" | "°F" | "℉" | "degF"))
}

#[cfg(test)]
mod tests {
    use super::interval_unit;

    /// C05-T06 review: Celsius and Fahrenheit are interval scales, whose sums mean nothing;
    /// Kelvin and other units add up.
    #[test]
    fn temperatures_in_celsius_and_fahrenheit_are_interval_scales() {
        assert!(interval_unit(Some("°C"), None));
        assert!(interval_unit(None, Some("[degF]")));
        assert!(interval_unit(Some("whatever"), Some("Cel")));
        assert!(!interval_unit(Some("K"), Some("K")));
        assert!(!interval_unit(Some("mm"), None));
        assert!(!interval_unit(None, None));
    }
}
