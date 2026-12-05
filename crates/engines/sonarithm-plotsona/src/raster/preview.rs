// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A raster chart before it is read (C02-T10; ADR-0017 "Raster calibration"): what the
//! calibration dialog needs to show the image and check anchors as the user enters them.
//!
//! [`inspect`] decodes the image under the budgets, as an extraction would, so a hostile
//! file fails here first, and finds the axis lines and plot area (C02-T02). [`check`] fits
//! each axis that has at least two anchors with C01-T04's core and runs the 10 §3.1 checks
//! on it, without reading any data. The values at a pixel come from the same fit, so the
//! dialog's readout and the extraction agree, and every date and label is read here, never
//! by the UI. [`check`] can also give each fitted axis's value at every pixel column or row,
//! so the dialog says a crosshair step's value in the same moment as its pixel. [`anchor_area`]
//! and [`anchors_outside`] let the dialog choose the area to read (#516).

use sonarithm_core::Diagnostic;
use sonarithm_spec::v02::{AxisKind, Calibration as SpecCalibration, CalibrationAxis};

use crate::model::XValue;

use super::{Axes, PixelRect, Raster, RasterCalibration, decode, estimate, find_axes};
use crate::budget::{Budgets, Work};
pub use crate::calibrate::ticks::iso_from_ms;
use crate::codes;
use crate::detect::{Container, sniff};

/// An image a chart can be read from: its format, size and the plot area its axis lines
/// bound.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct RasterInfo {
    /// The media type of the bytes, from their signature: `image/png` or `image/jpeg`.
    pub mime: &'static str,
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// The plot area between the axis lines, when both are found.
    pub plot: Option<PixelRect>,
}

/// Decodes `bytes` under `budgets` and finds its axes.
///
/// # Errors
///
/// `SNR-ENG-300` for bytes no chart format starts with, `SNR-ENG-327` for another chart
/// format (an SVG) or an image that cannot be decoded,
/// `SNR-ENG-306` over the pixel budget, `SNR-ENG-305` over the work budget, and the input
/// size limit's code over `budgets.max_bytes`.
pub fn inspect(bytes: &[u8], budgets: &Budgets) -> Result<RasterInfo, Box<Diagnostic>> {
    inspect_image(bytes, budgets).map(|(info, _)| info)
}

/// As [`inspect`], with the decoded image too, for checks that look at its pixels
/// ([`series_past`]).
///
/// # Errors
///
/// As [`inspect`].
pub fn inspect_image(
    bytes: &[u8],
    budgets: &Budgets,
) -> Result<(RasterInfo, Raster), Box<Diagnostic>> {
    let mut work = Work::new(budgets.max_work);
    let container = sniff(bytes, budgets, &mut work)?.container;
    let (format, mime) = match container {
        Container::Png => (image::ImageFormat::Png, "image/png"),
        Container::Jpeg => (image::ImageFormat::Jpeg, "image/jpeg"),
        _ => {
            return Err(Box::new(Diagnostic::new(
                &codes::RASTER_UNREADABLE,
                "The file is not a PNG or JPEG image.",
            )));
        }
    };
    let raster = decode(bytes, format, budgets, &mut work)?;
    let Axes { plot, .. } = find_axes(&raster, &mut work)?;
    let info = RasterInfo {
        mime,
        width: raster.width(),
        height: raster.height(),
        plot,
    };
    Ok((info, raster))
}

/// How well one axis's anchors fit.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct AxisFit {
    /// The anchors fitted.
    pub anchors: usize,
    /// The root-mean-square distance of the anchors from the fit, as a share of their span.
    pub residual: f64,
    /// The confidence values read through the axis get, from the residual.
    pub confidence: f64,
}

/// A value read at a pixel: a number, or the text of a date or category.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ReadValue {
    /// A linear or logarithmic axis's value.
    Number(f64),
    /// A date axis's value (ISO 8601) or a category axis's label.
    Text(String),
}

