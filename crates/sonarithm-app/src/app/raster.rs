// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Raster chart calibration in the app core (C02-T10; ADR-0017 "Raster calibration").
//!
//! A PNG or JPEG chart is read only through a calibration (`SNR-ENG-328`), so it is not
//! opened like other data. `chart_raster_open` decodes it under PLOTSONA's raster budgets and
//! keeps its bytes in a session; the dialog checks anchors as the user enters them
//! (`chart_calibration_check`, fitting and the 10 §3.1 checks, no extraction); and
//! `chart_calibration_apply` reads the chart through the calibration and opens it as a
//! dataset, keeping the calibration in its correction document so corrections re-read it the
//! same way (C02-T11). At most [`MAX_SESSIONS`] are open; a fifth drops the oldest, whose
//! later calls give `SNR-APP-096`. Nothing here reads a clock.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sonarithm::raster::{CalibrationCheck, PixelRect, ReadValue};
use sonarithm_core::TableId;
use sonarithm_data::BundleId;
use sonarithm_spec::v02::Calibration;

use super::corrections::ChartState;
use super::{App, Open, file_name, summarize};
use crate::codes;
use crate::ipc::{
    AnchorText, AxisFitInfo, AxisTable, AxisValues, DatasetSummary, DiagnosticInfo, FitKeys,
    IpcError, PlotAreaInfo, RasterCalibration, ReadArea, Reply, Request, ValueAt,
};

/// The most calibration sessions open at once; a fifth drops the oldest.
pub(super) const MAX_SESSIONS: usize = 4;

/// The largest chart image, in bytes. Its `data:` URL is about a third larger (base64), so a
/// reply carries at most about 27 MB.
pub(super) const MAX_IMAGE_BYTES: u64 = 20 * 1024 * 1024;

/// The extensions of the chart images this opens. The bytes' signature decides the format.
const RASTER_EXTENSIONS: [&str; 3] = ["png", "jpg", "jpeg"];

/// A chart image waiting for its calibration.
#[derive(Debug)]
struct Pending {
    /// The file name alone.
    name: String,
    bytes: Arc<Vec<u8>>,
    /// The image's width and height in pixels.
    size: [u32; 2],
    /// The plot area the axis lines bound, when one was found.
    detected: Option<PixelRect>,
    /// Which pixels are coloured, for the check that a series reaches past the area read:
    /// one bit per pixel, not the decoded image (6 MB rather than 150 MB at the 50 MP
    /// budget), and no decode on each check (#517 review of C02-T11).
    mask: Arc<sonarithm::raster::ColourMask>,
}

/// The open calibration sessions, by ID, oldest first.
#[derive(Debug)]
pub(super) struct Sessions {
    open: BTreeMap<u64, Pending>,
    next: u64,
    /// The last read: its dataset, whether the project was unsaved before it, and the
    /// session's change count after it. Closing that dataset at once (a read the user
    /// cancelled, closed when its reply came) leaves the project as it was (#517 review).
    pub(super) last_read: Option<(String, bool, u64)>,
}

impl Default for Sessions {
    fn default() -> Self {
        Self {
            open: BTreeMap::new(),
            next: 1,
            last_read: None,
        }
    }
}

fn no_session(id: u64) -> IpcError {
    IpcError::new(
        &codes::RASTER_SESSION,
        format!("No chart image is open for calibration with the ID {id}."),
    )
}

/// Checks a chart image the user chose: a regular file with a raster extension, no larger
/// than [`MAX_IMAGE_BYTES`]. Errors name the file alone, never its folder.
fn raster_file(path: &Path) -> Result<PathBuf, IpcError> {
    let name = file_name(path);
    let refuse = |why: &str| IpcError::new(&codes::FILE_REFUSED, format!("`{name}` {why}"));
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    if !extension
        .as_deref()
        .is_some_and(|ext| RASTER_EXTENSIONS.contains(&ext))
    {
        return Err(refuse("is not a PNG or JPEG chart image."));
    }
    let canonical = std::fs::canonicalize(path)
        .map_err(|_| refuse("cannot be opened: it does not exist or cannot be read."))?;
    let meta = std::fs::metadata(&canonical)
        .ok()
        .filter(std::fs::Metadata::is_file)
        .ok_or_else(|| refuse("is not a regular file."))?;
    if meta.len() > MAX_IMAGE_BYTES {
        return Err(refuse(
            "is larger than 20 MB, the most a chart image may be.",
        ));
    }
    Ok(canonical)
}

