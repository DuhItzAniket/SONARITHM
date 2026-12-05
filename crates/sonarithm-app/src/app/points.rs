// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The correction view's points (C02-T11; ADR-0017 "Chart points and edits").
//!
//! A dataset read from a chart keeps a snapshot of its points after corrections: each
//! point's stable ID (RFC-0005 §4), table row, value, provenance and confidence, and whether
//! it lies in its series' lowest-confidence stretch. `chart_points` sends it in pages, with
//! each point's pixel on a raster chart's image through the calibration. `chart_point_edit`
//! writes one RFC-0005 edit, its `was` guard and `before` taken from the snapshot, and
//! applies it through `corrections_apply`: the one write path, undoable as one edit.

use sonarithm::XValue;
use sonarithm_core::ProvenanceClass;
use sonarithm_spec::v02::Calibration;

use super::App;
use crate::codes;
use crate::ipc::{
    AnchorText, ChartImageInfo, ChartPointInfo, ChartPointsPage, IpcError, PointEdit, Reply,
};
use crate::patch::PatchOp;

/// The most points one `chart_points` page holds.
pub(super) const MAX_PAGE: u32 = 2_000;
/// The points a page holds when the request names no limit.
const DEFAULT_PAGE: u32 = 500;

/// One point of a chart dataset after its corrections.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PointInfo {
    id: String,
    series: String,
    x: XValue,
    y: Option<f64>,
    class: ProvenanceClass,
    confidence: Option<f32>,
    lowest: bool,
}

/// The points of `data` in table order (series by series, each in its order), with their
/// stable IDs and provenance as the table holds them (03 §4).
///
/// The lowest-confidence stretch is the one announcements name (C02-T09): each series'
/// estimates that have a confidence, in order, through
/// [`sonarithm_core::lowest_confidence_stretch`], as AUDAXIS's estimate summary and the
/// facade's descriptions compute it. A relative rule on purpose: no absolute cut-off is
/// justified while confidence is uncalibrated (OD-07).
pub(super) fn point_list(data: &sonarithm::ChartData) -> Vec<PointInfo> {
    let mut out = Vec::with_capacity(data.points());
    for series in &data.series {
        let start = out.len();
        let mut rated: Vec<(usize, f32)> = Vec::new();
        for (index, point) in series.points.iter().enumerate() {
            let mut class = series.provenance.class;
            let mut confidence = series
                .confidences
                .get(index)
                .copied()
                .or(series.provenance.confidence)
                .map(|c| c.get());
            if series.user_edited.binary_search(&index).is_ok() {
                class = ProvenanceClass::UserEdited;
                confidence = None;
            }
            if !class.states_plainly()
                && let Some(c) = confidence
            {
                rated.push((start + index, c));
            }
            out.push(PointInfo {
                id: series.point_id(index),
                series: series.name.clone(),
                x: point.x.clone(),
                y: point.y,
                class,
                confidence,
                lowest: false,
            });
        }
        let confidences: Vec<f32> = rated.iter().map(|(_, c)| *c).collect();
        if let Some(stretch) = sonarithm_core::lowest_confidence_stretch(&confidences) {
            for (at, _) in rated.get(stretch.start..stretch.end).unwrap_or_default() {
                if let Some(point) = out.get_mut(*at) {
                    point.lowest = true;
                }
            }
        }
    }
    out
}

/// A point's x as the protocol sends it: a number, or a label or date as text.
fn x_text(x: &XValue) -> AnchorText {
    match x {
        XValue::Number(n) => AnchorText::Number(*n),
        XValue::Time(ms) => AnchorText::Text(sonarithm::raster::iso_from_ms(*ms)),
        XValue::Category(label) => AnchorText::Text(label.clone()),
    }
}