/// A calibration being entered, checked.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct CalibrationCheck {
    /// The x axis's fit, once it has two anchors that fit.
    pub x: Option<AxisFit>,
    /// The y axis's fit.
    pub y: Option<AxisFit>,
    /// Why an axis with two anchors or more does not fit (`SNR-ENG-320` to `322`), and the
    /// warnings of one that does (`SNR-ENG-323`, `325`), x first.
    pub diagnostics: Vec<Diagnostic>,
    /// The values at the pixel asked about, x then y, each once its axis fits.
    pub value_at: [Option<ReadValue>; 2],
    /// Each fitted axis's value at every pixel column (x) or row (y), at the pixel's centre,
    /// when the image's size was given and is at most [`MAX_VALUES`] along the axis.
    pub values: [Option<Vec<ReadValue>>; 2],
}

/// The most pixels along an axis for which [`check`] gives every value: beyond it the reply
/// would be large, and the dialog reads one value at a time instead.
pub const MAX_VALUES: u32 = 10_000;

/// Checks `calibration` as it stands. An axis with fewer than two anchors is not checked,
/// so it adds no diagnostic; `at` is a pixel position (a pixel's centre is `i + 0.5`).
/// With the image's `size` (width, height), each fitted axis also gets its value at every
/// pixel along it, up to [`MAX_VALUES`].
#[must_use]
pub fn check(
    calibration: &SpecCalibration,
    at: Option<[f64; 2]>,
    size: Option<[u32; 2]>,
) -> CalibrationCheck {
    let mut out = CalibrationCheck::default();
    for (index, axis) in [&calibration.axes.x, &calibration.axes.y]
        .into_iter()
        .enumerate()
    {
        if axis.anchors.len() < 2 {
            continue;
        }
        let name = if index == 0 { "x" } else { "y" };
        let mut warnings = Vec::new();
        match super::axis(axis, name, index, &mut warnings) {
            Ok((fit, labels)) => {
                let summary = AxisFit {
                    anchors: fit.anchors(),
                    residual: fit.residual(),
                    confidence: f64::from(fit.confidence().get()),
                };
                if index == 0 {
                    out.x = Some(summary);
                } else {
                    out.y = Some(summary);
                }
                out.diagnostics.extend(warnings);
                if let Some(position) = at.and_then(|at| at.get(index).copied()) {
                    out.value_at[index] = Some(read(axis, &fit, labels.as_deref(), position));
                }
                if let Some(along) = size
                    .and_then(|size| size.get(index).copied())
                    .filter(|&along| along <= MAX_VALUES)
                {
                    out.values[index] = Some(
                        (0..along)
                            .map(|i| read(axis, &fit, labels.as_deref(), f64::from(i) + 0.5))
                            .collect(),
                    );
                }
            }
            Err(refused) => out.diagnostics.push(*refused),
        }
    }
    out
}

/// Where a point lies on the image through `calibration`: its pixel position, x then y
/// (a pixel's centre is `i + 0.5`), for the correction view's overlay (C02-T11). `None` when
/// an axis does not fit, or the scale cannot place the value (a category that is not one of
/// the anchors' labels, a value a log scale cannot hold).
#[must_use]
pub fn pixel_of(calibration: &SpecCalibration, x: &XValue, y: f64) -> Option<[f64; 2]> {
    PixelMap::new(calibration)?.pixel_of(x, y)
}

/// A calibration fitted once, to place many points: the correction view places a page of
/// points with one fit, not one per point (#517 review of C02-T11).
#[derive(Clone, Debug)]
pub struct PixelMap {
    x: crate::calibrate::Calibration,
    y: crate::calibrate::Calibration,
    labels: Option<Vec<String>>,
}

impl PixelMap {
    /// Fits both axes of `calibration`; `None` when either does not fit.
    #[must_use]
    pub fn new(calibration: &SpecCalibration) -> Option<Self> {
        let mut checks = Vec::new();
        let (x, labels) = super::axis(&calibration.axes.x, "x", 0, &mut checks).ok()?;
        let (y, _) = super::axis(&calibration.axes.y, "y", 1, &mut checks).ok()?;
        Some(Self { x, y, labels })
    }