/// Reads at most [`MAX_IMAGE_BYTES`] of `path`, refusing a file that holds more: the size
/// [`raster_file`] checked may have grown since, and the read itself is the bound.
fn read_bounded(path: &Path, name: &str) -> Result<Vec<u8>, IpcError> {
    use std::io::Read as _;

    let unreadable = || {
        IpcError::new(
            &codes::FILE_REFUSED,
            format!("`{name}` cannot be opened: it does not exist or cannot be read."),
        )
    };
    let file = std::fs::File::open(path).map_err(|_| unreadable())?;
    let mut bytes = Vec::new();
    file.take(MAX_IMAGE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| unreadable())?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_IMAGE_BYTES {
        return Err(IpcError::new(
            &codes::FILE_REFUSED,
            format!("`{name}` is larger than 20 MB, the most a chart image may be."),
        ));
    }
    Ok(bytes)
}

/// The spec's calibration for what the dialog entered: the same JSON, which the spec type
/// reads (RFC-0004 §5). Its plot area is the one the dialog gave; [`read_area`] resolves the
/// dialog's choice before a read.
fn spec_calibration(calibration: &RasterCalibration) -> Result<Calibration, IpcError> {
    let mut value = serde_json::json!({
        "axes": { "x": calibration.x, "y": calibration.y },
    });
    if let Some(area) = calibration.plot_area {
        value["plotArea"] = serde_json::json!({ "min": area.min, "max": area.max });
    }
    serde_json::from_value(value).map_err(|err| {
        IpcError::new(
            &codes::BAD_REQUEST,
            format!("The calibration is not valid: {err}."),
        )
    })
}

/// The area to read, as a box: the one given, else the dialog's choice (#516). The anchors'
/// box is the default, because a detected plot area can be wrong; the detected area is used
/// only when asked for and found.
fn read_area(
    calibration: &RasterCalibration,
    spec: &Calibration,
    pending: &Pending,
) -> Result<PixelRect, IpcError> {
    if let Some(area) = calibration.plot_area {
        return Ok(PixelRect {
            min: area.min,
            max: area.max,
        });
    }
    let image = PixelRect {
        min: [0.0, 0.0],
        max: [f64::from(pending.size[0]), f64::from(pending.size[1])],
    };
    match calibration.area {
        ReadArea::Image => Ok(image),
        ReadArea::Detected => pending.detected.ok_or_else(|| {
            IpcError::new(
                &codes::BAD_REQUEST,
                "No plot area was found from the axis lines; read the anchors' area or the whole image.",
            )
        }),
        _ => sonarithm::raster::anchor_area(spec)
            .map_err(|diagnostic| IpcError::from_diagnostic(&diagnostic)),
    }
}

/// `calibration` with a plot area: its own, else the anchors' area. A calibration saved
/// without one (an `area` of none means the anchors') never falls back to detection, which
/// an area chart's fill can mislead (#516). One whose axes do not fit is kept as it is, and
/// the read reports why.
pub(super) fn with_anchors_area(calibration: &Calibration) -> Calibration {
    let mut calibration = calibration.clone();
    if calibration.plot_area.is_none()
        && let Ok(area) = sonarithm::raster::anchor_area(&calibration)
    {
        calibration.plot_area = serde_json::from_value(serde_json::json!({
            "min": area.min,
            "max": area.max,
        }))
        .ok();
    }
    calibration
}

fn read_value(value: Option<&ReadValue>) -> Option<AnchorText> {
    value.map(pixel_value)
}

