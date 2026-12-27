// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The Erie importer (SDR-05; 04 §9): the subset of A06, broadened in C05.
//!
//! [Erie](https://see-mike-out.github.io/erie-documentation) (Kim, Kim & Hullman, CHI 2024)
//! is a declarative sonification grammar. This importer turns an Erie spec into SONARITHM
//! spec v0.1 JSON. It was written from Erie's published documentation; no Erie source code
//! was used.
//!
//! **Every construct is accounted for.** A construct that maps exactly is imported. One
//! that maps only approximately is imported and reported as [`Outcome::Approximated`]; one
//! with no v0.1 equivalent is left out and reported as [`Outcome::Unmapped`], with its JSON
//! pointer in the Erie spec (04 §9: importers never drop a construct silently).
//!
//! **Show the report.** No command, binding or app screen calls this importer yet. One that
//! does must show the report's warnings to the user, not only log them: an instrument
//! SONARITHM lacks is replaced by the mallet, and the report is the only place that says so
//! (`SNR-ENG-080`).
//!
//! | Erie | SONARITHM v0.1 |
//! |---|---|
//! | `title`, `description` | `name`, `description` |
//! | `data.values`, `data.url`, `data.name` + `datasets` | `data.source` `inline` or `file` (network URLs are not read, ADR-0012) |
//! | `transform`: `filter`, `calculate`, `aggregate`, `bin` | `filter`, `derive`, `aggregate`, `bin`; expressions are translated from JavaScript (approximated); variances and standard deviations are derived from means |
//! | `aggregate`, `bin` in a channel | the same transforms, and the field they make |
//! | `tone.type`, `tone.continued` | `instrument` (a name SONARITHM lacks becomes `mallet`, reported as unmapped); `mark` `glide` (continued) or `tone` |
//! | `time` (absolute with `length` and a `domain`, relative with `band`) | `substrate.time` field and pace |
//! | `time2` | `duration`, from the interval's length |
//! | `time.tick` | `context.ticks` `every`, on the time axis |
//! | `config.timeUnit` in beats | seconds |
//! | `pitch`, `detune` | `pitch` (Hz ranges, note names converted; detune as cents) |
//! | `duration`, `tapCount`, `tapSpeed` | `duration`, `taps` (1–8) |
//! | `loudness` (gain) | `loudness` (dB) |
//! | `pan`, `panX` | `pan` |
//! | `timbre` | `timbre` |
//! | `scale.type`, `scale.times` | the scale types `log`, `symlog`, `sqrt` and `pow`; a linear scale |
//! | `repeat` by sequence, by overlay | one spec per value; one track per value with a `filter` |
//! | `fold` whose names a `repeat` runs over | one part per folded field, without a transform |
//! | `overlay` with one dataset | one spec with one track per stream |
//! | `sequence`, or `overlay` with several datasets | one spec per stream, with the composition reported |
//!
//! Data written in the Erie spec is read while importing, because some constructs need to know
//! it (`probe`); data in a file is not, and the report says what that costs.
//!
//! Field `type`s become `data.fields` types and `scale.title` becomes the field `label`.

#![allow(
    clippy::float_cmp,
    reason = "a range or domain whose two ends are exactly equal is empty; the importer tests exactly that"
)]

mod probe;
mod repeat;
mod shorthand;
#[cfg(test)]
mod tests;
mod transforms;

use std::collections::BTreeMap;
use std::fmt;

use serde_json::{Map, Value, json};
use sonarithm_core::math;

use probe::{Probe, col, extent};
use transforms::{Steps, origin, transforms};

/// How the imported specs play together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Composition {
    /// One stream: one spec with one track.
    Single,
    /// Streams at the same time. With one dataset they are tracks of one spec (tracks
    /// overlay by default, 04 §5.2); otherwise one spec each, to be played together.
    Overlay,
    /// Streams one after another: one spec each, in order. Spec v0.1 has no sequential
    /// composition.
    Sequence,
}

/// What became of one Erie construct.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    /// Imported with a change of meaning the note describes.
    Approximated,
    /// Not imported: spec v0.1 has no equivalent.
    Unmapped,
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Approximated => "approximated",
            Self::Unmapped => "unmapped",
        })
    }
}

/// One report line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportEntry {
    /// JSON pointer to the construct in the Erie spec.
    pub pointer: String,
    /// The construct, such as `encoding.time2` or `transform.fold`.
    pub construct: String,
    /// What became of it.
    pub outcome: Outcome,
    /// Why, and what the user can do.
    pub note: String,
}

impl fmt::Display for ReportEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} at {}: {}",
            self.outcome, self.construct, self.pointer, self.note
        )
    }
}

/// Everything the importer could not map exactly, in the order it met it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    entries: Vec<ReportEntry>,
}

impl ImportReport {
    /// The entries, in spec order.
    #[must_use]
    pub fn entries(&self) -> &[ReportEntry] {
        &self.entries
    }

    /// The entries with `outcome`.
    pub fn with(&self, outcome: Outcome) -> impl Iterator<Item = &ReportEntry> {
        self.entries.iter().filter(move |e| e.outcome == outcome)
    }

    /// Whether everything mapped exactly.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Adds an entry once: the parts of a `repeat` read the same constructs again.
    fn push(&mut self, pointer: &Ptr, construct: &str, outcome: Outcome, note: impl Into<String>) {
        let entry = ReportEntry {
            pointer: pointer.0.clone(),
            construct: construct.to_owned(),
            outcome,
            note: note.into(),
        };
        if !self.entries.contains(&entry) {
            self.entries.push(entry);
        }
    }

    fn unmapped(&mut self, pointer: &Ptr, construct: &str, note: impl Into<String>) {
        self.push(pointer, construct, Outcome::Unmapped, note);
    }

    fn approximated(&mut self, pointer: &Ptr, construct: &str, note: impl Into<String>) {
        self.push(pointer, construct, Outcome::Approximated, note);
    }
}

/// The result of an import.
#[derive(Clone, Debug, PartialEq)]
pub struct ErieImport {
    /// SONARITHM spec v0.1 documents, in play order.
    pub specs: Vec<Value>,
    /// How the specs play together.
    pub composition: Composition,
    /// What was approximated or left out.
    pub report: ImportReport,
}

/// Why nothing could be imported.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ImportError {
    /// The text is not JSON.
    #[error("the Erie spec is not valid JSON: {0}")]
    Json(String),
    /// The document is not a JSON object.
    #[error("an Erie spec is a JSON object")]
    NotAnObject,
    /// A stream has no data SONARITHM can read.
    #[error("stream at {pointer} has no data that spec v0.1 can read: {reason}")]
    NoData {
        /// The stream's JSON pointer.
        pointer: String,
        /// Why.
        reason: String,
    },
    /// A `sequence` or `overlay` is not a non-empty array of streams.
    #[error("`{0}` must be a non-empty array of streams")]
    NoStreams(&'static str),
}

/// Imports an Erie spec given as JSON text.
///
/// # Errors
///
/// An [`ImportError`] when the text is not a JSON object or a stream has no usable data.
pub fn import(text: &str) -> Result<ErieImport, ImportError> {
    let value: Value = serde_json::from_str(text).map_err(|e| ImportError::Json(e.to_string()))?;
    import_value(&value)
}

/// Imports an Erie spec.
///
/// # Errors
///
/// As for [`import`].
pub fn import_value(erie: &Value) -> Result<ErieImport, ImportError> {
    let root = erie.as_object().ok_or(ImportError::NotAnObject)?;
    let mut report = ImportReport::default();
    let at = Ptr::root();
    let datasets = datasets(root, &at, &mut report);
    for (key, _) in root {
        if !ROOT_KEYS.contains(&key.as_str()) && !STREAM_KEYS.contains(&key.as_str()) {
            report.unmapped(&at.key(key), key, "not an Erie key this importer knows");
        }
    }
    unmapped_root(root, &at, &mut report);
    let composite = ["overlay", "sequence"]
        .into_iter()
        .find(|key| root.contains_key(*key));
    let (specs, composition) = match composite {
        None => {
            let stream = shorthand::write_out(root, None, &at, &mut report);
            unit(&stream, None, 0, &datasets, &at, &mut report)?
        }
        Some(key) => {
            let items = root
                .get(key)
                .and_then(Value::as_array)
                .filter(|items| !items.is_empty())
                .ok_or(ImportError::NoStreams(if key == "overlay" {
                    "overlay"
                } else {
                    "sequence"
                }))?;
            if root.contains_key("overlay") && root.contains_key("sequence") {
                report.unmapped(
                    &at.key("sequence"),
                    "sequence",
                    "a spec with both `overlay` and `sequence` is imported as its overlay only",
                );
            }
            composite_specs(root, key, items, &datasets, &at, &mut report)?
        }
    };
    Ok(ErieImport {
        specs,
        composition,
        report,
    })
}

