// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Audification (C03-T05; RFC-0007 §3; SDR-31): the `audify` mark plays a series as a
//! waveform, sped up by a factor k, by resampling (the render engine resamples to the
//! output rate; nothing is pitch-shifted).
//!
//! **The speed-up calculator (SDR-31).** A series of `n` samples has its own rate `fs`:
//! samples per second of its time field when the field is temporal, else per unit of the
//! time field, else per row. Rows that are not evenly spaced (a function table's extra rows
//! at critical points) are first interpolated onto an even grid. Its length is `T = n / fs` and its band runs from `1/T` to
//! `fs/2`. Played `k` times faster, it lasts `T/k` and sounds in `[k/T, k·fs/2]`. The
//! compile reports k, the duration and the audible part of that band as Info (`SNR-ENG-460`).
//! `tracks[].audify.k` sets k; `tracks[].audify.band` sets the target band `[lo, hi]` in Hz
//! and k maps `fs/2` to `hi` (`k = 2·hi/fs`).
//!
//! **Defaults and evidence.** The seismic preset k = 2200 is SDR-31's (Dombois 2001). With
//! neither `k` nor `band`, k puts the top of the band at 4 kHz (SDR-44, `INFER`,
//! experimental, F-196): an extrapolation of ED-06, so the energy stays where ageing ears
//! keep it, until a listening study. No EEG preset: none has a documented
//! source yet (TODO(verify), C03-T05).

use arrow_array::{Float64Array, Int32Array, Int64Array};
use serde_json::Value;
use sonarithm_core::engine::{
    Annotation, CompileContext, CompileError, Encoder, SpecFragment, TrackRequest,
};
use sonarithm_core::score::{Audify, InstrumentRef, ScoreEvent, ScoreTrack, TrackRole};
use sonarithm_core::{Db, Diagnostic, RowRange, Seconds, TrackId};
use sonarithm_data::{DataBundle, Table};

use crate::{ENGINE, codes};

/// SDR-31's seismic preset (Dombois 2001).
pub const SEISMIC_K: f64 = 2200.0;

/// The smallest allowed k (RFC-0007 amendment 3).
pub const K_MIN: f64 = 1e-3;

/// The largest allowed k (RFC-0007 amendment 4, `INFER`): it only guards against a mistyped
/// value. What can be heard is decided by the audible band, and rendering depends on k·fs and
/// not on k.
pub const K_MAX: f64 = 1e10;

/// The bounds of k as the messages say them.
const K_BOUNDS: &str = "0.001 to 10 billion";

/// An audification shorter than this may be heard as a click (RFC-0007 amendment 4, `INFER`,
/// no study).
pub const SHORT: Seconds = Seconds(0.2);

/// The audible band.
pub const AUDIBLE: [f64; 2] = [20.0, 20_000.0];

/// Where the top of the band goes when the spec gives neither `k` nor `band` (SDR-44,
/// `INFER`, experimental).
pub const DEFAULT_TOP_HZ: f64 = 4_000.0;

/// The level of an audification without a `loudness` value (SDR-23's default).
pub const DEFAULT_LOUDNESS: Db = Db(-18.0);

/// The result of the speed-up calculator (SDR-31).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Speedup {
    /// The speed-up factor.
    pub k: f64,
    /// The series' own rate, samples per second or per unit.
    pub fs: f64,
    /// The output duration, T/k.
    pub duration: Seconds,
    /// The band it sounds in, `[k/T, k·fs/2]`, in Hz.
    pub band: [f64; 2],
    /// The part of the band inside 20 Hz–20 kHz, if any.
    pub audible: Option<[f64; 2]>,
}

/// The speed-up of `count` samples at `fs` played `k` times faster.
#[must_use]
pub fn calculate(fs: f64, count: usize, k: f64) -> Speedup {
    #[expect(
        clippy::cast_precision_loss,
        reason = "at most 2^22 samples, exact in f64"
    )]
    let length = count as f64 / fs;
    let band = [k / length, k * fs / 2.0];
    let low = band[0].max(AUDIBLE[0]);
    let high = band[1].min(AUDIBLE[1]);
    Speedup {
        k,
        fs,
        duration: Seconds(length / k),
        band,
        audible: (low < high).then_some([low, high]),
    }
}