/// The class's name as the table and the correction file write it.
fn class_name(class: ProvenanceClass) -> String {
    serde_json::to_value(class)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn unknown_point(point: &str) -> IpcError {
    IpcError::new(
        &codes::UNKNOWN_POINT,
        format!("The dataset has no point `{point}`; ask for its points again."),
    )
}

/// The RFC-0005 `series` and `point` of a stable ID: `<series>#<index>` for an extracted
/// point (the series it was extracted in, its index there), or `+e<n>` for an added one,
/// whose series is the one it is in now.
fn point_ref(info: &PointInfo) -> Option<(String, serde_json::Value)> {
    if info.id.starts_with('+') {
        return Some((info.series.clone(), serde_json::json!(info.id)));
    }
    let (series, index) = info.id.rsplit_once('#')?;
    let index: u64 = index.parse().ok()?;
    Some((series.to_owned(), serde_json::json!(index)))
}

impl App {
    /// `chart_points` and `chart_point_edit` (ADR-0017 "Chart points and edits").
    pub(super) fn points_request(&mut self, request: crate::ipc::Request) -> Result<Reply, IpcError> {
        use crate::ipc::Request;
        match request {
            Request::ChartPoints {
                dataset,
                offset,
                limit,
            } => self.chart_points(&dataset, offset, limit),
            Request::ChartPointEdit {
                dataset,
                edit,
                label,
            } => self.edit(|app| app.chart_point_edit(&dataset, &edit, label)),
            _ => Err(IpcError::new(
                &codes::BAD_REQUEST,
                "This command is not a chart points command.",
            )),
        }
    }

    fn chart_points(
        &self,
        dataset: &str,
        offset: u32,
        limit: Option<u32>,
    ) -> Result<Reply, IpcError> {
        let (_, _, chart) = self.chart_open(dataset)?;
        let total = u32::try_from(chart.points.len()).unwrap_or(u32::MAX);
        let limit = limit.unwrap_or(DEFAULT_PAGE).min(MAX_PAGE);
        let calibration: Option<&Calibration> = chart.file.calibration.as_ref();
        let first = usize::try_from(offset).unwrap_or(usize::MAX);
        let points = chart
            .points
            .iter()
            .enumerate()
            .skip(first)
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .map(|(row, p)| ChartPointInfo {
                id: p.id.clone(),
                row: u32::try_from(row).unwrap_or(u32::MAX),
                series: p.series.clone(),
                x: x_text(&p.x),
                y: p.y,
                provenance: class_name(p.class),
                confidence: p.confidence,
                lowest: p.lowest,
                at: calibration
                    .zip(p.y)
                    .and_then(|(c, y)| sonarithm::raster::pixel_of(c, &p.x, y)),
            })
            .collect();
        // The image goes with the first page only, under the raster rules (20 MiB, the
        // media type from the bytes' signature); a vector chart has none.
        let image = (offset == 0)
            .then(|| chart.bytes.as_ref())
            .flatten()
            .filter(|bytes| {
                u64::try_from(bytes.len()).unwrap_or(u64::MAX) <= super::raster::MAX_IMAGE_BYTES
            })
            .and_then(|bytes| {
                let info =
                    sonarithm::raster::inspect(bytes, &sonarithm::Budgets::DEFAULT).ok()?;
                Some(ChartImageInfo {
                    image: format!(
                        "data:{};base64,{}",
                        info.mime,
                        super::raster::base64(bytes)
                    ),
                    width_px: info.width,
                    height_px: info.height,
                })
            });
        Ok(Reply::ChartPoints(ChartPointsPage {
            dataset: dataset.to_owned(),
            total,
            offset,
            points,
            image,
            editable: chart.bytes.is_some(),
        }))
    }

    /// Writes `edit` as an RFC-0005 edit on dataset `dataset`'s correction document and
    /// applies it through [`App::corrections_apply`].
    fn chart_point_edit(
        &mut self,
        dataset: &str,
        edit: &PointEdit,
        label: Option<String>,
    ) -> Result<Reply, IpcError> {
        let (_, _, chart) = self.chart_open(dataset)?;
        // A reopened project's corrections are read-only, as `corrections_apply` says.
        if chart.bytes.is_none() {
            return Err(IpcError::new(
                &codes::CORRECTIONS_READ_ONLY,
                "Open the chart file again to correct it.",
            ));
        }
        // The next edit ID: one past the highest `e<n>` the document holds (never reused).
        let next = chart
            .file
            .edits
            .iter()
            .filter_map(|e| e.id().strip_prefix('e').and_then(|n| n.parse::<u64>().ok()))
            .max()
            .unwrap_or(0)
            + 1;
        let id = format!("e{next}");
        let find = |point: &str| {
            chart
                .points
                .iter()
                .find(|p| p.id == point)
                .ok_or_else(|| unknown_point(point))
        };
        let guard = |info: &PointInfo| {
            let mut was = serde_json::Map::new();
            if let Some(y) = info.y {
                was.insert("y".to_owned(), serde_json::json!(y));
            } else {
                was.insert("x".to_owned(), serde_json::to_value(x_text(&info.x)).unwrap_or_default());
            }
            let mut before = serde_json::json!({ "class": class_name(info.class) });
            if let Some(c) = info.confidence {
                before["confidence"] = serde_json::json!(c);
            }
            (serde_json::Value::Object(was), before)
        };
        let (value, name) = match edit {
            PointEdit::Move { point, y } => {
                let info = find(point)?;
                let (series, index) = point_ref(info).ok_or_else(|| unknown_point(point))?;
                let (was, before) = guard(info);
                (
                    serde_json::json!({ "op": "move", "id": id, "series": series, "point": index,
                        "was": was, "to": { "y": y }, "before": before }),
                    format!("Move {point} to {y}"),
                )
            }
            PointEdit::Delete { point } => {
                let info = find(point)?;
                let (series, index) = point_ref(info).ok_or_else(|| unknown_point(point))?;
                let (was, before) = guard(info);
                (
                    serde_json::json!({ "op": "delete", "id": id, "series": series, "point": index,
                        "was": was, "before": before }),
                    format!("Delete {point}"),
                )
            }
            PointEdit::Add { series, x, y } => (
                serde_json::json!({ "op": "add", "id": id, "series": series,
                    "to": { "x": x, "y": y } }),
                format!("Add a point to {series}"),
            ),
        };
        let patch: Vec<PatchOp> = serde_json::from_value(serde_json::json!([
            { "op": "add", "path": "/edits/-", "value": value }
        ]))
        .map_err(|err| IpcError::new(&codes::BAD_REQUEST, format!("The edit is not valid: {err}.")))?;
        self.corrections_apply(dataset, &patch, Some(label.unwrap_or(name)))
    }
}

#[cfg(test)]
mod tests {
    use sonarithm::ChartData;
    use sonarithm_core::{Confidence, Provenance};

    use super::*;

    /// A series of `confidences.len()` estimated category points.
    fn estimated(name: &str, confidences: &[f32]) -> sonarithm::Series {
        let points = confidences
            .iter()
            .enumerate()
            .map(|(i, _)| sonarithm::Point::category(format!("c{i}"), Some(1.0)))
            .collect();
        let mut series = sonarithm::Series::exact(name, points);
        series.provenance = Provenance {
            class: ProvenanceClass::CvEstimate,
            confidence: Confidence::new(0.9),
        };
        series.confidences = confidences
            .iter()
            .map(|c| Confidence::new(*c).unwrap_or(Confidence::CERTAIN))
            .collect();
        series
    }

    /// C02-T11: the stretch marked is the one announcements name, per series, from the
    /// shared core rule; an even series names none, and an edited point is not an estimate.
    #[test]
    fn c02_t11_the_lowest_confidence_stretch_is_the_announced_one() {
        let mut dip = estimated("rain", &[0.9, 0.9, 0.9, 0.3, 0.2, 0.3, 0.9, 0.9, 0.9, 0.9]);
        dip.user_edited = vec![0];
        let even = estimated("snow", &[0.8, 0.8, 0.8, 0.8]);
        let data = ChartData {
            series: vec![dip, even],
            ..ChartData::default()
        };
        let points = point_list(&data);
        let lowest: Vec<&str> = points.iter().filter(|p| p.lowest).map(|p| p.id.as_str()).collect();
        assert_eq!(lowest, ["rain#3", "rain#4", "rain#5"]);
        assert_eq!(points[0].class, ProvenanceClass::UserEdited);
        assert_eq!(points[0].confidence, None);
        assert_eq!(points[10].id, "snow#0");
    }
}