/// Top-level keys of a composite spec besides the stream keys.
const ROOT_KEYS: &[&str] = &["datasets", "overlay", "sequence"];

/// Keys of a stream (Erie documentation, "Stream").
const STREAM_KEYS: &[&str] = &[
    "name",
    "title",
    "description",
    "data",
    "transform",
    "tone",
    "encoding",
    "tick",
    "sampling",
    "synth",
    "wave",
    "config",
    "ordering",
];

/// A JSON pointer into the Erie spec.
#[derive(Clone, Debug)]
struct Ptr(String);

impl Ptr {
    fn root() -> Self {
        Self(String::new())
    }

    fn key(&self, key: &str) -> Self {
        Self(format!(
            "{}/{}",
            self.0,
            key.replace('~', "~0").replace('/', "~1")
        ))
    }

    fn index(&self, index: usize) -> Self {
        Self(format!("{}/{index}", self.0))
    }
}

/// The specs of one stream that carries its own data: one, or several when it repeats by
/// sequence.
fn unit(
    stream: &Map<String, Value>,
    root: Option<&Map<String, Value>>,
    index: usize,
    datasets: &BTreeMap<String, Value>,
    at: &Ptr,
    report: &mut ImportReport,
) -> Result<(Vec<Value>, Composition), ImportError> {
    let Some(repeat) = repeat::expand(stream, datasets, at, report)? else {
        let read = Stream::read(stream, root, index, at, report);
        let spec = build(stream, &[&read], None, datasets, at, report)?;
        return Ok((vec![spec], Composition::Single));
    };
    let mut streams = Vec::new();
    for turn in &repeat.turns {
        for (i, part) in turn.parts.iter().enumerate() {
            let index = if turn.parts.len() > 1 { i } else { index };
            let mut read = Stream::read(&part.stream, root, index, at, report);
            if let Some(filter) = &part.filter {
                read.track
                    .insert("filter".to_owned(), json!({ "expr": filter }));
            }
            streams.push(read);
        }
    }
    repeat.share_scales(&mut streams, report);
    let mut specs = Vec::new();
    let mut rest = streams.iter();
    for turn in &repeat.turns {
        let tracks: Vec<&Stream> = rest.by_ref().take(turn.parts.len()).collect();
        // Every part has the stream's own data and the transforms before a fold.
        let mut context = turn.parts[0].stream.clone();
        if !turn.label.is_empty() {
            let title = match stream.get("title").and_then(Value::as_str) {
                Some(title) => format!("{title}: {}", turn.label),
                None => turn.label.clone(),
            };
            context.insert("title".to_owned(), json!(title));
        }
        let spec = build(
            &context,
            &tracks,
            turn.filter.as_deref(),
            datasets,
            at,
            report,
        )?;
        specs.push(spec);
    }
    let composition = if repeat.in_sequence {
        Composition::Sequence
    } else {
        Composition::Overlay
    };
    Ok((specs, composition))
}

/// Whether the stream's tone is continued.
fn is_continued(stream: &Map<String, Value>) -> bool {
    stream
        .get("tone")
        .and_then(|tone| tone.get("continued"))
        .and_then(Value::as_bool)
        == Some(true)
}

/// Reports the top-level keys that configure players or instruments.
fn unmapped_root(root: &Map<String, Value>, at: &Ptr, report: &mut ImportReport) {
    for (key, note) in [
        (
            "sampling",
            "the samples are not imported; the tone that names them says what plays instead",
        ),
        (
            "synth",
            "synth definitions are not imported; the tone that names one says what plays instead",
        ),
        (
            "wave",
            "periodic-wave definitions are not imported; the tone that names one says what plays instead",
        ),
        (
            "ordering",
            "stream ordering has no v0.1 equivalent; streams keep their spec order",
        ),
        (
            "tick",
            "a tick's `interval` is imported where a `time` channel names it; its pitch, length and loudness are SONARITHM's (SDR-16)",
        ),
    ] {
        if root.contains_key(key) {
            report.unmapped(&at.key(key), key, note);
        }
    }
    if let Some(config) = root.get("config").and_then(Value::as_object) {
        for key in config.keys() {
            // Times in beats are written out as seconds, which reports itself.
            if key == "timeUnit" {
                continue;
            }
            report.unmapped(
                &at.key("config").key(key),
                &format!("config.{key}"),
                "player configuration (speech, scale announcements, time units) has no v0.1 equivalent; the spoken legend follows SDR-18",
            );
        }
    }
}

/// Named datasets: `datasets: [{ name, url | values }]`.
fn datasets(
    root: &Map<String, Value>,
    at: &Ptr,
    report: &mut ImportReport,
) -> BTreeMap<String, Value> {
    let mut named = BTreeMap::new();
    let Some(list) = root.get("datasets") else {
        return named;
    };
    let at = at.key("datasets");
    let Some(list) = list.as_array() else {
        report.unmapped(&at, "datasets", "`datasets` is not an array");
        return named;
    };
    for (i, dataset) in list.iter().enumerate() {
        match dataset.get("name").and_then(Value::as_str) {
            Some(name) => {
                named.insert(name.to_owned(), dataset.clone());
            }
            None => report.unmapped(&at.index(i), "datasets[]", "a dataset without a `name`"),
        }
    }
    named
}

/// The streams of an `overlay` or `sequence`.
fn composite_specs(
    root: &Map<String, Value>,
    key: &str,
    items: &[Value],
    datasets: &BTreeMap<String, Value>,
    at: &Ptr,
    report: &mut ImportReport,
) -> Result<(Vec<Value>, Composition), ImportError> {
    let list_at = at.key(key);
    let mut streams = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let item_at = list_at.index(i);
        let Some(object) = item.as_object() else {
            report.unmapped(&item_at, key, "a stream that is not an object");
            continue;
        };
        for item_key in object.keys() {
            if !STREAM_KEYS.contains(&item_key.as_str()) {
                report.unmapped(
                    &item_at.key(item_key),
                    item_key,
                    "not an Erie stream key this importer knows",
                );
            }
        }
        unmapped_root(object, &item_at, report);
        let stream = shorthand::write_out(object, Some(root), &item_at, report);
        streams.push((i, stream, item_at));
    }
    if streams.is_empty() {
        return Err(ImportError::NoStreams(if key == "overlay" {
            "overlay"
        } else {
            "sequence"
        }));
    }
    let shared = streams
        .iter()
        .all(|(_, stream, _)| !stream.contains_key("data") && !stream.contains_key("transform"));
    if key == "overlay" {
        for (_, stream, item_at) in &mut streams {
            let encoding = stream.get_mut("encoding").and_then(Value::as_object_mut);
            if encoding.is_some_and(|e| e.remove("repeat").is_some()) {
                report.unmapped(
                    &item_at.key("encoding").key("repeat"),
                    "encoding.repeat",
                    "Erie does not repeat a stream inside an overlay",
                );
            }
        }
    }
    if key == "overlay" && shared {
        let read: Vec<Stream> = streams
            .iter()
            .map(|(i, stream, item_at)| Stream::read(stream, Some(root), *i, item_at, report))
            .collect();
        let read: Vec<&Stream> = read.iter().collect();
        let spec = build(root, &read, None, datasets, at, report)?;
        return Ok((vec![spec], Composition::Overlay));
    }
    let composition = if key == "overlay" {
        report.approximated(
            &list_at,
            "overlay",
            "the streams use different data or transforms, and a v0.1 spec has one dataset; each stream is imported as its own spec, to be played together",
        );
        Composition::Overlay
    } else {
        report.approximated(
            &list_at,
            "sequence",
            "spec v0.1 has no sequential composition; each stream is imported as its own spec, to be played in order",
        );
        Composition::Sequence
    };
    let mut specs = Vec::new();
    for (i, stream, item_at) in &streams {
        let mut context = stream.clone();
        for shared_key in ["data", "transform", "title", "description"] {
            if !context.contains_key(shared_key)
                && let Some(value) = root.get(shared_key)
            {
                context.insert(shared_key.to_owned(), value.clone());
            }
        }
        let (imported, _) = unit(&context, Some(root), *i, datasets, item_at, report)?;
        specs.extend(imported);
    }
    Ok((specs, composition))
}

/// One Erie stream, read into a SONARITHM track and its time mapping.
struct Stream {
    track: Map<String, Value>,
    time: Option<Time>,
    /// The field of `time2`, where tones end.
    time2: Option<(String, Ptr)>,
    /// The fields the channels read, with where they are named.
    read_at: Vec<(String, Ptr)>,
    /// Field name → (type, label), from channel `type`s and `scale.title`s.
    fields: BTreeMap<String, Map<String, Value>>,
    /// The instruments the Erie spec defines, in the stream or at its root, by name, with
    /// what defines each.
    defined: BTreeMap<String, &'static str>,
}