/// The k that maps `fs/2` to `hi` Hz.
#[must_use]
pub fn k_for_band(fs: f64, hi: f64) -> f64 {
    2.0 * hi / fs
}

/// How far apart the rows of a series are, for one that the speed-up chosen for it cannot
/// play (F-258): its rows are too far apart, or too close together. The listener chose no k, so
/// the reason is said in these words and not as a k out of range.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Spacing {
    /// Whether the rows are too far apart; otherwise they are too close together.
    pub far: bool,
    /// The mean distance from one row to the next: in seconds, or in units of `field`.
    pub gap: f64,
    /// The time field, when it holds plain numbers and no times.
    pub field: Option<String>,
}

/// Units of time in seconds, the longest first, with the names [`Spacing::time`] gives them.
const TIME_UNITS: [(&str, f64); 5] = [
    ("year", 365.2425 * 86_400.0),
    ("day", 86_400.0),
    ("hour", 3_600.0),
    ("minute", 60.0),
    ("second", 1.0),
];

impl Spacing {
    /// The distance as a number of the longest unit of time that fits (`year`, `day`, `hour`,
    /// `minute` or `second`), rounded for reading: to whole numbers from 10 on, else to tenths.
    /// `None` when it is not a time, or shorter than a second.
    #[must_use]
    pub fn time(&self) -> Option<(f64, &'static str)> {
        if self.field.is_some() {
            return None;
        }
        TIME_UNITS.iter().find_map(|&(name, seconds)| {
            let count = self.gap / seconds;
            let rounded = if count < 9.95 {
                (count * 10.0).round() / 10.0
            } else {
                count.round()
            };
            // 59.99 minutes read as an hour; and a year of 365 days as a year.
            (rounded >= 1.0).then_some((rounded, name))
        })
    }
}

impl std::fmt::Display for Spacing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.far {
            "The rows are too far apart for audification"
        } else {
            "The rows are too close together for audification"
        })?;
        match (self.time(), &self.field) {
            _ if !self.far => {}
            (Some((count, unit)), _) => {
                let plural = if count > 1.0 { "s" } else { "" };
                write!(f, ": {count} {unit}{plural} on average")?;
            }
            (None, Some(field)) => write!(f, ": {:.0} on average in `{field}`", self.gap)?,
            (None, None) => {}
        }
        f.write_str(". Play the data as notes instead.")
    }
}

/// Why a track cannot be audified.
fn refuse(code: &'static sonarithm_core::codes::CodeInfo, message: String) -> CompileError {
    CompileError::from(Diagnostic::new(code, message))
}

/// The numeric values of a column, `None` where missing or not finite.
fn numbers(table: &Table, name: &str) -> Option<Vec<Option<f64>>> {
    let column = table.column(name).ok()?;
    if let Some(a) = column.as_any().downcast_ref::<Float64Array>() {
        return Some(a.iter().map(|v| v.filter(|v| v.is_finite())).collect());
    }
    if let Some(a) = column.as_any().downcast_ref::<Int64Array>() {
        #[expect(clippy::cast_precision_loss, reason = "data values, rounding accepted")]
        return Some(a.iter().map(|v| v.map(|v| v as f64)).collect());
    }
    if let Some(a) = column.as_any().downcast_ref::<Int32Array>() {
        return Some(a.iter().map(|v| v.map(f64::from)).collect());
    }
    None
}

