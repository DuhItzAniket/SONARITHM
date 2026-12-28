// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A compiled spec: the Score, its diagnostics, a summary for `inspect`, and a
//! deterministic text description.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Serialize;
use sonarithm_compiler::Inputs;
use sonarithm_core::score::review::ReviewOptions;
use sonarithm_core::score::{Mode, ScoreEvent, ScoreTrack, TrackRole};
use sonarithm_core::{Diagnostics, Score, Severity, TrackId};
use sonarithm_data::DataBundle;
use sonarithm_echometric::describe::{self, Described, Description, FactList, Writer};
use sonarithm_i18n::{I18nError, Localizer, SOURCE_LOCALE};
use sonarithm_sonotrace::monitor;

use crate::error::Error;

/// A successful compile: the Score IR (05 §4), the canonical spec it came from, and every
/// warning and applied default as diagnostics.
#[derive(Clone, Debug)]
pub struct Compiled {
    inner: sonarithm_compiler::Compiled,
    spec_name: String,
    /// Where the spec's relative files are, for its `instruments` (C04-T04).
    base_dir: Option<std::path::PathBuf>,
    /// What [`Compiled::describe`] needs beside the Score, when it was kept.
    inputs: Option<Arc<Inputs<DataBundle>>>,
}

impl Compiled {
    pub(crate) fn new(
        inner: sonarithm_compiler::Compiled,
        spec_name: &str,
        base_dir: Option<&std::path::Path>,
        inputs: Option<Inputs<DataBundle>>,
    ) -> Self {
        Self {
            inner,
            spec_name: spec_name.to_owned(),
            base_dir: base_dir.map(std::path::Path::to_path_buf),
            inputs: inputs.map(Arc::new),
        }
    }

    /// The spec's `instruments` entries an engine plays (C04-T04), as checked at compile
    /// time. [`prepare_instruments`](crate::prepare_instruments) reads their files.
    #[must_use]
    pub fn instruments(&self) -> &[sonarithm_core::engine::InstrumentInfo] {
        &self.inner.instruments
    }

    /// The directory the spec's relative paths start from, when it has one.
    #[must_use]
    pub fn base_dir(&self) -> Option<&std::path::Path> {
        self.base_dir.as_deref()
    }

    /// The Score.
    #[must_use]
    pub fn score(&self) -> &Score {
        &self.inner.score
    }

    /// The navigation tree built beside the Score (05 §8), when AUDAXIS is registered
    /// ([`Builder::with_navigation`](crate::Builder::with_navigation)). It is not part of
    /// the Score and never changes its hash.
    #[must_use]
    pub fn nav(&self) -> Option<&sonarithm_core::nav::NavTree> {
        self.inner.nav.as_ref()
    }

    /// What the values of `track`'s series are, for the statistics over them.
    pub(crate) fn value_kind(&self, track: &TrackId) -> sonarithm_core::query::ValueKind {
        self.inner
            .value_kinds
            .get(track)
            .copied()
            .unwrap_or_default()
    }

    /// Every analyzer's annotations, with the field each is about and the parameters that
    /// produced it (RFC-0009 §1). Not part of the Score.
    #[must_use]
    pub fn annotations(&self) -> &[sonarithm_core::engine::Annotation] {
        &self.inner.annotations
    }

    /// A copy of the Score for playback without the `excluded` data tracks: the series a
    /// listener took out (ADR-0017 "Filters and playback"; RFC-0009 §3, C05-T14; A11Y-24).
    ///
    /// Their insight markers and insight cues go with them: the cues are built again from
    /// the markers that remain, by the function the compile uses. In a Monitoring Score
    /// their `E-STREAM` earcons go too; a configured `E-ALARM` still sounds, and
    /// [`Compiled::alarm_log`] names its series. The header and every other track are the
    /// Score's own. With nothing excluded the copy is the Score, byte for byte.
    #[must_use]
    pub fn playback_score(&self, excluded: &BTreeSet<TrackId>) -> Score {
        let mut score = self.inner.score.clone();
        if excluded.is_empty() {
            return score;
        }
        score.tracks.retain(|track| !excluded.contains(&track.id));
        score.markers.retain(|marker| {
            marker
                .track
                .as_ref()
                .is_none_or(|track| !excluded.contains(track))
        });
        // Before the cues: they leave out what the soundscape still sounds.
        monitor::mute_series(&mut score, &self.monitor_events(), excluded);
        sonarithm_echometric::insights::recue(&mut score);
        score
    }