/// An Erie `time` channel.
#[derive(Clone, Debug, PartialEq)]
struct Time {
    field: Option<String>,
    timing: Timing,
    /// The interval of the tick, in seconds.
    tick: Option<f64>,
    at: String,
}

impl Time {
    /// Whether tones lie at their time value, not one after another.
    fn is_absolute(&self) -> bool {
        matches!(self.timing, Timing::Absolute { .. })
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Timing {
    /// Positions proportional to the field: its `domain` over `length` seconds.
    Absolute {
        length: Option<f64>,
        domain: Option<[f64; 2]>,
    },
    /// One tone after another, each `band` seconds.
    Relative { band: Option<f64> },
}

impl Stream {
    /// A channel of the track.
    fn channel(&self, name: &str) -> Option<&Map<String, Value>> {
        self.track.get("channels")?.get(name)?.as_object()
    }

    fn channel_mut(&mut self, name: &str) -> Option<&mut Map<String, Value>> {
        self.track
            .get_mut("channels")?
            .get_mut(name)?
            .as_object_mut()
    }

    fn read(
        stream: &Map<String, Value>,
        root: Option<&Map<String, Value>>,
        index: usize,
        at: &Ptr,
        report: &mut ImportReport,
    ) -> Self {
        let mut out = Self {
            track: Map::new(),
            time: None,
            time2: None,
            read_at: Vec::new(),
            fields: BTreeMap::new(),
            defined: [root, Some(stream)]
                .into_iter()
                .flatten()
                .flat_map(defined)
                .collect(),
        };
        let name = stream
            .get("name")
            .and_then(Value::as_str)
            .or_else(|| root.is_none().then_some("y"));
        out.track
            .insert("id".to_owned(), json!(track_id(name, index)));
        let continued = out.tone(stream.get("tone"), &at.key("tone"), report);
        out.track.insert(
            "mark".to_owned(),
            json!(if continued { "glide" } else { "tone" }),
        );
        let encoding_at = at.key("encoding");
        let mut channels = Map::new();
        match stream.get("encoding").and_then(Value::as_object) {
            Some(encoding) => {
                out.encoding(encoding, continued, &encoding_at, &mut channels, report);
            }
            None => report.unmapped(
                &encoding_at,
                "encoding",
                "the stream has no encoding; its track has no channels",
            ),
        }
        out.track
            .insert("channels".to_owned(), Value::Object(channels));
        out
    }

    /// `tone`: the instrument and whether the tone is continued; returns `continued`.
    fn tone(&mut self, tone: Option<&Value>, at: &Ptr, report: &mut ImportReport) -> bool {
        let Some(tone) = tone.and_then(Value::as_object) else {
            return false;
        };
        let continued = tone.get("continued").and_then(Value::as_bool) == Some(true);
        for (key, value) in tone {
            match key.as_str() {
                "continued" => {}
                "type" => match value.as_str() {
                    Some(kind) => {
                        let name = self.instrument(kind, &at.key("type"), "tone.type", report);
                        self.track.insert("instrument".to_owned(), json!(name));
                    }
                    None => report.unmapped(
                        &at.key("type"),
                        "tone.type",
                        "an inline instrument definition is not imported; the default instrument, `mallet`, plays",
                    ),
                },
                "filter" => report.unmapped(
                    &at.key("filter"),
                    "tone.filter",
                    "audio filters on tones have no v0.1 equivalent",
                ),
                other => report.unmapped(
                    &at.key(other),
                    &format!("tone.{other}"),
                    "no v0.1 equivalent (streaming base tones arrive with SONOTRACE, B06)",
                ),
            }
        }
        continued
    }

    fn encoding(
        &mut self,
        encoding: &Map<String, Value>,
        continued: bool,
        at: &Ptr,
        channels: &mut Map<String, Value>,
        report: &mut ImportReport,
    ) {
        for (name, spec) in encoding {
            let channel_at = at.key(name);
            let Some(spec) = spec.as_object() else {
                report.unmapped(&channel_at, name, "a channel that is not an object");
                continue;
            };
            let channel_at = origin(spec).unwrap_or(channel_at);
            match name.as_str() {
                "time" => self.time = Some(self.time(spec, &channel_at, report)),
                "pitch" => {
                    let channel = self.pitch(spec, &channel_at, report);
                    channels.insert("pitch".to_owned(), channel);
                }
                "detune" => {
                    if encoding.contains_key("pitch") {
                        report.unmapped(
                            &channel_at,
                            "encoding.detune",
                            "the stream also maps pitch; detune is left out",
                        );
                    } else {
                        let channel = self.detune(spec, &channel_at, report);
                        channels.insert("pitch".to_owned(), channel);
                    }
                }
                "duration" if continued => report.unmapped(
                    &channel_at,
                    "encoding.duration",
                    "durations apply to discrete tones only, and this tone is continued",
                ),
                "duration" => {
                    let channel = self.duration(spec, &channel_at, report);
                    channels.insert("duration".to_owned(), channel);
                }
                "tapCount" | "tapSpeed" if continued => report.unmapped(
                    &channel_at,
                    &format!("encoding.{name}"),
                    "taps apply to discrete tones only, and this tone is continued",
                ),
                "tapCount" => {
                    let channel = self.taps(spec, Taps::Count, &channel_at, report);
                    channels.insert("taps".to_owned(), channel);
                }
                "tapSpeed" if encoding.contains_key("tapCount") => report.unmapped(
                    &channel_at,
                    "encoding.tapSpeed",
                    "the stream also maps tapCount, which sets the number of taps; tap speed is the renderer's",
                ),
                "tapSpeed" => {
                    let band = spec
                        .get("scale")
                        .and_then(|s| s.get("band"))
                        .and_then(Value::as_f64);
                    let channel = self.taps(spec, Taps::Speed { band }, &channel_at, report);
                    channels.insert("taps".to_owned(), channel);
                }
                "loudness" => {
                    let channel = self.loudness(spec, &channel_at, report);
                    channels.insert("loudness".to_owned(), channel);
                }
                "pan" | "panX" => {
                    if name == "panX" && encoding.contains_key("pan") {
                        report.unmapped(&channel_at, "encoding.panX", "`pan` is used instead");
                    } else {
                        let channel = self.pan(spec, &channel_at, report);
                        channels.insert("pan".to_owned(), channel);
                    }
                }
                "timbre" => {
                    let channel = self.timbre(spec, &channel_at, report);
                    channels.insert("timbre".to_owned(), channel);
                }
                // Imported with the pace, which gives its length in seconds.
                "time2" => {
                    self.time2 = spec
                        .get("field")
                        .and_then(Value::as_str)
                        .map(|field| (field.to_owned(), channel_at));
                }
                "panY" | "panZ" | "panRadius" | "panPolar" | "panAzimuth" => report.unmapped(
                    &channel_at,
                    &format!("encoding.{name}"),
                    "3D spatial positions arrive with spatial audio (D03); v0.1 has stereo pan only",
                ),
                "speechBefore" | "speechAfter" => report.unmapped(
                    &channel_at,
                    &format!("encoding.{name}"),
                    "per-tone speech has no v0.1 channel; spoken legends come from `context.legend` (SDR-18)",
                ),
                // Expanded, or reported, before the stream is read.
                "repeat" => {}
                other => report.unmapped(
                    &channel_at,
                    &format!("encoding.{other}"),
                    "no v0.1 channel (modulation, harmonicity and post-reverb arrive with AXONOTE instruments, C04)",
                ),
            }
        }
    }

    /// The channel parts every Erie channel shares: `field` and `type`, plus the keys spec
    /// v0.1 cannot express.
    fn field(
        &mut self,
        spec: &Map<String, Value>,
        at: &Ptr,
        name: &str,
        report: &mut ImportReport,
    ) -> Option<String> {
        for (key, note) in [
            (
                "aggregate",
                "inline aggregation is imported for one function per channel out of count, valid, sum, mean, median, min, max, variance, stdev and the quantiles 0, 0.5 and 1, and only when every aggregated channel has one",
            ),
            ("bin", "a bin needs a `field`, and is `true` or an object"),
            ("condition", "conditional values have no v0.1 equivalent"),
            (
                "format",
                "number and date formats for announcements have no v0.1 equivalent",
            ),
            (
                "formatType",
                "number and date formats for announcements have no v0.1 equivalent",
            ),
            (
                "ramp",
                "per-channel ramps are not imported; glides interpolate linearly",
            ),
            ("speech", "per-channel speech has no v0.1 equivalent"),
        ] {
            if spec.contains_key(key) {
                report.unmapped(&at.key(key), &format!("encoding.{name}.{key}"), note);
            }
        }
        let field = spec.get("field")?;
        let Some(field) = field.as_str() else {
            report.unmapped(
                &at.key("field"),
                &format!("encoding.{name}.field"),
                "a list of fields is not supported",
            );
            return None;
        };
        self.read_at.push((field.to_owned(), at.key("field")));
        let entry = self.fields.entry(field.to_owned()).or_default();
        if let Some(kind) = spec.get("type").and_then(Value::as_str) {
            if ["quantitative", "temporal", "ordinal", "nominal"].contains(&kind) {
                entry.entry("type").or_insert_with(|| json!(kind));
            } else {
                report.unmapped(
                    &at.key("type"),
                    &format!("encoding.{name}.type"),
                    format!("`{kind}` is not a field type"),
                );
            }
        }
        if let Some(title) = spec
            .get("scale")
            .and_then(|s| s.get("title"))
            .and_then(Value::as_str)
        {
            entry.entry("label").or_insert_with(|| json!(title));
        }
        Some(field.to_owned())
    }

    /// Reports `scale` keys other than `keep`.
    fn scale_rest(
        scale: Option<&Value>,
        keep: &[&str],
        at: &Ptr,
        name: &str,
        report: &mut ImportReport,
    ) {
        let Some(scale) = scale.and_then(Value::as_object) else {
            return;
        };
        for key in scale.keys() {
            if keep.contains(&key.as_str()) || key == "title" {
                continue;
            }
            let note = match key.as_str() {
                "description" => "scale announcements follow the spoken legend (SDR-18)",
                "maxDistinct" | "times" => "no v0.1 equivalent; the range is used as given",
                "exponent" | "constant" => "applies only to `pow` and `symlog` scales",
                _ => "no v0.1 equivalent",
            };
            report.unmapped(
                &at.key("scale").key(key),
                &format!("encoding.{name}.scale.{key}"),
                note,
            );
        }
    }

    fn time(&mut self, spec: &Map<String, Value>, at: &Ptr, report: &mut ImportReport) -> Time {
        let field = self.field(spec, at, "time", report);
        let tick = spec.get("tick").map(|tick| {
            tick.get("interval")
                .and_then(Value::as_f64)
                .filter(|interval| *interval > 0.0)
        });
        let scale = spec.get("scale");
        Self::scale_rest(
            scale,
            &["timing", "length", "band", "domain", "range", "type"],
            at,
            "time",
            report,
        );
        let get = |key: &str| scale.and_then(|s| s.get(key));
        let timing = get("timing").and_then(Value::as_str).unwrap_or("absolute");
        let timing = match timing {
            "relative" => Timing::Relative {
                band: get("band").and_then(Value::as_f64),
            },
            "simultaneous" => {
                report.unmapped(
                    &at.key("scale").key("timing"),
                    "encoding.time.scale.timing",
                    "simultaneous timing (every tone at 0 s) has no v0.1 equivalent; tones play one after another",
                );
                Timing::Relative { band: None }
            }
            _ => {
                let length = get("length").and_then(Value::as_f64).or_else(|| {
                    get("range")
                        .and_then(Value::as_array)
                        .and_then(|r| Some(r.last()?.as_f64()? - r.first()?.as_f64()?))
                });
                let domain = numbers(scale, "domain")
                    .filter(|d| d.len() == 2 && d[0] < d[1] && length.is_some());
                if get("domain").is_some() && domain.is_none() {
                    report.unmapped(
                        &at.key("scale").key("domain"),
                        "encoding.time.scale.domain",
                        "only a time domain of two increasing numbers with a stream length is imported; time spans the data",
                    );
                }
                if let Some(kind) = get("type").and_then(Value::as_str)
                    && kind != "linear"
                {
                    report.unmapped(
                        &at.key("scale").key("type"),
                        "encoding.time.scale.type",
                        "time is linear in spec v0.1",
                    );
                }
                Timing::Absolute {
                    length,
                    domain: domain.map(|d| [d[0], d[1]]),
                }
            }
        };
        if let Some(None) = tick {
            report.unmapped(
                &at.key("tick"),
                "encoding.time.tick",
                "no tick with a positive `interval` is defined under this name; ticks follow the context defaults (SDR-16)",
            );
        }
        Time {
            field,
            timing,
            tick: tick.flatten(),
            at: at.0.clone(),
        }
    }

    fn pitch(&mut self, spec: &Map<String, Value>, at: &Ptr, report: &mut ImportReport) -> Value {
        let mut channel = Map::new();
        if let Some(field) = self.field(spec, at, "pitch", report) {
            channel.insert("field".to_owned(), json!(field));
        }
        if spec.get("roundToNote").and_then(Value::as_bool) == Some(true) {
            report.unmapped(
                &at.key("roundToNote"),
                "encoding.pitch.roundToNote",
                "Analysis mode keeps pitch continuous (SDR-10); quantization arrives with AXONOTE in Presentation mode (C04)",
            );
        }
        let scale = spec.get("scale");
        let times = times(scale, "pitch", at, &mut channel, report);
        Self::scale_rest(scale, times, at, "pitch", report);
        let mut flip = false;
        if let Some(range) = scale.and_then(|s| s.get("range"))
            && let Some([low, high]) = hz_range(range, &at.key("scale").key("range"), report)
        {
            flip ^= low > high;
            let (low, high) = (low.min(high), low.max(high));
            channel.insert("range".to_owned(), json!({ "hz": [low, high] }));
        }
        let kind = spec.get("type").and_then(Value::as_str);
        if times != TIMES_KEYS {
            flip ^= Self::domain(scale, kind, at, "pitch", &mut channel, report);
            polarity(scale, flip, &mut channel);
        }
        if let Some(value) = spec.get("value") {
            match pitch_hz(value) {
                Some(hz) if (20.0..=20_000.0).contains(&hz) => {
                    channel.insert("value".to_owned(), json!({ "hz": hz }));
                }
                _ => report.unmapped(
                    &at.key("value"),
                    "encoding.pitch.value",
                    "not a frequency from 20 to 20000 Hz or a note name",
                ),
            }
        }
        if kind == Some("nominal") {
            report.approximated(
                at,
                "encoding.pitch.type",
                "a nominal field on pitch is imported with a band scale; SDR-25 recommends timbre for categories",
            );
        }
        Value::Object(channel)
    }

    /// `scale.domain` and the scale type for a field's `type`; returns whether the domain
    /// was written high to low (a flip of polarity).
    fn domain(
        scale: Option<&Value>,
        kind: Option<&str>,
        at: &Ptr,
        name: &str,
        channel: &mut Map<String, Value>,
        report: &mut ImportReport,
    ) -> bool {
        let mut out = match kind {
            Some("nominal") => Map::from_iter([("type".to_owned(), json!("band"))]),
            Some("ordinal") => Map::from_iter([("type".to_owned(), json!("ordinal"))]),
            _ => scale_type(scale, at, name, report),
        };
        let mut flip = false;
        let domain = scale.and_then(|s| s.get("domain"));
        let numbers: Option<Vec<f64>> = domain
            .and_then(Value::as_array)
            .and_then(|d| d.iter().map(Value::as_f64).collect());
        match (domain, numbers) {
            (None, _) => {
                if scale.and_then(|s| s.get("zero")).and_then(Value::as_bool) == Some(true) {
                    out.insert("domain".to_owned(), json!("zero-based"));
                }
            }
            (Some(_), Some(numbers)) if numbers.len() >= 2 => {
                let (first, last) = (numbers[0], numbers[numbers.len() - 1]);
                if numbers.len() > 2 {
                    report.approximated(
                        &at.key("scale").key("domain"),
                        &format!("encoding.{name}.scale.domain"),
                        "a piecewise domain is imported as its two ends",
                    );
                }
                if first == last {
                    report.unmapped(
                        &at.key("scale").key("domain"),
                        &format!("encoding.{name}.scale.domain"),
                        "an empty domain; the data extent is used",
                    );
                } else {
                    flip = first > last;
                    out.insert("domain".to_owned(), json!([first.min(last), first.max(last)]));
                }
            }
            (Some(_), _) => report.unmapped(
                &at.key("scale").key("domain"),
                &format!("encoding.{name}.scale.domain"),
                "a list of categories sets their order, which v0.1 cannot express; categories keep their data order",
            ),
        }
        if !out.is_empty() {
            channel.insert("scale".to_owned(), Value::Object(out));
        }
        flip
    }

    fn detune(&mut self, spec: &Map<String, Value>, at: &Ptr, report: &mut ImportReport) -> Value {
        report.approximated(
            at,
            "encoding.detune",
            "detune applies to noise tones in Erie; it is imported as pitch in cents relative to A4 on the stream's instrument",
        );
        let mut channel = Map::new();
        if let Some(field) = self.field(spec, at, "detune", report) {
            channel.insert("field".to_owned(), json!(field));
        }
        let scale = spec.get("scale");
        Self::scale_rest(scale, MAPPING_KEYS, at, "detune", report);
        let mut flip = false;
        let range = numbers(scale, "range");
        if let Some(range) = range.filter(|r| r.len() >= 2) {
            let (first, last) = (range[0], range[range.len() - 1]);
            if first != last {
                flip ^= first > last;
                channel.insert(
                    "range".to_owned(),
                    json!({ "cents": [first.min(last), first.max(last)] }),
                );
            }
        }
        let kind = spec.get("type").and_then(Value::as_str);
        flip ^= Self::domain(scale, kind, at, "detune", &mut channel, report);
        polarity(scale, flip, &mut channel);
        if let Some(cents) = spec.get("value").and_then(Value::as_f64) {
            channel.insert("value".to_owned(), json!({ "cents": cents }));
        }
        Value::Object(channel)
    }

    fn duration(
        &mut self,
        spec: &Map<String, Value>,
        at: &Ptr,
        report: &mut ImportReport,
    ) -> Value {
        let mut channel = Map::new();
        if let Some(field) = self.field(spec, at, "duration", report) {
            channel.insert("field".to_owned(), json!(field));
        }
        let scale = spec.get("scale");
        Self::scale_rest(scale, MAPPING_KEYS, at, "duration", report);
        let range = numbers(scale, "range");
        let mut flip = false;
        if let Some(range) = range.filter(|r| r.len() >= 2) {
            let (first, last) = (range[0], range[range.len() - 1]);
            flip ^= first > last;
            let (mut low, high) = (first.min(last), first.max(last));
            if low <= 0.0 {
                low = MIN_DURATION_S.min(high / 2.0);
                report.approximated(
                    &at.key("scale").key("range"),
                    "encoding.duration.scale.range",
                    format!(
                        "durations must be positive; the range starts at {low} s instead of {}",
                        first.min(last)
                    ),
                );
            }
            if high > low {
                channel.insert("range".to_owned(), json!({ "s": [low, high] }));
            }
        }
        let kind = spec.get("type").and_then(Value::as_str);
        flip ^= Self::domain(scale, kind, at, "duration", &mut channel, report);
        polarity(scale, flip, &mut channel);
        if let Some(seconds) = spec.get("value").and_then(Value::as_f64) {
            if seconds > 0.0 {
                channel.insert("value".to_owned(), json!({ "s": seconds }));
            } else {
                report.unmapped(
                    &at.key("value"),
                    "encoding.duration.value",
                    "durations must be positive",
                );
            }
        }
        Value::Object(channel)
    }

    /// `tapCount` (counts) or `tapSpeed` (taps per second over `band` seconds).
    fn taps(
        &mut self,
        spec: &Map<String, Value>,
        kind: Taps,
        at: &Ptr,
        report: &mut ImportReport,
    ) -> Value {
        let name = match kind {
            Taps::Count => "tapCount",
            Taps::Speed { .. } => "tapSpeed",
        };
        let mut channel = Map::new();
        if let Some(field) = self.field(spec, at, name, report) {
            channel.insert("field".to_owned(), json!(field));
        }
        let scale = spec.get("scale");
        Self::scale_rest(scale, &[MAPPING_KEYS, &["band"]].concat(), at, name, report);
        for key in [
            "pauseRate",
            "pauseLength",
            "singleTappingPosition",
            "maxTappingLength",
        ] {
            if scale.and_then(|s| s.get(key)).is_some() {
                report.unmapped(
                    &at.key("scale").key(key),
                    &format!("encoding.{name}.scale.{key}"),
                    "tap timing is the renderer's in v0.1",
                );
            }
        }
        let factor = match kind {
            Taps::Count => {
                if scale.and_then(|s| s.get("band")).is_some() {
                    report.unmapped(
                        &at.key("scale").key("band"),
                        "encoding.tapCount.scale.band",
                        "tap length is the renderer's in v0.1",
                    );
                }
                1.0
            }
            Taps::Speed { band: Some(band) } if band > 0.0 => {
                report.approximated(
                    at,
                    "encoding.tapSpeed",
                    format!(
                        "taps per second over {band} s are imported as tap counts (speed × {band})"
                    ),
                );
                band
            }
            Taps::Speed { .. } => {
                report.approximated(
                    at,
                    "encoding.tapSpeed",
                    "tap speed without a `band` is imported as tap counts per second",
                );
                1.0
            }
        };
        let range = numbers(scale, "range");
        let mut flip = false;
        let [min, max] = TAPS_RANGE;
        if let Some(range) = range.filter(|r| r.len() >= 2) {
            let (first, last) = (range[0] * factor, range[range.len() - 1] * factor);
            flip ^= first > last;
            let (low, high) = (first.min(last).round(), first.max(last).round());
            let clamped = (low.clamp(min, max), high.clamp(min, max));
            if clamped != (low, high) {
                report.approximated(
                    &at.key("scale").key("range"),
                    &format!("encoding.{name}.scale.range"),
                    format!(
                        "tap counts are 1 to 8 in v0.1; {low}–{high} becomes {}–{}",
                        clamped.0, clamped.1
                    ),
                );
            }
            if clamped.1 > clamped.0 {
                channel.insert("range".to_owned(), json!([clamped.0, clamped.1]));
            }
        }
        let kind = spec.get("type").and_then(Value::as_str);
        flip ^= Self::domain(scale, kind, at, name, &mut channel, report);
        polarity(scale, flip, &mut channel);
        if let Some(value) = spec.get("value").and_then(Value::as_f64) {
            channel.insert(
                "value".to_owned(),
                json!((value * factor).round().clamp(min, max)),
            );
        }
        Value::Object(channel)
    }

    fn loudness(
        &mut self,
        spec: &Map<String, Value>,
        at: &Ptr,
        report: &mut ImportReport,
    ) -> Value {
        let mut channel = Map::new();
        if let Some(field) = self.field(spec, at, "loudness", report) {
            channel.insert("field".to_owned(), json!(field));
        }
        let scale = spec.get("scale");
        Self::scale_rest(scale, MAPPING_KEYS, at, "loudness", report);
        let mut clamped = false;
        let mut db = |gain: f64| {
            let limited = gain.clamp(MIN_GAIN, 1.0);
            clamped |= limited != gain;
            (100.0 * 20.0 * math::log10(limited)).round() / 100.0
        };
        let range = numbers(scale, "range");
        let mut flip = false;
        let mut value = None;
        let mut db_range = None;
        if let Some(range) = range.filter(|r| r.len() >= 2) {
            let (first, last) = (range[0], range[range.len() - 1]);
            flip ^= first > last;
            db_range = Some([db(first.min(last)), db(first.max(last))]);
        }
        if let Some(gain) = spec.get("value").and_then(Value::as_f64) {
            value = Some(db(gain));
        }
        if clamped {
            report.approximated(
                &at.key("scale"),
                "encoding.loudness",
                "Erie gains are converted to dB and kept within −60 to 0 dB (loudness is relative and at most 0 dB in v0.1)",
            );
        }
        if let Some([low, high]) = db_range.filter(|[low, high]| high > low) {
            channel.insert("range".to_owned(), json!({ "db": [low, high] }));
        }
        let kind = spec.get("type").and_then(Value::as_str);
        flip ^= Self::domain(scale, kind, at, "loudness", &mut channel, report);
        polarity(scale, flip, &mut channel);
        if let Some(value) = value {
            channel.insert("value".to_owned(), json!({ "db": value }));
        }
        Value::Object(channel)
    }

    fn pan(&mut self, spec: &Map<String, Value>, at: &Ptr, report: &mut ImportReport) -> Value {
        let mut channel = Map::new();
        if let Some(field) = self.field(spec, at, "pan", report) {
            channel.insert("field".to_owned(), json!(field));
        }
        let scale = spec.get("scale");
        let times = times(scale, "pan", at, &mut channel, report);
        Self::scale_rest(scale, times, at, "pan", report);
        let range = numbers(scale, "range");
        let mut flip = false;
        if let Some(range) = range.filter(|r| r.len() >= 2) {
            if range.len() > 2 {
                report.approximated(
                    &at.key("scale").key("range"),
                    "encoding.pan.scale.range",
                    "a piecewise range is imported as its two ends",
                );
            }
            let (first, last) = (
                range[0].clamp(-1.0, 1.0),
                range[range.len() - 1].clamp(-1.0, 1.0),
            );
            flip ^= first > last;
            if first != last {
                channel.insert(
                    "range".to_owned(),
                    json!([first.min(last), first.max(last)]),
                );
            }
        }
        let kind = spec.get("type").and_then(Value::as_str);
        if times != TIMES_KEYS {
            flip ^= Self::domain(scale, kind, at, "pan", &mut channel, report);
            polarity(scale, flip, &mut channel);
        }
        if let Some(value) = spec.get("value").and_then(Value::as_f64) {
            channel.insert("value".to_owned(), json!(value.clamp(-1.0, 1.0)));
        }
        Value::Object(channel)
    }

    fn timbre(&mut self, spec: &Map<String, Value>, at: &Ptr, report: &mut ImportReport) -> Value {
        let mut channel = Map::new();
        if let Some(field) = self.field(spec, at, "timbre", report) {
            channel.insert("field".to_owned(), json!(field));
        }
        Self::scale_rest(spec.get("scale"), &[], at, "timbre", report);
        if let Some(name) = spec.get("value").and_then(Value::as_str) {
            let name = self.instrument(name, &at.key("value"), "encoding.timbre.value", report);
            channel.insert("value".to_owned(), json!(name));
        }
        Value::Object(channel)
    }

    /// The SONARITHM instrument for Erie's `kind`: the preset that sounds the same, or one of
    /// that name. Otherwise the mallet, written in the spec and reported as unmapped, so the
    /// user is warned (`SNR-ENG-080`): a render refuses a name that does not exist
    /// (`SNR-RENDER-001`). Samples, synths and waves the Erie spec defines are never imported,
    /// which the entry says. Erie looks up its own names before them (its "Tone" page), so a
    /// definition that shares an oscillator's name never plays there either.
    fn instrument(
        &self,
        kind: &str,
        at: &Ptr,
        construct: &str,
        report: &mut ImportReport,
    ) -> &'static str {
        let preset = preset(kind);
        let oscillator = matches!(kind, "default" | "square" | "sawtooth" | "triangle");
        let defined = self.defined.get(kind).filter(|_| !oscillator);
        let note = match (preset, defined) {
            (Some(_), None) => None,
            (Some(name), Some(what)) => Some(format!(
                "the {what} the Erie spec defines for `{kind}` were not imported; SONARITHM's own `{name}` plays"
            )),
            (None, None) => Some(format!(
                "SONARITHM has no instrument `{kind}`; `{REPLACEMENT}` replaces it"
            )),
            (None, Some(what)) => Some(format!(
                "SONARITHM has no instrument `{kind}`; `{REPLACEMENT}` replaces it. The {what} the Erie spec defines for it were not imported"
            )),
        };
        if let Some(note) = note {
            report.unmapped(at, construct, note);
        }
        preset.unwrap_or(REPLACEMENT)
    }
}

/// Which Erie tap channel.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Taps {
    /// `tapCount`: a number of taps.
    Count,
    /// `tapSpeed`: taps per second over `band` seconds.
    Speed {
        /// The scale's `band`, if given.
        band: Option<f64>,
    },
}