/// The time field's values per row, in seconds when it is temporal, else in its units.
fn times(table: &Table, name: &str) -> Option<Vec<Option<f64>>> {
    use arrow_array::cast::AsArray;
    use arrow_array::types::{
        Date32Type, Date64Type, DurationMicrosecondType, DurationMillisecondType,
        DurationNanosecondType, DurationSecondType, Float32Type, Int8Type, Int16Type,
        TimestampMicrosecondType, TimestampMillisecondType, TimestampNanosecondType,
        TimestampSecondType, UInt8Type, UInt16Type, UInt32Type, UInt64Type,
    };
    use arrow_schema::{DataType, TimeUnit};

    let column = table.column(name).ok()?;
    // Every time type `play_rows` orders by (#520 review): temporal fields in seconds, so the
    // rate is per second; numbers in their own units, so the rate is per unit.
    macro_rules! scaled {
        ($type:ty, $divisor:expr) => {{
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_lossless,
                reason = "times as f64; the lints fire for some types only"
            )]
            let values = column
                .as_primitive::<$type>()
                .iter()
                .map(|v| v.map(|v| v as f64 / $divisor))
                .collect();
            Some(values)
        }};
    }
    match column.data_type() {
        DataType::Timestamp(TimeUnit::Second, _) => scaled!(TimestampSecondType, 1.0),
        DataType::Timestamp(TimeUnit::Millisecond, _) => scaled!(TimestampMillisecondType, 1e3),
        DataType::Timestamp(TimeUnit::Microsecond, _) => scaled!(TimestampMicrosecondType, 1e6),
        DataType::Timestamp(TimeUnit::Nanosecond, _) => scaled!(TimestampNanosecondType, 1e9),
        DataType::Duration(TimeUnit::Second) => scaled!(DurationSecondType, 1.0),
        DataType::Duration(TimeUnit::Millisecond) => scaled!(DurationMillisecondType, 1e3),
        DataType::Duration(TimeUnit::Microsecond) => scaled!(DurationMicrosecondType, 1e6),
        DataType::Duration(TimeUnit::Nanosecond) => scaled!(DurationNanosecondType, 1e9),
        // Days and milliseconds since the epoch.
        DataType::Date32 => scaled!(Date32Type, 1.0 / 86_400.0),
        DataType::Date64 => scaled!(Date64Type, 1e3),
        DataType::Float32 => scaled!(Float32Type, 1.0),
        DataType::Int8 => scaled!(Int8Type, 1.0),
        DataType::Int16 => scaled!(Int16Type, 1.0),
        DataType::UInt8 => scaled!(UInt8Type, 1.0),
        DataType::UInt16 => scaled!(UInt16Type, 1.0),
        DataType::UInt32 => scaled!(UInt32Type, 1.0),
        DataType::UInt64 => scaled!(UInt64Type, 1.0),
        _ => numbers(table, name),
    }
}

/// The series on a uniform grid over its time values: as many points as timed rows, from
/// the first time to the last, linearly interpolated (a missing value makes a gap of 0), and
/// the grid's rate. Rows need not be evenly spaced: a function table has extra rows at its
/// critical points (C03-T03). `None` without two distinct times.
fn uniform(values: &[Option<f64>], times: &[Option<f64>]) -> Option<(Vec<Option<f64>>, f64)> {
    let mut points: Vec<(f64, Option<f64>)> = times
        .iter()
        .zip(values)
        .filter_map(|(t, v)| t.map(|t| (t, *v)))
        .collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (first, last) = (points.first()?.0, points.last()?.0);
    let span = last - first;
    if !(span > 0.0 && span.is_finite()) || points.len() < 2 {
        return None;
    }
    let count = points.len();
    #[expect(clippy::cast_precision_loss, reason = "at most 2^22 samples")]
    let steps = (count - 1) as f64;
    let mut out = Vec::with_capacity(count);
    let mut j = 0;
    for i in 0..count {
        #[expect(clippy::cast_precision_loss, reason = "at most 2^22 samples")]
        let t = first + span * (i as f64 / steps);
        while j + 2 < points.len() && points.get(j + 1).is_some_and(|p| p.0 <= t) {
            j += 1;
        }
        let (Some(&(t0, v0)), Some(&(t1, v1))) = (points.get(j), points.get(j + 1)) else {
            out.push(None);
            continue;
        };
        out.push(match (v0, v1) {
            (Some(a), Some(b)) if t1 > t0 => {
                Some(a + (b - a) * ((t - t0) / (t1 - t0)).clamp(0.0, 1.0))
            }
            (Some(a), _) if (t - t0).abs() <= f64::EPSILON * t0.abs().max(1.0) => Some(a),
            _ => None,
        });
    }
    Some((out, steps / span))
}