    /// What a person hears or reads for the Score's track `id`: the name of the field it plays
    /// when its ID was made from that, such as `Temp (°C)` for `Temp-C`, else the ID.
    #[must_use]
    pub fn track_name(&self, id: &str) -> String {
        let spec = serde_json::from_str::<sonarithm_spec::Spec>(&self.inner.canonical_spec).ok();
        let track = spec.and_then(|spec| spec.tracks.into_iter().find(|track| track.id == id));
        let field = track
            .and_then(|track| track.channels.pitch)
            .and_then(|pitch| pitch.field);
        sonarithm_spec::track_name(id, field.as_deref()).to_owned()
    }

    /// The text of each configured alarm that sounds in a Monitoring Score, in time order,
    /// such as `2.000 s: outlier, humidity` (A11Y-08, A11Y-24). It names the series, because
    /// an alarm sounds even when its series is left out of playback (RFC-0009 §3).
    #[must_use]
    pub fn alarm_log(&self) -> Vec<String> {
        monitor::alarm_log(&self.alarms())
    }

    /// The configured alarms that sound as `E-ALARM` in a Monitoring Score, in time order:
    /// when, which detector, which series and which row. A host that plays the Score says
    /// each one (08 §4, keyboard §11).
    #[must_use]
    pub fn alarms(&self) -> Vec<monitor::MonitorEvent> {
        let mut alarms = self.monitor_events();
        alarms.retain(|event| event.alarm);
        alarms.sort_by(|a, b| a.t.0.total_cmp(&b.t.0));
        alarms
    }

    /// The events the monitoring soundscape sounds: none in a Score without one.
    fn monitor_events(&self) -> Vec<monitor::MonitorEvent> {
        let score = &self.inner.score;
        let sounded = score
            .tracks
            .iter()
            .any(|track| track.id.as_str() == monitor::EVENTS_TRACK);
        if !sounded {
            return Vec::new();
        }
        let alarms = serde_json::from_str::<sonarithm_spec::Spec>(&self.inner.canonical_spec)
            .map(|spec| monitor::configured_alarms(&spec))
            .unwrap_or_default();
        monitor::events(score, &self.inner.annotations, &alarms)
    }

    /// The Score, consumed.
    #[must_use]
    pub fn into_score(self) -> Score {
        self.inner.score
    }

    /// Warnings and `Info` diagnostics (applied defaults with their rule IDs), in pipeline
    /// order. A successful compile has no errors.
    #[must_use]
    pub fn diagnostics(&self) -> &Diagnostics {
        &self.inner.diagnostics
    }

    /// The RFC 8785 canonical spec with defaults applied, as recorded in render manifests.
    #[must_use]
    pub fn canonical_spec(&self) -> &str {
        &self.inner.canonical_spec
    }

    /// The share of data rows in each provenance class (03 §4), as the render manifest
    /// records it, such as `{"exact": 1.0}`.
    #[must_use]
    pub fn provenance(&self) -> &BTreeMap<String, f64> {
        &self.inner.provenance
    }

    /// The keys of the experimental switches that are on (RFC-0006), sorted, such as
    /// `["lowConfidenceTimbre"]`.
    #[must_use]
    pub fn experiments(&self) -> &[String] {
        &self.inner.experiments
    }

    /// The spec's name in messages, such as `temps.spec.json`.
    #[must_use]
    pub fn spec_name(&self) -> &str {
        &self.spec_name
    }

    /// The canonical Score hash (ADR-0013), as lowercase hex.
    ///
    /// # Errors
    ///
    /// [`Error::Canonical`] if the Score holds a non-finite number, which the compiler's
    /// invariants rule out.
    pub fn score_hash(&self) -> Result<String, Error> {
        self.inner
            .score
            .canonical_hash()
            .map(|hash| hash.to_string())
            .map_err(|err| Error::Canonical(err.to_string()))
    }