/// Polarity from `scale.polarity`, flipped once more for each range or domain written
/// high to low (spec v0.1 writes ranges low to high and inverts with polarity).
fn polarity(scale: Option<&Value>, flip: bool, channel: &mut Map<String, Value>) {
    let written = scale
        .and_then(|s| s.get("polarity"))
        .and_then(Value::as_str);
    let negative = match written {
        Some("negative") => !flip,
        Some("positive") => flip,
        _ if flip => true,
        _ => return,
    };
    if channel.contains_key("field") {
        channel.insert(
            "polarity".to_owned(),
            json!(if negative { "negative" } else { "positive" }),
        );
    }
}

/// The `scale` keys every mapped channel imports.
const MAPPING_KEYS: &[&str] = &[
    "domain", "range", "polarity", "zero", "type", "exponent", "constant",
];

/// The `scale` keys of a channel whose values are its data multiplied (`times`).
const TIMES_KEYS: &[&str] = &["times", "polarity", "zero", "type"];

/// `scale.type` with its parameter, for a field of numbers.
fn scale_type(
    scale: Option<&Value>,
    at: &Ptr,
    name: &str,
    report: &mut ImportReport,
) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(scale) = scale.and_then(Value::as_object) else {
        return out;
    };
    let at = at.key("scale");
    let kind = scale.get("type").and_then(Value::as_str);
    let construct = format!("encoding.{name}.scale.type");
    match kind {
        None | Some("linear") => {}
        Some("log") => {
            let above_zero = listed(scale.get("domain"))
                .is_none_or(|domain| domain.iter().all(|end| *end > 0.0))
                && scale.get("zero").and_then(Value::as_bool) != Some(true);
            if above_zero {
                out.insert("type".to_owned(), json!("log"));
            } else {
                report.unmapped(
                    &at.key("type"),
                    &construct,
                    "a log scale needs a domain above zero; the scale is linear",
                );
            }
        }
        Some("sqrt") => {
            out.insert("type".to_owned(), json!("sqrt"));
        }
        Some("symlog") => {
            out.insert("type".to_owned(), json!("symlog"));
            if scale.get("constant").and_then(Value::as_f64) != Some(1.0) {
                report.approximated(
                    &at.key("type"),
                    &construct,
                    "a SONARITHM symlog scale has the constant 1",
                );
            }
        }
        Some("pow") => match scale.get("exponent").and_then(Value::as_f64) {
            Some(exponent) if exponent > 0.0 => {
                out.insert("type".to_owned(), json!("pow"));
                out.insert("exponent".to_owned(), json!(exponent));
            }
            _ => report.unmapped(
                &at.key("type"),
                &construct,
                "a pow scale needs an `exponent` above zero; the scale is linear",
            ),
        },
        Some(other) => report.unmapped(
            &at.key("type"),
            &construct,
            format!("`{other}` is not a scale type of Erie's documentation; the scale is linear"),
        ),
    }
    for (key, owner) in [("exponent", "pow"), ("constant", "symlog")] {
        if scale.contains_key(key) && kind != Some(owner) {
            report.unmapped(
                &at.key(key),
                &format!("encoding.{name}.scale.{key}"),
                format!("applies only to a `{owner}` scale"),
            );
        }
    }
    out
}