/// The field with `role`, from the schema's field metadata (`snr.role`).
fn field_with_role(table: &Table, role: &str) -> Option<String> {
    table
        .schema()
        .fields()
        .iter()
        .find(|f| f.metadata().get("snr.role").map(String::as_str) == Some(role))
        .map(|f| f.name().clone())
}

/// The audifier encoder.
pub(crate) struct AudifyEncoder;

impl Encoder<DataBundle> for AudifyEncoder {
    fn encode(
        &self,
        track: &TrackRequest,
        data: &DataBundle,
        _annotations: &[Annotation],
        cx: &mut CompileContext,
    ) -> Result<ScoreTrack, CompileError> {
        let at = track.spec.pointer().clone();
        let spec: Value = track.spec.parse()?;
        let substrate: Option<Value> = track
            .substrate
            .as_ref()
            .map(SpecFragment::parse)
            .transpose()?;
        let table = data.primary().ok_or_else(|| {
            refuse(
                &codes::AUDIFY_NO_SERIES,
                "There is no data to audify.".to_owned(),
            )
        })?;
        let (time, series) = fields(table, substrate.as_ref()).ok_or_else(|| {
            refuse(
                &codes::AUDIFY_NO_SERIES,
                "The data has no numeric field to audify.".to_owned(),
            )
            .at_spec(at.clone())
        })?;
        // The rows the track's `filter` keeps, as every encoder selects them (#506 review:
        // the filter used to be ignored here, so the detectors analysed another series).
        let filter = spec.pointer("/filter/expr").and_then(Value::as_str);
        let rows = rows_of(table, filter, time.as_deref())
            .map_err(|err| CompileError::from(*err).at_spec(at.key("filter").key("expr")))?;
        let (values, fs) = series_grid(table, time.as_deref(), &series, &rows);
        let count = values.len();
        if count > Audify::MAX_SAMPLES {
            return Err(refuse(
                &codes::AUDIFY_TOO_MANY_SAMPLES,
                format!(
                    "The series has {count} samples, more than the {} an audification can hold.",
                    Audify::MAX_SAMPLES
                ),
            )
            .at_spec(at.clone()));
        }
        let numbers = plain_numbers(table, time.as_deref());
        let k = speedup_of(&spec, (fs, numbers), count, &at, cx)?;
        let peak = values.iter().flatten().fold(0.0_f64, |m, v| m.max(v.abs()));
        let scale = if peak > 0.0 { 1.0 / peak } else { 0.0 };
        #[expect(clippy::cast_possible_truncation, reason = "samples are f32")]
        let samples: Vec<f32> = values
            .iter()
            .map(|v| v.map_or(0.0, |v| (v * scale).clamp(-1.0, 1.0) as f32))
            .collect();
        let mut event = Audify::new(Seconds::ZERO, k * fs, samples);
        event.gain = loudness(&spec);
        // The table rows it plays: from the first to the last of them, in table order.
        event.src = Some(RowRange {
            table: table.id(),
            generation: table.generation(),
            start: rows.iter().min().copied().unwrap_or(0),
            end: rows.iter().max().map_or(0, |&last| last.saturating_add(1)),
        });
        cx.charge_events(1)?;
        let mut out = ScoreTrack::new(
            TrackId::new(track.id.as_str()),
            TrackRole::Data,
            ENGINE,
            InstrumentRef("sine".to_owned()),
        );
        out.events.push(ScoreEvent::Audify(event));
        Ok(out)
    }
}