    /// The Score's review form: rounded, sorted JSON for snapshots and diffs (05 §4.3). It
    /// never replaces [`Compiled::score_hash`].
    #[must_use]
    pub fn review_json(&self) -> String {
        self.inner.score.review_json(&ReviewOptions::default())
    }

    /// What `sonarithm inspect` prints: the header, one line of facts per track, and the
    /// diagnostic counts.
    #[must_use]
    pub fn summary(&self) -> Summary {
        let score = &self.inner.score;
        let header = &score.header;
        let mut counts = DiagnosticCounts::default();
        for diagnostic in &self.inner.diagnostics {
            match diagnostic.severity {
                Severity::Error => counts.errors += 1,
                Severity::Warning => counts.warnings += 1,
                Severity::Info => counts.info += 1,
            }
        }
        Summary {
            spec: self.spec_name.clone(),
            spec_version: header.spec_version.to_string(),
            ir_version: header.ir_version,
            mode: header.mode,
            seed: header.seed,
            duration_s: micro(header.duration.0),
            spec_hash: header.spec_hash.to_string(),
            data_fingerprint: header.data_fingerprint.to_string(),
            score_hash: self.score_hash().ok(),
            engines: header
                .engines
                .iter()
                .map(|(id, version)| (id.to_string(), version.0.clone()))
                .collect(),
            tracks: score.tracks.iter().map(TrackSummary::of).collect(),
            markers: score.markers.len(),
            diagnostics: counts,
        }
    }

    /// The description of the sonification in English: L1, what is encoded and how, and L2,
    /// the statistics and trends of the data after the spec's transforms (A11Y-02; Lundgard
    /// & Satyanarayan 2021), at the levels `analysis.describe.levels` asks for. The same
    /// compile always gives the same text; its wording may change between versions.
    ///
    /// It is worded from [`Compiled::facts`] alone. Values that are not `exact`, `vector` or
    /// `user_edited` are never stated without saying what they are (03 §4 rule 3). When the
    /// data were not kept ([`Compiled::keeps_data`]) there is no L2.
    #[must_use]
    pub fn describe(&self) -> Description {
        Localizer::new(SOURCE_LOCALE)
            .and_then(|localizer| self.describe_in(&localizer))
            // The catalogue tests rule this out; if it happens, it is said, not hidden.
            .unwrap_or_else(|err| Description::new(vec![err.to_string()], Vec::new()))
    }

    /// [`Compiled::describe`] in the locale of `localizer`.
    ///
    /// # Errors
    ///
    /// [`I18nError`] when a message is missing from the catalogue or cannot be formatted.
    pub fn describe_in(&self, localizer: &Localizer) -> Result<Description, I18nError> {
        self.with_described(|described| {
            Writer::new(localizer).describe(&describe::facts(described), &described.levels())
        })
        .unwrap_or_else(|| Ok(Description::default()))
    }

    /// Everything a description may say, as data: each fact with its numbers, the rows it
    /// cites, whether it rests on estimates, and the thresholds behind it (10 §4). It has
    /// every level, whatever `analysis.describe.levels` asks for.
    ///
    /// **Experimental:** the format `sonarithm-facts/0` may change until phase D04 has used
    /// it. Rows are counted from 0; the app's table counts from 1.
    #[must_use]
    pub fn facts(&self) -> FactList {
        self.with_described(describe::facts)
            .unwrap_or_else(|| FactList::new(Vec::new()))
    }

    /// Whether the data were kept for [`Compiled::describe`] and [`Compiled::facts`]: always,
    /// except in a window of a live stream and in compiles by a
    /// [`Builder::without_data`](crate::Builder::without_data) build.
    #[must_use]
    pub const fn keeps_data(&self) -> bool {
        self.inputs.is_some()
    }