/// A value as the protocol sends it. A kind this build does not know becomes empty text, so
/// a per-pixel table keeps one entry per pixel and its indexes never shift.
fn pixel_value(value: &ReadValue) -> AnchorText {
    match value {
        ReadValue::Number(n) => AnchorText::Number(*n),
        ReadValue::Text(text) => AnchorText::Text(text.clone()),
        _ => AnchorText::Text(String::new()),
    }
}

/// A fitted axis's key: a digest of its scale and anchors, the same while they are.
fn fit_key(axis: &crate::ipc::RasterAxis) -> String {
    let json = serde_json::to_vec(axis).unwrap_or_default();
    let digest = sonarithm_core::Sha256Digest::of(&json).to_string();
    digest.chars().take(16).collect()
}

/// Each fitted axis's table: its key, and its values unless the dialog already holds that
/// fit (`have`, the keys it sent). Stateless: a dialog that lost its tables (a remount, a
/// language change) names none and gets them again (#517 review).
fn axis_tables(
    checked: &CalibrationCheck,
    calibration: &RasterCalibration,
    have: &FitKeys,
) -> AxisValues {
    let table = |index: usize, axis: &crate::ipc::RasterAxis, held: Option<&str>| {
        let values = checked.values[index].as_ref()?;
        let fit = fit_key(axis);
        let fresh = held != Some(fit.as_str());
        Some(AxisTable {
            fit,
            values: fresh.then(|| values.iter().map(pixel_value).collect()),
        })
    };
    AxisValues {
        x: table(0, &calibration.x, have.x.as_deref()),
        y: table(1, &calibration.y, have.y.as_deref()),
    }
}

fn check_reply(checked: &CalibrationCheck, at: bool, values: AxisValues) -> Reply {
    let fit = |axis: &Option<sonarithm::raster::AxisFit>| {
        axis.map(|fit| AxisFitInfo {
            anchors: u32::try_from(fit.anchors).unwrap_or(u32::MAX),
            residual: fit.residual,
            confidence: fit.confidence,
        })
    };
    Reply::CalibrationCheck {
        diagnostics: checked
            .diagnostics
            .iter()
            .map(DiagnosticInfo::from)
            .collect(),
        x: fit(&checked.x),
        y: fit(&checked.y),
        value_at: at.then(|| ValueAt {
            x: read_value(checked.value_at[0].as_ref()),
            y: read_value(checked.value_at[1].as_ref()),
        }),
        values,
    }
}

/// Base64 (RFC 4648 §4, with padding), for the image's `data:` URL.
pub(super) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        let symbol = |shift: u32| char::from(ALPHABET[((n >> shift) & 63) as usize]);
        out.push(symbol(18));
        out.push(symbol(12));
        out.push(if chunk.len() > 1 { symbol(6) } else { '=' });
        out.push(if chunk.len() > 2 { symbol(0) } else { '=' });
    }
    out
}

impl App {
    /// The raster calibration commands (ADR-0017 "Raster calibration").
    pub(super) fn raster_request(&mut self, request: Request) -> Result<Reply, IpcError> {
        match request {
            Request::ChartRasterOpen { path } => self.raster_open(Path::new(&path)),
            Request::ChartCalibrationCheck {
                id,
                calibration,
                at,
                have,
            } => self.calibration_check(id, &calibration, at, &have),
            Request::ChartCalibrationApply { id, calibration } => {
                let unsaved = self.project.unsaved;
                let reply = self.edit(|app| app.calibration_apply(id, &calibration))?;
                if let Reply::Dataset(summary) = &reply {
                    self.raster.last_read =
                        Some((summary.id.clone(), unsaved, self.project.changes));
                }
                Ok(reply)
            }
            Request::ChartRasterClose { id } => self.raster_close(id),
            _ => Err(IpcError::new(
                &codes::BAD_REQUEST,
                "This command is not a raster calibration command.",
            )),
        }
    }