/// The time field (the substrate's, else the field with the x role) and the series to
/// play (the field with the y role, else the first numeric field that is not the time
/// field); `None` without a numeric series.
fn fields(table: &Table, substrate: Option<&Value>) -> Option<(Option<String>, String)> {
    let time = substrate
        .and_then(|s| s.pointer("/time/field"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| field_with_role(table, "x"));
    // The same choice the compiler makes for the detectors (RFC-0009 §1).
    let series = sonarithm_data::default_series(table, time.as_deref())?;
    Some((time, series))
}

/// The speed-up k of the track `spec` for `count` samples at `fs` (SDR-31): checked against
/// its bounds and the audible band, and reported as Info (`SNR-ENG-460`), with a note when it
/// is very short (`467`) and a warning when part of the band is inaudible (`461`). `numbers` is the time field when it holds plain
/// numbers.
fn speedup_of(
    spec: &Value,
    (fs, numbers): (f64, Option<&str>),
    count: usize,
    at: &sonarithm_core::SpecPointer,
    cx: &mut CompileContext,
) -> Result<f64, CompileError> {
    let audify = spec.get("audify");
    let chosen = audify.and_then(|a| a.get("k")).and_then(Value::as_f64);
    let top_hz = audify
        .and_then(|a| a.pointer("/band/hz/1"))
        .and_then(Value::as_f64);
    let k = choose_k(chosen, top_hz, fs);
    if let Some(reason) = out_of_range(k, chosen, top_hz, fs, numbers) {
        return Err(refuse(&codes::AUDIFY_K_OUT_OF_RANGE, reason).at_spec(at.key("audify")));
    }
    let speedup = calculate(fs, count.max(1), k);
    let band = speedup.band;
    let Some(audible) = speedup.audible else {
        return Err(refuse(
            &codes::AUDIFY_INAUDIBLE,
            format!(
                "At k = {k} the series sounds from {:.3} Hz to {:.3} Hz, wholly outside 20 Hz to 20 kHz.",
                band[0], band[1]
            ),
        )
        .at_spec(at.key("audify")));
    };
    cx.report(
        Diagnostic::new(
            &codes::AUDIFY_SPEEDUP,
            format!(
                "Audification: k = {k}, {:.3} s long (T/k), audible from {:.1} Hz to {:.1} Hz.",
                speedup.duration.0, audible[0], audible[1]
            ),
        )
        .at(at.clone()),
    );
    if is_short(&speedup) {
        cx.report(
            Diagnostic::new(
                &codes::AUDIFY_SHORT,
                format!(
                    "The audification is only {:.3} s long, so it may be heard as a click.",
                    speedup.duration.0
                ),
            )
            .at(at.clone()),
        );
    }
    if band[0] < AUDIBLE[0] || band[1] > AUDIBLE[1] {
        cx.report(
            Diagnostic::new(
                &codes::AUDIFY_PART_INAUDIBLE,
                format!(
                    "Part of the band is inaudible: the series sounds from {:.3} Hz to {:.1} Hz, and only {:.1} Hz to {:.1} Hz can be heard.",
                    band[0], band[1], audible[0], audible[1]
                ),
            )
            .at(at.key("audify")),
        );
    }
    Ok(k)
}

/// Whether it is so short that it may be heard as a click ([`SHORT`]).
fn is_short(speedup: &Speedup) -> bool {
    speedup.duration.0 < SHORT.0
}

/// The series on a uniform grid over the time field, whose rate `fs` is the series' own;
/// one sample per row (`fs` = 1) without a usable time field. The encoder and
/// [`readout`] share it, so the calculator and a compile always agree.
fn series_grid(
    table: &Table,
    time: Option<&str>,
    series: &str,
    rows: &[u64],
) -> (Vec<Option<f64>>, f64) {
    let at = |column: &[Option<f64>]| -> Vec<Option<f64>> {
        rows.iter()
            .map(|&row| {
                usize::try_from(row)
                    .ok()
                    .and_then(|row| column.get(row).copied().flatten())
            })
            .collect()
    };
    let raw = at(&numbers(table, series).unwrap_or_default());
    time.and_then(|name| times(table, name))
        .and_then(|t| uniform(&raw, &at(&t)))
        .unwrap_or((raw, 1.0))
}

/// The rows a track plays, in play order: those its `filter` keeps that have a time value,
/// ordered by time ([`sonarithm_data::play_rows`], as NUMISONA's encoders and the
/// detectors select them, RFC-0009 §1). An error names the filter.
fn rows_of(
    table: &Table,
    filter: Option<&str>,
    time: Option<&str>,
) -> Result<Vec<u64>, Box<Diagnostic>> {
    sonarithm_data::play_rows(table, filter, time).map_err(|err| {
        Box::new(Diagnostic::new(
            &codes::AUDIFY_FILTER_FAILED,
            format!(
                "The track filter `{}` cannot be applied: {err}",
                filter.unwrap_or_default()
            ),
        ))
    })
}

/// k from `audify.k`, else from the top of `audify.band` (`k = 2·hi/fs`), else the SDR-44
/// default top of 4 kHz (`INFER`).
fn choose_k(k: Option<f64>, top_hz: Option<f64>, fs: f64) -> f64 {
    match (k, top_hz) {
        (Some(k), _) => k,
        (None, Some(hi)) => k_for_band(fs, hi),
        (None, None) => k_for_band(fs, DEFAULT_TOP_HZ),
    }
}

/// The time field `time` when it holds plain numbers and no times: its rate is per unit then.
fn plain_numbers<'a>(table: &Table, time: Option<&'a str>) -> Option<&'a str> {
    time.filter(|name| {
        table
            .column(name)
            .is_ok_and(|column| !column.data_type().is_temporal())
    })
}

