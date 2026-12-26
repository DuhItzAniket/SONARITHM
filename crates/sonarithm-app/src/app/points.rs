// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The correction view's points (C02-T11; ADR-0017 "Chart points and edits").
//!
//! A dataset read from a chart keeps a snapshot of its points after corrections: each
//! point's stable ID (RFC-0005 §4), table row, value, provenance and confidence, and whether
//! it lies in its series' lowest-confidence stretch. `chart_points` sends it in pages, with
//! each point's pixel on a raster chart's image through the calibration (fitted once per
//! page) and the image itself, encoded once per dataset. `chart_point_edit` checks the value
//! the user saw (`was`), writes one RFC-0005 edit with its guard, `before` and a new edit ID
//! that is never reused in the session, and applies it through `corrections_apply`: the one
//! write path, undoable as one edit.

use sonarithm::XValue;
use sonarithm_core::ProvenanceClass;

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

/// The row in `to` of the point on row `row` of `from`, by its stable ID (F-246). Two series
/// of one name give the same IDs, so an ID is matched by which of its uses it is.
pub(super) fn same_point(from: &[PointInfo], to: &[PointInfo], row: usize) -> Option<usize> {
    let id = &from.get(row)?.id;
    let nth = from.iter().take(row).filter(|p| p.id == *id).count();
    to.iter()
        .enumerate()
        .filter(|(_, p)| p.id == *id)
        .nth(nth)
        .map(|(at, _)| at)
}

/// Where the cursor on row `row` of `from` goes once the points are `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Follow {
    /// The point is still there, on this row.
    Same(usize),
    /// It is gone: the next point in the table that is still there, else the previous one.
    Neighbour(usize),
    /// It is gone, and so is every other point.
    Nothing,
}

/// Follows the point on row `row` of `from` into `to` (ADR-0017 "Cursor"); `None` when no
/// point was on that row.
pub(super) fn follow(from: &[PointInfo], to: &[PointInfo], row: usize) -> Option<Follow> {
    from.get(row)?;
    if let Some(at) = same_point(from, to, row) {
        return Some(Follow::Same(at));
    }
    let neighbour = (row + 1..from.len())
        .chain((0..row).rev())
        .find_map(|other| same_point(from, to, other));
    Some(neighbour.map_or(Follow::Nothing, Follow::Neighbour))
}

/// A point's x as a number to order by, as AUDAXIS orders a series (`nav/tree.rs`): numbers
/// and times by value; categories keep the table order (`None`).
fn x_order(x: &XValue) -> Option<f64> {
    match x {
        XValue::Number(n) => Some(*n),
        #[expect(
            clippy::cast_precision_loss,
            reason = "milliseconds fit f64's mantissa"
        )]
        XValue::Time(ms) => Some(*ms as f64),
        XValue::Category(_) => None,
    }
}