    /// Where a point lies on the image, as [`pixel_of`] says.
    #[must_use]
    pub fn pixel_of(&self, x: &XValue, y: f64) -> Option<[f64; 2]> {
        let x_value = match (x, self.labels.as_deref()) {
            (XValue::Category(label), Some(labels)) => {
                let index = labels.iter().position(|l| l == label)?;
                #[expect(clippy::cast_precision_loss, reason = "label counts are small")]
                let index = index as f64;
                index
            }
            (XValue::Number(n), None) => *n,
            #[expect(
                clippy::cast_precision_loss,
                reason = "milliseconds fit f64's mantissa"
            )]
            (XValue::Time(ms), None) => *ms as f64,
            _ => return None,
        };
        Some([self.x.position_of(x_value)?, self.y.position_of(y)?])
    }
}

/// The box the anchors span, widened as the extraction widens it when no plot area is
/// given: the area to read by default (#516), rather than a detected plot area an area
/// chart's fill can mislead.
///
/// # Errors
///
/// The calibration's refusal (`SNR-ENG-320` to `322`) when an axis does not fit.
pub fn anchor_area(calibration: &SpecCalibration) -> Result<PixelRect, Box<Diagnostic>> {
    let axes = RasterCalibration::from_spec(calibration)?;
    Ok(super::extract::anchor_box(calibration, &axes))
}

/// A warning when an anchor lies outside `area` along its own axis (an x anchor's x, a y
/// anchor's y), more than a pixel out: the detected plot area is then likely wrong (#516).
#[must_use]
pub fn anchors_outside(calibration: &SpecCalibration, area: PixelRect) -> Option<Diagnostic> {
    let out = |value: f64, min: f64, max: f64| value < min - 1.0 || value > max + 1.0;
    let count = calibration
        .axes
        .x
        .anchors
        .iter()
        .filter(|a| out(a.at[0], area.min[0], area.max[0]))
        .count()
        + calibration
            .axes
            .y
            .anchors
            .iter()
            .filter(|a| out(a.at[1], area.min[1], area.max[1]))
            .count();
    (count > 0).then(|| {
        let which = if count == 1 {
            "One anchor lies".to_owned()
        } else {
            format!("{count} anchors lie")
        };
        Diagnostic::new(
            &codes::ANCHORS_OUTSIDE_PLOT,
            format!(
                "{which} outside the plot area found from the axis lines, so that area is \
                 likely wrong. Read the area the anchors span instead."
            ),
        )
    })
}

/// Whether a pixel is coloured: its channels differ by at least 60. Series are drawn in
/// colour; axes, grid lines and text are grey, so they never count (#517 review).
fn coloured(pixel: Option<[u8; 3]>) -> bool {
    pixel.is_some_and(|[r, g, b]| r.max(g).max(b) - r.min(g).min(b) >= 60)
}

/// Which pixels of an image are coloured, one bit each: all [`series_past`] needs, so a
/// calibration session keeps this instead of the decoded image, about 24 times smaller
/// (6 MB at the 50-megapixel budget against 150 MB; #517 review of C02-T11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColourMask {
    width: u32,
    height: u32,
    bits: Vec<u64>,
}

impl ColourMask {
    /// The mask of `raster`.
    #[must_use]
    pub fn of(raster: &Raster) -> Self {
        let (width, height) = (raster.width(), raster.height());
        let count = usize::try_from(u64::from(width) * u64::from(height)).unwrap_or(0);
        let mut bits = vec![0_u64; count.div_ceil(64)];
        let mut index = 0_usize;
        for y in 0..height {
            for x in 0..width {
                if coloured(raster.pixel(x, y))
                    && let Some(word) = bits.get_mut(index / 64)
                {
                    *word |= 1 << (index % 64);
                }
                index += 1;
            }
        }
        Self {
            width,
            height,
            bits,
        }
    }

    /// Whether the pixel at `(x, y)` is coloured; false outside the image.
    #[must_use]
    pub fn get(&self, x: u32, y: u32) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }
        let index = usize::try_from(u64::from(y) * u64::from(self.width) + u64::from(x))
            .unwrap_or(usize::MAX);
        self.bits
            .get(index / 64)
            .is_some_and(|word| word >> (index % 64) & 1 == 1)
    }
}