    /// `None` only if the canonical spec did not parse, which a compile rules out.
    fn with_described<T>(&self, then: impl FnOnce(&Described<'_>) -> T) -> Option<T> {
        let kept = self.inputs.as_deref();
        let fields = kept.map(Inputs::analyzed_fields).unwrap_or_default();
        // Without the inputs, the spec as it was before its template was expanded.
        let parsed = match kept {
            Some(_) => None,
            None => sonarithm_spec::parse(&self.inner.canonical_spec).ok(),
        };
        Some(then(&Described {
            spec: kept.map(|kept| &kept.spec).or(parsed.as_ref())?,
            title: &self.spec_name,
            score: &self.inner.score,
            data: kept.map(|kept| &kept.data),
            annotations: &self.inner.annotations,
            fields: &fields,
            experiments: &self.inner.experiments,
        }))
    }
}

/// Microsecond resolution, as in the review form.
fn micro(seconds: f64) -> f64 {
    (seconds * 1e6).round() / 1e6
}

/// Hundredths of a hertz.
fn centi(hz: f64) -> f64 {
    (hz * 100.0).round() / 100.0
}

/// When a track's first event starts and its last ends.
fn span(track: &ScoreTrack) -> Option<(f64, f64)> {
    let mut start = f64::INFINITY;
    let mut end = f64::NEG_INFINITY;
    for event in &track.events {
        let (from, to) = match event {
            ScoreEvent::Note(note) => (note.t.0, note.t.0 + note.dur.0),
            ScoreEvent::Glide(glide) => (glide.t0.0, glide.t1.0),
            ScoreEvent::Audify(audify) => (audify.t.0, audify.t.0 + audify.duration().0),
            other => (other.start().0, other.start().0),
        };
        start = start.min(from);
        end = end.max(to);
    }
    (start <= end).then_some((start, end))
}

#[derive(Default)]
struct EventCounts {
    notes: usize,
    glides: usize,
    earcons: usize,
    speech: usize,
    audifications: usize,
    estimated: usize,
}

impl EventCounts {
    fn of(track: &ScoreTrack) -> Self {
        let mut counts = Self::default();
        for event in &track.events {
            match event {
                ScoreEvent::Note(note) => {
                    counts.notes += 1;
                    if note.conf.is_some_and(|conf| f32::from(conf) < 1.0) {
                        counts.estimated += 1;
                    }
                }
                ScoreEvent::Glide(_) => counts.glides += 1,
                ScoreEvent::Earcon(_) => counts.earcons += 1,
                ScoreEvent::Speech(_) => counts.speech += 1,
                ScoreEvent::Audify(_) => counts.audifications += 1,
                _ => {}
            }
        }
        counts
    }
}

/// The facts `sonarithm inspect` prints. Field names are stable in `--json` output.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Summary {
    /// The spec's name, such as `temps.spec.json`.
    pub spec: String,
    /// The spec language version.
    pub spec_version: String,
    /// The Score IR version.
    pub ir_version: u32,
    /// The mode (SDR-36).
    pub mode: Mode,
    /// The seed of every random stream (SDR-02).
    pub seed: u64,
    /// Total length in seconds, to the microsecond.
    pub duration_s: f64,
    /// SHA-256 of the canonical spec.
    pub spec_hash: String,
    /// SHA-256 fingerprint of the data.
    pub data_fingerprint: String,
    /// The canonical Score hash; `None` only for a Score with a non-finite number.
    pub score_hash: Option<String>,
    /// The engines that contributed, with their versions.
    pub engines: BTreeMap<String, String>,
    /// One entry per track, in Score order.
    pub tracks: Vec<TrackSummary>,
    /// The number of markers (insights, landmarks, sections).
    pub markers: usize,
    /// How many diagnostics of each severity the compile reported.
    pub diagnostics: DiagnosticCounts,
}