/// `scale.times`: the channel's values are the data multiplied, within the channel's range.
/// Written as a linear scale over the data that gives that range. Returns the scale keys that
/// were imported.
fn times(
    scale: Option<&Value>,
    name: &str,
    at: &Ptr,
    channel: &mut Map<String, Value>,
    report: &mut ImportReport,
) -> &'static [&'static str] {
    let get = |key: &str| scale.and_then(|s| s.get(key));
    let Some(factor) = get("times").and_then(Value::as_f64).filter(|t| *t > 0.0) else {
        return MAPPING_KEYS;
    };
    // A factor so small or large that the data's end cannot be written is left alone.
    let written = |end: f64| (end / factor).is_finite();
    let mapped = ["domain", "range"].iter().any(|key| get(key).is_some())
        || get("polarity").and_then(Value::as_str) == Some("negative")
        || get("type").is_some_and(|kind| kind != "linear");
    if mapped || !written(PITCH_HZ[1]) || !channel.contains_key("field") {
        return MAPPING_KEYS;
    }
    let ([low, high], range) = if name == "pitch" {
        channel.insert("space".to_owned(), json!("linear-frequency"));
        report.approximated(
            &at.key("scale").key("times"),
            "encoding.pitch.scale.times",
            "pitches are the data multiplied, within the 20 to 20000 Hz of spec v0.1",
        );
        (PITCH_HZ, json!({ "hz": PITCH_HZ }))
    } else {
        ([-1.0, 1.0], json!([-1.0, 1.0]))
    };
    channel.insert("range".to_owned(), range);
    channel.insert(
        "scale".to_owned(),
        json!({ "domain": [low / factor, high / factor] }),
    );
    channel.insert("polarity".to_owned(), json!("positive"));
    TIMES_KEYS
}