/// Whether k is inside its bounds (RFC-0007 amendments 3 and 4).
fn in_range(k: f64) -> bool {
    k.is_finite() && (K_MIN..=K_MAX).contains(&k)
}

/// Why `k` is refused, or `None` when it is inside its bounds. The message is about what the
/// listener gave: k itself (`chosen`), else the top of the band (`top_hz`) when the rows would
/// play without it, else nothing, and then it says how far apart the rows are ([`Spacing`]).
fn out_of_range(
    k: f64,
    chosen: Option<f64>,
    top_hz: Option<f64>,
    fs: f64,
    numbers: Option<&str>,
) -> Option<String> {
    if in_range(k) {
        return None;
    }
    Some(match (chosen, spacing(fs, numbers), top_hz) {
        (None, Some(spacing), _) => spacing.to_string(),
        (None, None, Some(top)) => format!(
            "A band up to {top} Hz needs the speed-up k = {k}, which is outside {K_BOUNDS}. \
             Choose another band, or leave it out."
        ),
        _ => format!("The speed-up k = {k} is outside {K_BOUNDS}."),
    })
}

/// How far apart the rows of a series at `fs` are, when the default k for them is out of range.
fn spacing(fs: f64, numbers: Option<&str>) -> Option<Spacing> {
    let k = choose_k(None, None, fs);
    (!in_range(k)).then(|| Spacing {
        far: k > K_MAX,
        gap: 1.0 / fs,
        field: numbers.map(str::to_owned),
    })
}

/// How far apart the rows are, when that is why [`readout`] refuses the series without a given
/// k (`SNR-ENG-463`): the parts of its message, for a text in the listener's language. `None`
/// when that is not the reason. Takes what `readout` takes.
#[must_use]
pub fn unplayable_spacing(table: &Table, time: Option<&str>) -> Option<Spacing> {
    let substrate = time.map(|t| serde_json::json!({ "time": { "field": t } }));
    let (time, series) = fields(table, substrate.as_ref())?;
    let rows = rows_of(table, None, time.as_deref()).ok()?;
    let (values, fs) = series_grid(table, time.as_deref(), &series, &rows);
    if values.len() > Audify::MAX_SAMPLES {
        return None;
    }
    spacing(fs, plain_numbers(table, time.as_deref()))
}