    fn raster_open(&mut self, path: &Path) -> Result<Reply, IpcError> {
        let canonical = raster_file(path)?;
        let name = file_name(&canonical);
        let bytes = read_bounded(&canonical, &name)?;
        // Decoded under the budgets before anything is encoded or kept.
        let (info, raster) = sonarithm::raster::inspect_image(&bytes, &sonarithm::Budgets::DEFAULT)
            .map_err(|diagnostic| IpcError::from_diagnostic(&diagnostic))?;
        let image = format!("data:{};base64,{}", info.mime, base64(&bytes));
        let sessions = &mut self.raster;
        let id = sessions.next;
        sessions.next += 1;
        sessions.open.insert(
            id,
            Pending {
                name: name.clone(),
                bytes: Arc::new(bytes),
                size: [info.width, info.height],
                detected: info.plot,
                mask: Arc::new(sonarithm::raster::ColourMask::of(&raster)),
            },
        );
        while sessions.open.len() > MAX_SESSIONS {
            sessions.open.pop_first();
        }
        Ok(Reply::RasterChart {
            id,
            name,
            width_px: info.width,
            height_px: info.height,
            image,
            plot_area: info.plot.map(|rect| PlotAreaInfo {
                min: rect.min,
                max: rect.max,
            }),
        })
    }

    fn calibration_check(
        &self,
        id: u64,
        calibration: &RasterCalibration,
        at: Option<[f64; 2]>,
        have: &FitKeys,
    ) -> Result<Reply, IpcError> {
        let pending = self.raster.open.get(&id).ok_or_else(|| no_session(id))?;
        let spec = spec_calibration(calibration)?;
        let mut checked = sonarithm::raster::check(&spec, at, Some(pending.size));
        // Reading the detected area while anchors lie outside it is likely wrong (#516).
        if calibration.plot_area.is_none()
            && calibration.area == ReadArea::Detected
            && let Some(detected) = pending.detected
            && let Some(warning) = sonarithm::raster::anchors_outside(&spec, detected)
        {
            checked.diagnostics.push(warning);
        }
        // A series cut off by the area read loses its ends (#517 review). The whole image
        // cuts nothing off; an area that cannot be made yet (too few anchors) is not checked.
        if (calibration.plot_area.is_some() || calibration.area != ReadArea::Image)
            && let Ok(area) = read_area(calibration, &spec, pending)
            && let Some(warning) = sonarithm::raster::series_past(&pending.mask, area)
        {
            checked.diagnostics.push(warning);
        }
        let values = axis_tables(&checked, calibration, have);
        Ok(check_reply(&checked, at.is_some(), values))
    }

    fn calibration_apply(
        &mut self,
        id: u64,
        calibration: &RasterCalibration,
    ) -> Result<Reply, IpcError> {
        let pending = self.raster.open.get(&id).ok_or_else(|| no_session(id))?;
        let mut spec = spec_calibration(calibration)?;
        // The area to read is always given to the extraction, never left to detection.
        let area = read_area(calibration, &spec, pending)?;
        let plot = serde_json::from_value(serde_json::json!({
            "min": area.min,
            "max": area.max,
        }))
        .map_err(|err| {
            IpcError::new(
                &codes::BAD_REQUEST,
                format!("The area to read is not valid: {err}."),
            )
        })?;
        spec.plot_area = Some(plot);
        let calibration = spec;
        let number = self.next_dataset;
        let ids = u32::try_from(number).unwrap_or(u32::MAX);
        let options = sonarithm::ExtractOptions::new()
            .with_ids(BundleId(number), TableId(ids))
            .with_calibration(calibration.clone());
        let chart = sonarithm::read_chart_bytes(&pending.bytes, &pending.name, &options).map_err(
            |err| {
                err.diagnostics().iter().next().map_or_else(
                    || {
                        IpcError::new(
                            &codes::FILE_REFUSED,
                            format!("`{}` holds no chart.", pending.name),
                        )
                    },
                    IpcError::from_diagnostic,
                )
            },
        )?;
        let mut diagnostics = sonarithm_core::Diagnostics::new();
        diagnostics.push(sonarithm::summary_diagnostic(&chart));
        for diagnostic in &chart.report().diagnostics {
            diagnostics.push(diagnostic.clone());
        }
        let extractor = chart.report().extractor.clone();
        let version = chart.bundle().source().extractor_version.clone();
        let Some(pending) = self.raster.open.remove(&id) else {
            return Err(no_session(id));
        };
        let bytes = Arc::try_unwrap(pending.bytes).unwrap_or_else(|shared| (*shared).clone());
        let mut state = ChartState::new(bytes, &pending.name, &extractor, &version);
        state.set_points(chart.data());
        state.file.calibration = Some(calibration);
        let template = super::chart_template(&chart, &format!("d{number}"));
        let bundle = chart.into_bundle();
        self.leave_tutorial();
        self.next_dataset += 1;
        let summary = summarize(&format!("d{number}"), &pending.name, &bundle, &diagnostics);
        self.datasets.insert(
            number,
            Open {
                summary: summary.clone(),
                bundle,
                // A raster chart is embedded in a project, not linked: the project keeps
                // its table and its correction document, which holds the calibration.
                origin: None,
                stored: None,
                chart: Some(state),
                function: None,
                function_info: None,
                file: None,
            },
        );
        self.announce_extraction(&summary);
        Ok(Reply::Dataset(DatasetSummary {
            chart_spec: template,
            ..summary
        }))
    }