/// The frequencies a spec v0.1 can write.
const PITCH_HZ: [f64; 2] = [20.0, 20_000.0];

/// `scale.<key>` as a list of numbers, if it is one.
fn numbers(scale: Option<&Value>, key: &str) -> Option<Vec<f64>> {
    listed(scale.and_then(|s| s.get(key)))
}

/// A list of numbers.
fn listed(value: Option<&Value>) -> Option<Vec<f64>> {
    value?.as_array()?.iter().map(Value::as_f64).collect()
}

/// Erie durations start at 0 s; spec v0.1 durations are positive, so a range starting at
/// zero starts here instead.
const MIN_DURATION_S: f64 = 0.05;

/// Erie gains below this (−60 dB) are kept at it: spec v0.1 loudness is in dB.
const MIN_GAIN: f64 = 0.001;

/// Spec v0.1 tap counts (RFC-0001 §6).
const TAPS_RANGE: [f64; 2] = [1.0, 8.0];

/// The built-in presets a spec may name. Engines never depend on the renderer (02 §3), so
/// this repeats its list; `tests/erie_gallery.rs` keeps the two in step.
pub const PRESETS: [&str; 8] = [
    "clarinet-like",
    "click",
    "mallet",
    "saw",
    "sine",
    "soft-pad",
    "square",
    "triangle",
];