/// A warning when a series crosses an edge of `area`: a coloured pixel just outside the
/// edge next to one just inside it, at two places or more. What lies past the box is not
/// read, so a series cut off there loses its ends (#517 review). A legend beside the plot
/// is not next to it, so it does not count; a series drawn in grey or black is not seen.
#[must_use]
pub fn series_past(mask: &ColourMask, area: PixelRect) -> Option<Diagnostic> {
    let raster = mask;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to the image first"
    )]
    let clamp = |v: f64, len: u32| v.clamp(0.0, f64::from(len)) as u32;
    let (w, h) = (raster.width, raster.height);
    let (x0, x1) = (clamp(area.min[0].floor(), w), clamp(area.max[0].ceil(), w));
    let (y0, y1) = (clamp(area.min[1].floor(), h), clamp(area.max[1].ceil(), h));
    // A crossing at (outside, inside) along an edge, inside allowing one pixel either way.
    let crosses = |outside: (u32, u32), inside: (u32, u32), vertical_edge: bool| {
        raster.get(outside.0, outside.1)
            && (0..3).any(|d| {
                let (x, y) = if vertical_edge {
                    (inside.0, (inside.1 + d).saturating_sub(1))
                } else {
                    ((inside.0 + d).saturating_sub(1), inside.1)
                };
                raster.get(x, y)
            })
    };
    let mut edges: Vec<&str> = Vec::new();
    let mut count = |hits: usize, edge: &'static str| {
        if hits >= 2 {
            edges.push(edge);
        }
    };
    if x0 > 0 {
        count(
            (y0..y1)
                .filter(|&y| crosses((x0 - 1, y), (x0, y), true))
                .count(),
            "left",
        );
    }
    if x1 < w && x1 > 0 {
        count(
            (y0..y1)
                .filter(|&y| crosses((x1, y), (x1 - 1, y), true))
                .count(),
            "right",
        );
    }
    if y0 > 0 {
        count(
            (x0..x1)
                .filter(|&x| crosses((x, y0 - 1), (x, y0), false))
                .count(),
            "top",
        );
    }
    if y1 < h && y1 > 0 {
        count(
            (x0..x1)
                .filter(|&x| crosses((x, y1), (x, y1 - 1), false))
                .count(),
            "bottom",
        );
    }
    (!edges.is_empty()).then(|| {
        Diagnostic::new(
            &codes::SERIES_PAST_AREA,
            format!(
                "A series reaches past the area read at its {} edge: anything beyond the \
                 outermost anchors is not read. Place anchors on the outermost ticks, or read \
                 the plot area or the whole image.",
                edges.join(" and ")
            ),
        )
    })
}