/// What the audification calculator shows for one series before it compiles (SDR-31,
/// C03-T08): the speed-up with its duration and bands, the series it plays, and the codes
/// a compile would report.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Readout {
    /// k, the series' rate, the duration T/k, the band and its audible part.
    pub speedup: Speedup,
    /// The samples on the uniform grid.
    pub samples: usize,
    /// The field it plays.
    pub series: String,
    /// `SNR-ENG-461` when part of the band is inaudible, `462` when all of it is; `467` when
    /// some of it can be heard but it is so short that it may be heard as a click.
    pub codes: Vec<&'static str>,
}

/// The calculator for the series a track with the `audify` mark would play from `table`,
/// with the time field `time` (else the field with the x role), and `k` or the band's top
/// `top_hz` (else the SDR-44 default). The same grid and the same rule for k as the
/// encoder, so it gives the compile's numbers.
///
/// # Errors
///
/// The diagnostic a compile would refuse with: no numeric series (`SNR-ENG-465`), too many
/// samples (`464`) or k out of bounds (`463`; [`unplayable_spacing`] has the reason's parts
/// when no k was given).
pub fn readout(
    table: &Table,
    time: Option<&str>,
    k: Option<f64>,
    top_hz: Option<f64>,
) -> Result<Readout, Box<Diagnostic>> {
    let substrate = time.map(|t| serde_json::json!({ "time": { "field": t } }));
    let (time, series) = fields(table, substrate.as_ref()).ok_or_else(|| {
        Box::new(Diagnostic::new(
            &codes::AUDIFY_NO_SERIES,
            "The data has no numeric field to audify.",
        ))
    })?;
    // The calculator has no track, so no filter: every timed row, in time order.
    let rows = rows_of(table, None, time.as_deref())?;
    let (values, fs) = series_grid(table, time.as_deref(), &series, &rows);
    let count = values.len();
    if count > Audify::MAX_SAMPLES {
        return Err(Box::new(Diagnostic::new(
            &codes::AUDIFY_TOO_MANY_SAMPLES,
            format!(
                "The series has {count} samples, more than the {} an audification can hold.",
                Audify::MAX_SAMPLES
            ),
        )));
    }
    let chosen = k;
    let k = choose_k(chosen, top_hz, fs);
    let numbers = plain_numbers(table, time.as_deref());
    if let Some(reason) = out_of_range(k, chosen, top_hz, fs, numbers) {
        return Err(Box::new(Diagnostic::new(
            &codes::AUDIFY_K_OUT_OF_RANGE,
            reason,
        )));
    }
    let speedup = calculate(fs, count.max(1), k);
    let mut codes = match speedup.audible {
        None => vec![codes::AUDIFY_INAUDIBLE.code],
        Some(_) if speedup.band[0] < AUDIBLE[0] || speedup.band[1] > AUDIBLE[1] => {
            vec![codes::AUDIFY_PART_INAUDIBLE.code]
        }
        Some(_) => Vec::new(),
    };
    if speedup.audible.is_some() && is_short(&speedup) {
        codes.push(codes::AUDIFY_SHORT.code);
    }
    Ok(Readout {
        speedup,
        samples: count,
        series,
        codes,
    })
}

/// The `loudness` channel's constant value in dB, or SDR-23's default.
fn loudness(spec: &Value) -> Db {
    let value = spec.pointer("/channels/loudness/value");
    value
        .and_then(Value::as_f64)
        .or_else(|| value.and_then(|v| v.get("db")).and_then(Value::as_f64))
        .filter(|db| db.is_finite() && *db <= 0.0)
        .map_or(DEFAULT_LOUDNESS, Db)
}

/// Locates a refusal in the spec.
trait AtSpec {
    fn at_spec(self, at: sonarithm_core::SpecPointer) -> Self;
}

impl AtSpec for CompileError {
    fn at_spec(self, at: sonarithm_core::SpecPointer) -> Self {
        match self {
            Self::Diagnostic(diagnostic) => Self::Diagnostic(Box::new(diagnostic.at(at))),
            other => other,
        }
    }
}

#[cfg(test)]
mod tests;