/// One track in a [`Summary`].
#[derive(Clone, Debug, PartialEq, Serialize)]
#[non_exhaustive]
pub struct TrackSummary {
    /// The track ID.
    pub id: String,
    /// What the track carries.
    pub role: TrackRole,
    /// The engine that produced it.
    pub engine: String,
    /// The instrument that plays it.
    pub instrument: String,
    /// All events.
    pub events: usize,
    /// Notes.
    pub notes: usize,
    /// Glides.
    pub glides: usize,
    /// Earcons.
    pub earcons: usize,
    /// Speech events.
    pub speech: usize,
    /// Audified series (C03-T05); left out of `--json` when there are none.
    #[serde(skip_serializing_if = "is_zero")]
    pub audifications: usize,
    /// Notes from estimated data (confidence below 1, 03 §4).
    pub estimated: usize,
    /// When the first event starts, in seconds.
    pub start_s: Option<f64>,
    /// When the last event ends, in seconds.
    pub end_s: Option<f64>,
    /// The resolved pitch range in hertz, low to high, to 0.01 Hz.
    pub pitch_range_hz: Option<[f64; 2]>,
    /// Track gain in dB.
    pub gain_db: f64,
    /// Stereo position, −1 (left) to 1 (right).
    pub pan: f64,
}

impl TrackSummary {
    fn of(track: &ScoreTrack) -> Self {
        let counts = EventCounts::of(track);
        let span = span(track);
        Self {
            id: track.id.to_string(),
            role: track.role,
            engine: track.engine.to_string(),
            instrument: track.instrument.0.clone(),
            events: track.events.len(),
            notes: counts.notes,
            glides: counts.glides,
            earcons: counts.earcons,
            speech: counts.speech,
            audifications: counts.audifications,
            estimated: counts.estimated,
            start_s: span.map(|(start, _)| micro(start)),
            end_s: span.map(|(_, end)| micro(end)),
            pitch_range_hz: track
                .pitch_range
                .map(|range| [centi(range.low.to_hz().0), centi(range.high.to_hz().0)]),
            gain_db: track.gain.0,
            pan: track.pan.0,
        }
    }
}

/// For `skip_serializing_if`.
#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes the field by reference; the lint may or may not fire on it"
)]
const fn is_zero(count: &usize) -> bool {
    *count == 0
}

/// Diagnostic counts by severity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct DiagnosticCounts {
    /// Errors (none after a successful compile).
    pub errors: usize,
    /// Warnings.
    pub warnings: usize,
    /// `Info` diagnostics: applied defaults and automatic choices.
    pub info: usize,
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::print_stdout,
        reason = "a measurement prints its result"
    )]

    use std::fmt::Write as _;

    use arrow_array::RecordBatch;
    use sonarithm_data::{DataBundle, Table};

    use crate::{Datasets, Format, ReadOptions, Sonarithm, Spec};

    fn bytes(data: &DataBundle) -> usize {
        data.tables()
            .iter()
            .flat_map(Table::batches)
            .map(RecordBatch::get_array_memory_size)
            .sum()
    }

    /// The memory that keeping the data costs, once: 1 million rows of two numbers, and a
    /// filter that keeps all of them, so that its table is as large as the source's. Run
    /// with `--ignored --nocapture`; the result is in 07 ECHOMETRIC.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn measure_the_data_a_transformed_compile_keeps() {
        let mut csv = String::from("x,y\n");
        for x in 0..1_000_000_u32 {
            writeln!(csv, "{x},{}", f64::from(x % 1000) * 0.5).unwrap();
        }
        let options = ReadOptions::default();
        let loaded = crate::read_bytes(csv.as_bytes(), Format::Csv, "big.csv", &options).unwrap();
        drop(csv);
        let source = bytes(&loaded.bundle);
        let spec = Spec::from_json_str(
            r#"{ "specVersion": "0.4",
              "data": { "source": { "kind": "dataset", "id": "main" } },
              "transform": [{ "op": "filter", "expr": "x >= 0" }],
              "substrate": { "time": { "field": "x", "pace": { "duration": { "s": 60 } } } },
              "tracks": [{ "id": "y", "mark": "glide",
                "channels": { "pitch": { "field": "y" } } }] }"#,
        )
        .unwrap();
        let compiled = Sonarithm::new()
            .compile_with(&spec, &Datasets::new().with("main", loaded.bundle))
            .unwrap();
        let kept = bytes(&compiled.inputs.as_ref().unwrap().data);
        println!("source: {source} bytes; kept beside it: {kept} bytes");
    }
}