/// The value at `position` on a fitted axis, in the axis's own terms.
fn read(
    axis: &CalibrationAxis,
    fit: &crate::calibrate::Calibration,
    labels: Option<&[String]>,
    position: f64,
) -> ReadValue {
    let value = estimate(fit, position).value;
    match (axis.kind, labels) {
        (AxisKind::Category, Some(labels)) => {
            let index = value.round();
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "checked to lie within the labels first"
            )]
            let label = (index >= 0.0)
                .then(|| labels.get(index as usize))
                .flatten()
                .cloned()
                .unwrap_or_default();
            ReadValue::Text(label)
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a date's milliseconds since 1970 fit i64"
        )]
        (AxisKind::Date, _) => ReadValue::Text(iso_from_ms(value.round() as i64)),
        _ => ReadValue::Number(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calibration(text: &str) -> SpecCalibration {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn c02_t10_an_axis_is_checked_once_it_has_two_anchors() {
        let partial = calibration(
            r#"{"axes": {
                "x": {"kind": "linear", "anchors": [{"at": [10, 0], "value": 0}]},
                "y": {"kind": "linear", "anchors": [
                    {"at": [0, 110], "value": 0}, {"at": [0, 10], "value": 100}]}}}"#,
        );
        let checked = check(&partial, Some([60.0, 60.0]), None);
        assert_eq!(checked.x, None, "one anchor is not checked");
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        let y = checked.y.unwrap();
        assert_eq!(y.anchors, 2);
        assert_eq!(checked.value_at[0], None);
        assert!(
            matches!(&checked.value_at[1], Some(ReadValue::Number(value)) if (value - 50.0).abs() < 1e-9),
            "{:?}",
            checked.value_at
        );
    }

    #[test]
    fn c02_t10_unordered_ticks_are_refused_with_their_code() {
        let unordered = calibration(
            r#"{"axes": {
                "x": {"kind": "linear", "anchors": [
                    {"at": [10, 0], "value": 0}, {"at": [60, 0], "value": 10},
                    {"at": [110, 0], "value": 5}]},
                "y": {"kind": "linear", "anchors": []}}}"#,
        );
        let checked = check(&unordered, None, None);
        assert_eq!(checked.x, None);
        assert_eq!(checked.diagnostics[0].code.as_str(), "SNR-ENG-322");
    }

    #[test]
    fn c02_t10_dates_and_categories_are_read_in_rust() {
        let mixed = calibration(
            r#"{"axes": {
                "x": {"kind": "date", "anchors": [
                    {"at": [0, 0], "value": "2024-01-01"}, {"at": [100, 0], "value": "2024-01-11"}]},
                "y": {"kind": "linear", "anchors": [
                    {"at": [0, 100], "value": 0}, {"at": [0, 0], "value": 1}]}}}"#,
        );
        let checked = check(&mixed, Some([50.0, 0.0]), None);
        assert_eq!(
            checked.value_at[0],
            Some(ReadValue::Text("2024-01-06".to_owned()))
        );
        let bad = calibration(
            r#"{"axes": {
                "x": {"kind": "date", "anchors": [
                    {"at": [0, 0], "value": "soon"}, {"at": [100, 0], "value": "2024-01-11"}]},
                "y": {"kind": "linear", "anchors": []}}}"#,
        );
        assert_eq!(
            check(&bad, None, None).diagnostics[0].code.as_str(),
            "SNR-ENG-320"
        );
        let labels = calibration(
            r#"{"axes": {
                "x": {"kind": "category", "anchors": [
                    {"at": [20, 0], "value": "apples"}, {"at": [80, 0], "value": "pears"}]},
                "y": {"kind": "linear", "anchors": []}}}"#,
        );
        assert_eq!(
            check(&labels, Some([75.0, 0.0]), None).value_at[0],
            Some(ReadValue::Text("pears".to_owned()))
        );
    }

    #[test]
    fn c02_t10_an_image_is_inspected_and_anything_else_refused() {
        let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/raster");
        let read = |name: &str| std::fs::read(corpus.join(name)).unwrap();
        let info = inspect(&read("d3-bar@1x.png"), &Budgets::DEFAULT).unwrap();
        assert_eq!(info.mime, "image/png");
        assert!(info.width > 0 && info.height > 0);
        assert!(
            info.plot.is_some(),
            "the d3 bar chart's axis lines bound a plot area"
        );
        // The line chart's axis lines are not found (C02-T02), so the dialog shows no plot
        // area and the read falls back to the box the anchors span.
        assert_eq!(
            inspect(&read("d3-line@1x.png"), &Budgets::DEFAULT)
                .unwrap()
                .plot,
            None
        );
        let refused = inspect(b"<svg/>", &Budgets::DEFAULT).unwrap_err();
        assert_eq!(refused.code.as_str(), "SNR-ENG-327");
        let refused = inspect(b"not an image", &Budgets::DEFAULT).unwrap_err();
        assert_eq!(refused.code.as_str(), "SNR-ENG-300");
    }

    /// Item 2 of the #517 review: every pixel's value comes with the check, so the dialog's
    /// slider says a step's value at once and never changes what it says afterwards.
    #[test]
    fn c02_t10_a_fitted_axis_gives_its_value_at_every_pixel() {
        let fitted = calibration(
            r#"{"axes": {
                "x": {"kind": "linear", "anchors": [
                    {"at": [10.5, 0], "value": 0}, {"at": [110.5, 0], "value": 100}]},
                "y": {"kind": "linear", "anchors": [{"at": [0, 50], "value": 0}]}}}"#,
        );
        let checked = check(&fitted, None, Some([200, 80]));
        let xs = checked.values[0].as_ref().unwrap();
        assert_eq!(xs.len(), 200);
        assert!(
            matches!(xs[60], ReadValue::Number(v) if (v - 50.0).abs() < 1e-9),
            "{:?}",
            xs[60]
        );
        assert_eq!(checked.values[1], None, "one anchor is not fitted");
        let wide = check(&fitted, None, Some([MAX_VALUES + 1, 80]));
        assert_eq!(wide.values[0], None, "too wide to list");
    }

    /// Item 3 of the #517 review (#516): the area the anchors span is what the dialog reads by
    /// default, and anchors outside a detected plot area are warned about.
    #[test]
    fn c02_t10_the_anchors_area_and_a_warning_for_anchors_outside_the_detected_one() {
        let both = calibration(
            r#"{"axes": {
                "x": {"kind": "linear", "anchors": [
                    {"at": [100, 300], "value": 0}, {"at": [500, 300], "value": 10}]},
                "y": {"kind": "linear", "anchors": [
                    {"at": [90, 280], "value": 0}, {"at": [90, 80], "value": 100}]}}}"#,
        );
        let area = anchor_area(&both).unwrap();
        assert_eq!(area.min, [100.0 - 8.0, 80.0 - 4.0]);
        assert_eq!(area.max, [500.0 + 8.0, 280.0 + 4.0]);
        // vl-area@1x's misread plot area: x anchors left of it.
        let misread = PixelRect {
            min: [419.0, 33.0],
            max: [799.0, 283.0],
        };
        let warned = anchors_outside(&both, misread).unwrap();
        assert_eq!(warned.code.as_str(), "SNR-ENG-330");
        assert_eq!(anchors_outside(&both, area), None);
    }

    /// C02-T11: a point is placed on the image through the calibration, the inverse of
    /// reading it; a category is placed by its label's index.
    #[test]
    fn c02_t11_a_point_is_placed_on_the_image_through_the_calibration() {
        let numbers = calibration(
            r#"{"axes": {
                "x": {"kind": "linear", "anchors": [
                    {"at": [10.5, 0], "value": 0}, {"at": [110.5, 0], "value": 100}]},
                "y": {"kind": "linear", "anchors": [
                    {"at": [0, 110.5], "value": 0}, {"at": [0, 10.5], "value": 100}]}}}"#,
        );
        let at = pixel_of(&numbers, &XValue::Number(50.0), 25.0).unwrap();
        assert!(
            (at[0] - 60.5).abs() < 1e-9 && (at[1] - 85.5).abs() < 1e-9,
            "{at:?}"
        );
        let labels = calibration(
            r#"{"axes": {
                "x": {"kind": "category", "anchors": [
                    {"at": [20.5, 0], "value": "Jan"}, {"at": [40.5, 0], "value": "Feb"},
                    {"at": [60.5, 0], "value": "Mar"}]},
                "y": {"kind": "linear", "anchors": [
                    {"at": [0, 110.5], "value": 0}, {"at": [0, 10.5], "value": 100}]}}}"#,
        );
        let feb = pixel_of(&labels, &XValue::Category("Feb".to_owned()), 0.0).unwrap();
        assert!((feb[0] - 40.5).abs() < 1e-9, "{feb:?}");
        assert_eq!(
            pixel_of(&labels, &XValue::Category("Dec".to_owned()), 0.0),
            None
        );
    }

    /// The #517 review: a series cut off by the area read is warned about; a legend swatch
    /// beside the plot, apart from it, is not.
    #[test]
    fn c02_t10_a_series_crossing_the_area_read_is_warned_about() {
        let (w, h) = (100_u32, 60_u32);
        let mut pixels = vec![[255_u8; 3]; (w * h) as usize];
        let blue = [70_u8, 130, 180];
        // A line from x = 10 to x = 90 at y = 30, 3 pixels thick.
        for y in 29..32 {
            for x in 10..90 {
                pixels[(y * w + x) as usize] = blue;
            }
        }
        // A legend swatch at x = 95..98, y = 5..8, apart from everything.
        for y in 5..8 {
            for x in 95..98 {
                pixels[(y * w + x) as usize] = [255, 127, 14];
            }
        }
        let raster = ColourMask::of(&Raster::from_rgb(w, h, pixels).unwrap());
        let narrow = PixelRect {
            min: [10.0, 10.0],
            max: [70.0, 50.0],
        };
        let warned = series_past(&raster, narrow).unwrap();
        assert_eq!(warned.code.as_str(), "SNR-ENG-331");
        assert!(warned.message.contains("right edge"), "{}", warned.message);
        let whole = PixelRect {
            min: [5.0, 10.0],
            max: [92.0, 50.0],
        };
        assert_eq!(
            series_past(&raster, whole),
            None,
            "the legend is not a series"
        );
    }
}