    fn raster_close(&mut self, id: u64) -> Result<Reply, IpcError> {
        self.raster
            .open
            .remove(&id)
            .map(|_| Reply::RasterClosed { id })
            .ok_or_else(|| no_session(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The #517 review of C02-T11: a read the user cancelled, its dataset closed when the
    /// reply came, leaves the project as unsaved as it was; anything done in between keeps
    /// it unsaved.
    #[test]
    fn c02_t10_a_cancelled_read_leaves_the_project_as_it_was() {
        let dir = crate::testing::TempDir::new("raster-unsaved");
        let config =
            crate::AppConfig::new(dir.path().join("config")).with_audio(crate::AudioOutput::null());
        let mut app = App::new(config, Arc::new(crate::NullSink)).unwrap();
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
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
        let read = |app: &mut App| -> String {
            let id = app
                .dispatch_json(
                    &serde_json::json!({ "command": "chart_raster_open",
                    "args": { "path": image } })
                    .to_string(),
                )
                .unwrap()["id"]
                .clone();
            app.dispatch_json(
                &serde_json::json!({ "command": "chart_calibration_apply",
                "args": { "id": id, "calibration": calibration } })
                .to_string(),
            )
            .unwrap()["id"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let close = |app: &mut App, id: &str| {
            app.dispatch_json(
                &serde_json::json!({ "command": "dataset_close",
                "args": { "id": id } })
                .to_string(),
            )
            .unwrap();
        };
        assert!(!app.project.unsaved, "a new session starts saved");
        let cancelled = read(&mut app);
        assert!(app.project.unsaved);
        close(&mut app, &cancelled);
        assert!(!app.project.unsaved, "as it was before the read");
        // Something else happened in between: the project stays unsaved.
        let kept = read(&mut app);
        let _other = read(&mut app);
        close(&mut app, &kept);
        assert!(app.project.unsaved);
    }

    /// The read is the bound: a file that holds more than the limit when it is read is
    /// refused, whatever its size was when it was checked.
    #[test]
    fn c02_t10_an_image_is_read_up_to_its_limit_and_no_further() {
        let dir = crate::testing::TempDir::new("raster-bounded");
        let limit = usize::try_from(MAX_IMAGE_BYTES).unwrap();
        let at_limit = dir.path().join("full.png");
        std::fs::write(&at_limit, vec![0_u8; limit]).unwrap();
        assert_eq!(read_bounded(&at_limit, "full.png").unwrap().len(), limit);
        let over = dir.path().join("grown.png");
        std::fs::write(&over, vec![0_u8; limit + 1]).unwrap();
        let err = read_bounded(&over, "grown.png").unwrap_err();
        assert_eq!(err.code, "SNR-APP-060", "{err}");
        assert!(err.message.contains("`grown.png`"), "{err}");
    }

    #[test]
    fn base64_matches_rfc_4648_test_vectors() {
        for (input, output) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(input.as_bytes()), output);
        }
    }
}