/// What replaces an instrument SONARITHM does not have: the default preset (SDR-29).
const REPLACEMENT: &str = "mallet";

/// The preset for an Erie instrument name: Erie's own oscillators, then a preset of the same
/// name. `None` when SONARITHM has no such instrument.
fn preset(kind: &str) -> Option<&'static str> {
    match kind {
        "default" => Some("sine"),
        "sawtooth" => Some("saw"),
        _ => PRESETS.into_iter().find(|preset| *preset == kind),
    }
}

/// The instruments `sampling`, `synth` and `wave` define: Erie writes each as a list of
/// objects with a `name`.
fn defined(stream: &Map<String, Value>) -> Vec<(String, &'static str)> {
    [
        ("sampling", "samples"),
        ("synth", "synth settings"),
        ("wave", "wave settings"),
    ]
    .into_iter()
    .flat_map(|(key, what)| {
        stream
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(move |entry| Some((entry.get("name")?.as_str()?.to_owned(), what)))
    })
    .collect()
}

/// A track ID from a stream name (`^[A-Za-z][A-Za-z0-9_-]{0,63}$`).
fn track_id(name: Option<&str>, index: usize) -> String {
    let cleaned: String = name
        .unwrap_or("")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches('-');
    let mut id = if cleaned.starts_with(|c: char| c.is_ascii_alphabetic()) {
        cleaned.to_owned()
    } else if cleaned.is_empty() {
        format!("stream{}", index + 1)
    } else {
        format!("s{cleaned}")
    };
    id.truncate(64);
    id
}

/// A frequency from a number (Hz) or a note name such as `C4` or `F#3` (C4 = MIDI 60).
fn pitch_hz(value: &Value) -> Option<f64> {
    if let Some(hz) = value.as_f64() {
        return Some(hz);
    }
    let name = value.as_str()?;
    let mut chars = name.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let class = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = chars.collect();
    // Erie writes the accidental before or after the octave: `Bb2`, `B2flat`.
    let (shift, octave) = [
        ("flat", -1),
        ("#", 1),
        ("s", 1),
        ("S", 1),
        ("b", -1),
        ("B", -1),
    ]
    .into_iter()
    .find_map(|(accidental, shift)| {
        let octave = rest
            .strip_prefix(accidental)
            .or_else(|| rest.strip_suffix(accidental))?;
        Some((shift, octave))
    })
    .unwrap_or((0, rest.as_str()));
    let octave: i32 = octave.parse().ok()?;
    let midi = 12 * (octave + 1) + class + shift;
    Some(sonarithm_core::units::Midi(f64::from(midi)).to_hz().0)
}

/// A pitch range in hertz from numbers or note names; reports and returns `None` when it
/// cannot be read. A piecewise range keeps its ends.
fn hz_range(range: &Value, at: &Ptr, report: &mut ImportReport) -> Option<[f64; 2]> {
    let values: Option<Vec<f64>> = range
        .as_array()
        .and_then(|r| r.iter().map(pitch_hz).collect());
    let Some(values) = values.filter(|v| v.len() >= 2) else {
        report.unmapped(
            at,
            "encoding.pitch.scale.range",
            "not a list of frequencies or note names",
        );
        return None;
    };
    if values.len() > 2 {
        report.approximated(
            at,
            "encoding.pitch.scale.range",
            "a piecewise range is imported as its two ends",
        );
    }
    let ends = [values[0], values[values.len() - 1]];
    let [low, high] = PITCH_HZ;
    let [first, last] = ends.map(|hz| (hz.clamp(low, high) * 1000.0).round() / 1000.0);
    if ends.iter().any(|hz| !(low..=high).contains(hz)) {
        report.approximated(
            at,
            "encoding.pitch.scale.range",
            format!(
                "pitches lie within 20 and 20000 Hz in spec v0.1; the range is {first} to {last} Hz"
            ),
        );
    }
    if first == last {
        report.unmapped(
            at,
            "encoding.pitch.scale.range",
            "an empty range; the default range applies (SDR-08)",
        );
        return None;
    }
    Some([first, last])
}

/// One SONARITHM spec from streams that share the data and transforms of `context`. `turn`
/// keeps the rows of one turn of a `repeat`; scales and time span the data before it.
fn build(
    context: &Map<String, Value>,
    streams: &[&Stream],
    turn: Option<&str>,
    datasets: &BTreeMap<String, Value>,
    at: &Ptr,
    report: &mut ImportReport,
) -> Result<Value, ImportError> {
    let mut spec = Map::new();
    spec.insert("specVersion".to_owned(), json!("0.1"));
    for (from, to) in [("title", "name"), ("description", "description")] {
        if let Some(text) = context.get(from).and_then(Value::as_str) {
            spec.insert(to.to_owned(), json!(text));
        }
    }
    let (mut data, values) = data(context, datasets, at, report)?;
    let mut fields = Map::new();
    for stream in streams {
        for (field, meta) in &stream.fields {
            if !fields.contains_key(field) {
                fields.insert(field.clone(), Value::Object(meta.clone()));
            }
        }
    }
    if !fields.is_empty() {
        data.insert("fields".to_owned(), Value::Object(fields));
    }
    spec.insert("data".to_owned(), Value::Object(data));
    let mut steps = transforms(
        context.get("transform"),
        &at.key("transform"),
        values.as_deref().and_then(Probe::new),
        report,
    );
    let pace = pace(streams, steps.probe.as_ref(), report);
    let mut tracks = Vec::new();
    let mut ids = std::collections::BTreeSet::new();
    for (i, stream) in streams.iter().enumerate() {
        let mut track = stream.track.clone();
        let id = track
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("stream")
            .to_owned();
        let id = if ids.contains(&id) {
            format!("{id}-{}", i + 1)
        } else {
            id
        };
        ids.insert(id.clone());
        track.insert("id".to_owned(), json!(id));
        let duration = duration(stream, pace.seconds_per_unit, &mut steps, report);
        if let Some(duration) = duration
            && let Some(channels) = track.get_mut("channels").and_then(Value::as_object_mut)
        {
            channels.insert("duration".to_owned(), duration);
        }
        tracks.push(Value::Object(track));
    }
    missing_fields(streams, steps.probe.as_ref(), report);
    if let Some(turn) = turn {
        steps.push(json!({ "op": "filter", "expr": turn }));
    }
    if !steps.list.is_empty() {
        spec.insert("transform".to_owned(), Value::Array(steps.list));
    }
    spec.insert("tracks".to_owned(), Value::Array(tracks));
    if let Some(time) = pace.time {
        spec.insert("substrate".to_owned(), json!({ "time": time }));
    }
    if let Some(every) = pace.tick {
        spec.insert(
            "context".to_owned(),
            json!({ "ticks": { "every": every, "enabled": true } }),
        );
    }
    Ok(Value::Object(spec))
}

/// The duration channel that the time mapping gives a stream: the `band` of tones that follow
/// one another, or the interval from `time` to `time2`.
fn duration(
    stream: &Stream,
    seconds_per_unit: Option<f64>,
    steps: &mut Steps,
    report: &mut ImportReport,
) -> Option<Value> {
    let own = stream.channel("duration").is_some();
    let tone = track_mark_is_tone(&stream.track);
    let Some((end, at)) = &stream.time2 else {
        let Some(Timing::Relative { band: Some(band) }) = stream.time.as_ref().map(|t| &t.timing)
        else {
            return None;
        };
        return (tone && !own).then(|| json!({ "value": { "s": band } }));
    };
    let construct = "encoding.time2";
    let start = stream.time.as_ref().and_then(|time| time.field.as_ref());
    let (Some(start), Some(seconds), true, false) = (start, seconds_per_unit, tone, own) else {
        report.unmapped(
            at,
            construct,
            if own {
                "the stream maps `duration` too, which sets the length of its tones"
            } else if tone {
                "the length of an interval needs a `time` field in numbers, a stream length, and data in the spec or a time domain"
            } else {
                "a glide has no single tones to end"
            },
        );
        return None;
    };
    let length = format!("{end}__length");
    let known = steps.probe.as_ref().and_then(|probe| {
        let (starts, ends) = (probe.numbers(start)?, probe.numbers(end)?);
        extent(ends.iter().zip(&starts).map(|(end, start)| end - start))
    });
    let floor = MIN_DURATION_S / seconds;
    if known.is_none_or(|[low, _]| low < floor) {
        report.approximated(
            at,
            construct,
            format!("an interval shorter than {MIN_DURATION_S} s plays for {MIN_DURATION_S} s"),
        );
    }
    let in_seconds = |units: f64| (units * seconds * 1e6).round() / 1e6;
    match known {
        Some([low, high]) if low == high || high <= floor => {
            return Some(json!({ "value": { "s": in_seconds(high.max(floor)) } }));
        }
        _ => {}
    }
    let [low, high] = known.map_or([floor, 1000.0 * floor], |[low, high]| {
        [low.max(floor), high]
    });
    let derive =
        json!({ "op": "derive", "expr": format!("{} - {}", col(end), col(start)), "as": length });
    if !steps.list.contains(&derive) {
        steps.push(derive);
    }
    Some(json!({
        "field": length,
        "scale": { "domain": [low, high] },
        "range": { "s": [in_seconds(low), in_seconds(high)] },
        "polarity": "positive",
    }))
}