/// The points of `data` in table order (series by series, each in its order), with their
/// stable IDs and provenance as the table holds them (03 §4).
///
/// The lowest-confidence stretch is the one announcements name (C02-T09): each series'
/// estimates that have a confidence, ordered as AUDAXIS orders the series (by x when x is a
/// number or a time, a scatter's markers being in no order; else in table order), through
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
                .map(sonarithm_core::Confidence::get);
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
        // In the series' spoken order: by x when every rated x is a number or a time.
        let xs: Option<Vec<f64>> = rated
            .iter()
            .map(|(at, _)| out.get(*at).and_then(|p| x_order(&p.x)))
            .collect();
        if let Some(xs) = xs {
            let mut order: Vec<usize> = (0..rated.len()).collect();
            order.sort_by(|&a, &b| xs[a].total_cmp(&xs[b]));
            rated = order.into_iter().map(|i| rated[i]).collect();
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

/// Refuses an edit made on a value the point no longer has (`SNR-APP-098`): the view that
/// showed `was` is stale.
fn check_was(info: &PointInfo, was: Option<f64>) -> Result<(), IpcError> {
    let same = match (info.y, was) {
        (Some(now), Some(was)) => now.to_bits() == was.to_bits(),
        (None, None) => true,
        _ => false,
    };
    if same {
        Ok(())
    } else {
        Err(IpcError::new(
            &codes::POINT_CHANGED,
            format!(
                "Point `{}` has changed since it was shown; ask for its points again.",
                info.id
            ),
        ))
    }
}

/// An RFC-0005 edit's `was` guard and `before` history from the point's current value.
fn edit_guard(info: &PointInfo) -> (serde_json::Value, serde_json::Value) {
    let mut was = serde_json::Map::new();
    if let Some(y) = info.y {
        was.insert("y".to_owned(), serde_json::json!(y));
    } else {
        was.insert(
            "x".to_owned(),
            serde_json::to_value(x_text(&info.x)).unwrap_or_default(),
        );
    }
    let mut before = serde_json::json!({ "class": class_name(info.class) });
    if let Some(c) = info.confidence {
        before["confidence"] = serde_json::json!(c);
    }
    (serde_json::Value::Object(was), before)
}

fn unknown_point(point: &str) -> IpcError {
    IpcError::new(
        &codes::UNKNOWN_POINT,
        format!("The dataset has no point `{point}`; ask for its points again."),
    )
}

/// The RFC-0005 `series` and `point` of a stable ID: `<series>#<index>` for an extracted
/// point (the series it was extracted in, its index there), or `+e<n>` for an added one,
/// whose series is the one it is in now. Anything else is no point.
fn point_ref(info: &PointInfo) -> Option<(String, serde_json::Value)> {
    if let Some(number) = info.id.strip_prefix("+e") {
        return (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
            .then(|| (info.series.clone(), serde_json::json!(info.id)));
    }
    let (series, index) = info.id.rsplit_once('#')?;
    if index.is_empty() || !index.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let index: u64 = index.parse().ok()?;
    Some((series.to_owned(), serde_json::json!(index)))
}

/// The number of an edit ID `e<n>`.
fn edit_number(id: &str) -> Option<u64> {
    id.strip_prefix('e').and_then(|n| n.parse().ok())
}

#[cfg(test)]
pub(super) static ENCODES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A raster chart's image as the overlay shows it: under the raster rules (at most 20 MiB,
/// the media type from the bytes' signature); `None` for any other chart.
fn encode_image(bytes: &[u8]) -> Option<ChartImageInfo> {
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > super::raster::MAX_IMAGE_BYTES {
        return None;
    }
    let info = sonarithm::raster::inspect(bytes, &sonarithm::Budgets::DEFAULT).ok()?;
    #[cfg(test)]
    ENCODES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Some(ChartImageInfo {
        image: format!("data:{};base64,{}", info.mime, super::raster::base64(bytes)),
        width_px: info.width,
        height_px: info.height,
    })
}

impl App {
    /// `chart_points` and `chart_point_edit` (ADR-0017 "Chart points and edits").
    pub(super) fn points_request(
        &mut self,
        request: crate::ipc::Request,
    ) -> Result<Reply, IpcError> {
        use crate::ipc::Request;
        match request {
            Request::ChartPoints {
                dataset,
                offset,
                limit,
                image,
            } => self.chart_points(&dataset, offset, limit, image),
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
        with_image: bool,
    ) -> Result<Reply, IpcError> {
        let (_, _, chart) = self.chart_open(dataset)?;
        let total = u32::try_from(chart.points.len()).unwrap_or(u32::MAX);
        let limit = limit.unwrap_or(DEFAULT_PAGE).min(MAX_PAGE);
        // The calibration is fitted once for the page, not once per point.
        let map = chart
            .file
            .calibration
            .as_ref()
            .and_then(sonarithm::raster::PixelMap::new);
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
                at: map
                    .as_ref()
                    .zip(p.y)
                    .and_then(|(map, y)| map.pixel_of(&p.x, y)),
            })
            .collect();
        // The image goes with the first page, when asked for; it is encoded once for the
        // dataset and kept, since the chart's bytes never change while it is open.
        let image = (offset == 0 && with_image)
            .then_some(chart.bytes.as_ref())
            .flatten()
            .and_then(|bytes| chart.image.get_or_init(|| encode_image(bytes)).clone());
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
        let (number, _, chart) = self.chart_open(dataset)?;
        // A reopened project's corrections are read-only, as `corrections_apply` says.
        if chart.bytes.is_none() {
            return Err(IpcError::new(
                &codes::CORRECTIONS_READ_ONLY,
                "Open the chart file again to correct it.",
            ));
        }
        // The next edit ID: past every ID this session gave out, so an edit undone and
        // then another made never share one (nor an added point its `+e<n>`).
        let next = chart
            .file
            .edits
            .iter()
            .filter_map(|e| edit_number(e.id()))
            .max()
            .unwrap_or(0)
            .max(chart.next_edit.saturating_sub(1))
            + 1;
        let id = format!("e{next}");
        let find = |point: &str| {
            chart
                .points
                .iter()
                .find(|p| p.id == point)
                .ok_or_else(|| unknown_point(point))
        };
        let (value, name) = match edit {
            PointEdit::Move { point, was, y } => {
                let info = find(point)?;
                check_was(info, *was)?;
                let (series, index) = point_ref(info).ok_or_else(|| unknown_point(point))?;
                let (was, before) = edit_guard(info);
                (
                    serde_json::json!({ "op": "move", "id": id, "series": series, "point": index,
                        "was": was, "to": { "y": y }, "before": before }),
                    format!("Move {point} to {y}"),
                )
            }
            PointEdit::Delete { point, was } => {
                let info = find(point)?;
                check_was(info, *was)?;
                let (series, index) = point_ref(info).ok_or_else(|| unknown_point(point))?;
                let (was, before) = edit_guard(info);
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
        .map_err(|err| {
            IpcError::new(
                &codes::BAD_REQUEST,
                format!("The edit is not valid: {err}."),
            )
        })?;
        let reply = self.corrections_apply(dataset, &patch, Some(label.unwrap_or(name)))?;
        if let Some(chart) = self
            .datasets
            .get_mut(&number)
            .and_then(|open| open.chart.as_mut())
        {
            chart.next_edit = next + 1;
        }
        Ok(reply)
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
        let lowest: Vec<&str> = points
            .iter()
            .filter(|p| p.lowest)
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(lowest, ["rain#3", "rain#4", "rain#5"]);
        assert_eq!(points[0].class, ProvenanceClass::UserEdited);
        assert_eq!(points[0].confidence, None);
        assert_eq!(points[10].id, "snow#0");
    }

    /// The #517 review of C02-T11: the tab's stretch is the one the facade's description
    /// names, on a scatter whose markers are in no order. Both read the series by x.
    #[test]
    fn c02_t11_the_stretch_agrees_with_the_spoken_one_on_an_unsorted_scatter() {
        // x out of order; the dip in confidence is at x = 8, 9, 10, spread over the rows.
        let xs = [
            5.0, 19.0, 9.0, 0.0, 14.0, 8.0, 2.0, 17.0, 10.0, 12.0, 1.0, 3.0, 15.0, 4.0, 6.0, 7.0,
            11.0, 13.0, 16.0, 18.0,
        ];
        let confidence = |x: f64| if (8.0..=10.0).contains(&x) { 0.3 } else { 0.9 };
        let mut series = sonarithm::Series::exact(
            "markers",
            xs.iter().map(|&x| sonarithm::Point::xy(x, x)).collect(),
        );
        series.provenance = Provenance {
            class: ProvenanceClass::CvEstimate,
            confidence: Confidence::new(0.9),
        };
        series.confidences = xs
            .iter()
            .map(|&x| Confidence::new(confidence(x)).unwrap_or(Confidence::CERTAIN))
            .collect();
        let data = ChartData {
            series: vec![series],
            ..ChartData::default()
        };
        let marked: Vec<f64> = point_list(&data)
            .iter()
            .filter(|p| p.lowest)
            .filter_map(|p| x_order(&p.x))
            .collect();
        let mut marked_sorted = marked.clone();
        marked_sorted.sort_by(f64::total_cmp);
        assert_eq!(marked_sorted, [8.0, 9.0, 10.0]);
        // The facade's description over the same rows, in the same table order.
        let values: Vec<serde_json::Value> = xs
            .iter()
            .map(|&x| {
                serde_json::json!({ "x": x, "y": x, "__snr_prov": "cv_estimate",
                    "__snr_conf": confidence(x) })
            })
            .collect();
        let spec = serde_json::json!({
            "specVersion": "0.2",
            "data": { "source": { "kind": "inline", "values": values } },
            "substrate": { "time": { "field": "x" } },
            "tracks": [{ "id": "y", "mark": "tone", "channels": { "pitch": { "field": "y" } } }]
        });
        let spec = sonarithm::Spec::from_json_str(spec.to_string()).unwrap();
        let description = sonarithm::Sonarithm::new()
            .compile(&spec)
            .unwrap()
            .describe();
        // The spoken stretch's middle is x = 9, which is table row 2.
        let row = xs.iter().position(|&x| (x - 9.0).abs() < 1e-9).unwrap();
        assert!(
            description
                .l2
                .iter()
                .any(|line| line.contains(&format!("(row {row})"))),
            "{description}"
        );
    }

    /// A point with the stable ID `id`.
    fn info(id: &str) -> PointInfo {
        PointInfo {
            id: id.to_owned(),
            series: "rain".to_owned(),
            x: XValue::Number(1.0),
            y: Some(1.0),
            class: ProvenanceClass::CvEstimate,
            confidence: None,
            lowest: false,
        }
    }

    /// F-246: the cursor follows its point by ID; a point that is gone gives way to the next
    /// one in the table, else to the previous one, else to nothing.
    #[test]
    fn f246_the_cursor_follows_its_point_then_a_neighbour_then_nothing() {
        let points = |ids: &[&str]| -> Vec<PointInfo> { ids.iter().map(|id| info(id)).collect() };
        let all = points(&["a#0", "a#1", "a#2", "a#3"]);
        // Rows numbered anew above it, and back again.
        let fewer = points(&["a#1", "a#2", "a#3"]);
        assert_eq!(follow(&all, &fewer, 2), Some(Follow::Same(1)));
        assert_eq!(follow(&fewer, &all, 1), Some(Follow::Same(2)));
        // Gone: the next, which now has its row number; the previous for the last one.
        assert_eq!(follow(&all, &fewer, 0), Some(Follow::Neighbour(0)));
        let no_last = points(&["a#0", "a#1", "a#2"]);
        assert_eq!(follow(&all, &no_last, 3), Some(Follow::Neighbour(2)));
        // Neighbours gone with it are passed over.
        let one = points(&["a#0"]);
        assert_eq!(follow(&all, &one, 1), Some(Follow::Neighbour(0)));
        assert_eq!(follow(&all, &[], 1), Some(Follow::Nothing));
        assert_eq!(follow(&all, &all, 9), None, "no point was there");
        // Two series of one name: the second "a#0" is not the first.
        let twins = points(&["a#0", "a#1", "a#0", "a#1"]);
        let twins_less = points(&["a#0", "a#0", "a#1"]);
        assert_eq!(follow(&twins, &twins_less, 2), Some(Follow::Same(1)));
    }

    /// The #517 review of C02-T11: IDs that are not a stable ID name no point.
    #[test]
    fn c02_t11_only_stable_ids_name_points() {
        assert!(point_ref(&info("rain#4")).is_some());
        assert!(point_ref(&info("+e12")).is_some());
        for bad in ["+e", "+x3", "+e3a", "rain#", "rain#-1", "rain#4x"] {
            assert_eq!(point_ref(&info(bad)), None, "{bad}");
        }
    }

    /// The #517 review of C02-T11: the image is encoded once per open chart. A second page,
    /// a reload of the first and a request without the image encode nothing again.
    #[test]
    fn c02_t11_the_image_is_encoded_once() {
        use std::sync::Arc;
        use std::sync::atomic::Ordering;

        let dir = crate::testing::TempDir::new("points-image-once");
        let config =
            crate::AppConfig::new(dir.path().join("config")).with_audio(crate::AudioOutput::null());
        let mut app = App::new(config, Arc::new(crate::NullSink)).unwrap();
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let image = dir.path().join("rain.png");
        std::fs::copy(
            manifest.join("../engines/sonarithm-plotsona/tests/corpus/raster/d3-line@1x.png"),
            &image,
        )
        .unwrap();
        let text = std::fs::read_to_string(
            manifest.join("tests/fixtures/raster/d3-line@1x.calibration.json"),
        )
        .unwrap();
        let spec: serde_json::Value = serde_json::from_str(&text).unwrap();
        let calibration = serde_json::json!({ "x": spec["axes"]["x"], "y": spec["axes"]["y"] });
        let mut send =
            |request: serde_json::Value| app.dispatch_json(&request.to_string()).unwrap();
        let id =
            send(serde_json::json!({ "command": "chart_raster_open", "args": { "path": image } }))
                ["id"]
                .clone();
        send(serde_json::json!({ "command": "chart_calibration_apply",
            "args": { "id": id, "calibration": calibration } }));
        let before = ENCODES.load(Ordering::Relaxed);
        let first = send(serde_json::json!({ "command": "chart_points",
            "args": { "dataset": "d1", "limit": 5 } }));
        assert!(first["image"]["image"].is_string());
        send(serde_json::json!({ "command": "chart_points",
            "args": { "dataset": "d1", "offset": 5, "limit": 5 } }));
        let again = send(serde_json::json!({ "command": "chart_points",
            "args": { "dataset": "d1", "limit": 5 } }));
        assert_eq!(again["image"], first["image"]);
        let without = send(serde_json::json!({ "command": "chart_points",
            "args": { "dataset": "d1", "limit": 5, "image": false } }));
        assert_eq!(without["image"], serde_json::Value::Null);
        assert_eq!(ENCODES.load(Ordering::Relaxed) - before, 1, "encoded once");
    }
}