/// Reports the channels whose field nothing in the imported spec makes, as after a transform
/// that was left out: a compile stops there.
fn missing_fields(streams: &[&Stream], probe: Option<&Probe>, report: &mut ImportReport) {
    let Some(probe) = probe else {
        return;
    };
    for stream in streams {
        for (field, at) in &stream.read_at {
            if !probe.has(field) {
                report.unmapped(
                    at,
                    "encoding.field",
                    format!(
                        "the imported data has no field `{field}`; without it the spec does not compile. Add it to the data, or remove the channel"
                    ),
                );
            }
        }
    }
}

fn track_mark_is_tone(track: &Map<String, Value>) -> bool {
    track.get("mark").and_then(Value::as_str) == Some("tone")
}

/// The SONARITHM `data` object and the inline values, when there are any.
type ImportedData = (Map<String, Value>, Option<Vec<Value>>);

/// `data.source` from Erie's `data`, and the inline values when there are any.
fn data(
    context: &Map<String, Value>,
    datasets: &BTreeMap<String, Value>,
    at: &Ptr,
    report: &mut ImportReport,
) -> Result<ImportedData, ImportError> {
    let at = at.key("data");
    let no_data = |reason: &str| ImportError::NoData {
        pointer: at.0.clone(),
        reason: reason.to_owned(),
    };
    let mut data = context
        .get("data")
        .and_then(Value::as_object)
        .cloned()
        .ok_or_else(|| no_data("the stream has no `data`"))?;
    if let Some(name) = data.get("name").and_then(Value::as_str).map(str::to_owned) {
        let named = datasets
            .get(&name)
            .and_then(Value::as_object)
            .ok_or_else(|| no_data(&format!("no dataset is named `{name}`")))?;
        data.clone_from(named);
        data.remove("name");
    }
    if data.get("stream").and_then(Value::as_bool) == Some(true) {
        report.unmapped(
            &at.key("stream"),
            "data.stream",
            "streaming data arrives with SONOTRACE (B06); the stream's `test` data is imported instead",
        );
        data = data
            .get("test")
            .and_then(Value::as_object)
            .cloned()
            .ok_or_else(|| no_data("streaming data without `test` data"))?;
    }
    for key in data.keys() {
        if !["values", "url", "test", "stream", "name"].contains(&key.as_str()) {
            report.unmapped(
                &at.key(key),
                &format!("data.{key}"),
                "no v0.1 equivalent; the format follows the file extension",
            );
        }
    }
    let mut out = Map::new();
    if let Some(values) = data.get("values").and_then(Value::as_array) {
        out.insert(
            "source".to_owned(),
            json!({ "kind": "inline", "values": values }),
        );
        return Ok((out, Some(values.clone())));
    }
    let url = data
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| no_data("`data` has neither `values` nor `url`"))?;
    let path = if url.contains("://") {
        let file = url.rsplit('/').next().unwrap_or(url);
        report.approximated(
            &at.key("url"),
            "data.url",
            format!(
                "SONARITHM does not download data (ADR-0012); the source is the local file `{file}`, next to the spec"
            ),
        );
        file.to_owned()
    } else {
        url.trim_start_matches("./").to_owned()
    };
    out.insert("source".to_owned(), json!({ "kind": "file", "path": path }));
    Ok((out, None))
}

/// What the `time` channels of a spec's streams become.
#[derive(Default)]
struct Pacing {
    /// `substrate.time`.
    time: Option<Value>,
    /// Seconds for each unit of the time field, when tones lie at their time value.
    seconds_per_unit: Option<f64>,
    /// `context.ticks.every`, in units of the time field.
    tick: Option<f64>,
}

/// `substrate.time` and the ticks from the streams' `time` channels.
fn pace(streams: &[&Stream], probe: Option<&Probe>, report: &mut ImportReport) -> Pacing {
    let times: Vec<&Time> = streams.iter().filter_map(|s| s.time.as_ref()).collect();
    let mut out = Pacing::default();
    let Some(first) = times.first() else {
        return out;
    };
    for other in &times[1..] {
        if (other.field.as_ref(), &other.timing) != (first.field.as_ref(), &first.timing) {
            report.approximated(
                &Ptr(other.at.clone()),
                "encoding.time",
                "a v0.1 spec has one time substrate for all tracks; the first stream's time mapping is used",
            );
        }
    }
    let at = Ptr(first.at.clone());
    let mut time = Map::new();
    if let Some(field) = &first.field {
        time.insert("field".to_owned(), json!(field));
    }
    match &first.timing {
        Timing::Relative { band: Some(band) } if *band > 0.0 => {
            time.insert("pace".to_owned(), json!({ "pointsPerSecond": 1.0 / band }));
        }
        Timing::Relative { .. } => report.approximated(
            &at,
            "encoding.time.scale.band",
            "no tone length is given; the SONARITHM default pace applies (3 points/s, SDR-19)",
        ),
        Timing::Absolute {
            length: Some(length),
            domain,
        } if *length > 0.0 => {
            let seconds = span(streams, first, *domain, probe, report)
                .map(|span| length / span)
                .filter(|seconds| seconds.is_finite() && *seconds > 0.0);
            if let Some(seconds) = seconds {
                time.insert("pace".to_owned(), json!({ "secondsPerUnit": seconds }));
                out.seconds_per_unit = Some(seconds);
            } else {
                report.approximated(
                    &at,
                    "encoding.time.scale.length",
                    format!(
                        "tone positions proportional to the time field need numeric inline data; the {length} s are spread evenly over the data points instead"
                    ),
                );
                time.insert("pace".to_owned(), json!({ "duration": { "s": length } }));
            }
        }
        Timing::Absolute { .. } => report.approximated(
            &at,
            "encoding.time.scale.length",
            "no stream length is given; the SONARITHM default pace applies (3 points/s, SDR-19)",
        ),
    }
    if let Some((interval, time)) = times.iter().find_map(|t| Some((t.tick?, t))) {
        let at = Ptr(time.at.clone()).key("tick");
        if let Some(seconds) = out.seconds_per_unit {
            out.tick = Some(interval / seconds);
            report.approximated(
                &at,
                "encoding.time.tick",
                format!(
                    "a tick every {interval} s is imported as ticks at multiples of its length on the time axis; their sound is SONARITHM's (SDR-16)"
                ),
            );
        } else {
            report.approximated(
                &at,
                "encoding.time.tick",
                "the tick track follows the context defaults (SDR-16: on for discrete tones, off for glides); its interval is not imported, because tones do not lie at their time value",
            );
        }
    }
    if !time.is_empty() {
        out.time = Some(Value::Object(time));
    }
    out
}

/// How many units of the time field the stream's length covers: its `domain`, or its values,
/// with the ends of the intervals.
fn span(
    streams: &[&Stream],
    time: &Time,
    domain: Option<[f64; 2]>,
    probe: Option<&Probe>,
    report: &mut ImportReport,
) -> Option<f64> {
    let field = time.field.as_ref()?;
    let starts = probe.and_then(|p| p.extent(field));
    let at = Ptr(time.at.clone()).key("scale").key("domain");
    if let Some([low, high]) = domain {
        if probe.is_some_and(|p| p.has(field) && !p.is_numeric(field)) {
            report.unmapped(
                &at,
                "encoding.time.scale.domain",
                "a time domain in numbers does not fit a field of dates; time spans the data",
            );
        } else {
            if starts.is_none_or(|[first, last]| first != low || last > high) {
                report.approximated(
                    &at,
                    "encoding.time.scale.domain",
                    "the domain sets the pace, but the sound begins at the first value and ends with the last",
                );
            }
            return Some(high - low);
        }
    }
    let ends = streams.iter().filter_map(|s| s.time2.as_ref()).filter_map(|(end, at)| {
        let ends = probe?.extent(end)?;
        report.approximated(
            at,
            "encoding.time2",
            "Erie's documentation does not say whether the time scale spans the ends of the intervals; here it does, so that the last one ends with the stream",
        );
        Some(ends)
    });
    extent(starts?.into_iter().chain(ends.flatten()))
        .map(|[low, high]| high - low)
        .filter(|span| *span > 0.0)
}
