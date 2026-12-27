// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The setup of listening to a live stream ("Listen live"; ADR-0017): what a stream's rows
//! hold, a suggested first sound, and the spec that plays it.
//!
//! The setup dialog holds no rule of its own: which field to hear, which one is the time
//! and the lowest and highest value are suggested here ([`describe`]), from the rows kept
//! and from when they came ([`Arrivals`]). [`spec_text`] writes the spec. Every number below
//! is a proposal, like the live defaults of sound-design §10, until the listening check
//! (HP-21).

use std::collections::VecDeque;

use arrow_array::{Array, BooleanArray, Float64Array};
use serde_json::{Value, json};
use sonarithm::Snapshot;
use sonarithm_spec::data::Transport;
use sonarithm_spec::sections::{Cue, Detector};
use sonarithm_spec::{Mark, Pace, Source};
use sonarithm_stream::ConnectionState;

use crate::codes;
use crate::ipc::{
    IpcError, LiveMark, LiveSound, StreamFieldInfo, StreamFieldKind, StreamFieldsInfo,
};

/// How far back the arrival rate looks, in seconds.
const RATE_SPAN_S: f64 = 30.0;
/// Rows that come closer together than this count as one arrival, so a fast stream keeps
/// few samples.
const SAMPLE_S: f64 = 0.25;
/// The shortest time a rate is measured over.
const RATE_MIN_S: f64 = 1.0;
/// Rows must have come for this long before a sound is suggested: the rate and the time
/// field cannot be told from the first ones.
const SETTLED_S: f64 = 2.0;
/// …but nobody waits longer than this after the first row, as with one row a minute.
const SETTLED_LIMIT_S: f64 = 10.0;
/// No row for this long, and the stream is quiet: at least, and as long as fewer than
/// [`GAPS_MIN`] gaps between its rows are known.
const QUIET_S: f64 = 10.0;
/// A stream whose rows are usually further apart is quiet after this many of its gaps…
const QUIET_GAPS: f64 = 3.0;
/// …but at the latest after this long.
const QUIET_LIMIT_S: f64 = 300.0;
/// The usual gap is the median of this many of the newest.
const GAPS: usize = 5;
/// See [`QUIET_S`].
const GAPS_MIN: usize = 2;
/// The window a live spec compiles, in seconds: the default of a spec without one.
const WINDOW_S: u32 = sonarithm_spec::defaults::DEFAULT_LIVE_WINDOW_S;
/// Up to this many rows a second each is a tone of its own; above it, a glide (SDR-19:
/// single tones blur above about 8 points per second).
const TONES_UP_TO: f64 = 8.0;
/// A value more than this many interquartile ranges outside the middle half of a field's
/// values is far from the others, and is left out of the suggested range (F-312, INFER).
const FAR: f64 = 3.0;
/// …unless more than this share of the values are far, or more than one: then they are a
/// second level, not lone extremes (INFER).
const FAR_SHARE: f64 = 0.05;
/// Fewer values than this have no middle half worth the name.
const FAR_MIN: usize = 10;
/// Room on each side of the suggested range, as a share of its width, while the rows span
/// less than [`YOUNG_S`]: the lowest and highest value have hardly come yet (F-311, INFER).
const ROOM: f64 = 0.25;
/// See [`ROOM`], in seconds.
const YOUNG_S: f64 = 10.0;
/// The pace before a rate can be measured: one row a second.
const UNMEASURED_RATE: f64 = 1.0;

/// When a stream's rows came, on the control thread's clock: how fast they come, and
/// whether they have stopped. Only the time while it is connected counts, so a pause is
/// neither a slow stream nor a quiet one.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Arrivals {
    /// `(time, rows so far)` where the count changed, oldest first.
    changes: VecDeque<(f64, u64)>,
    /// The rows counted last.
    rows: u64,
    /// When the first row came.
    first: Option<f64>,
    /// When the last row came.
    last: Option<f64>,
    /// When the last row came, or the stream connected; `None` while it is not connected.
    since: Option<f64>,
    /// When the last row came, since the stream last connected.
    row: Option<f64>,
    /// The seconds between the newest rows, oldest first. The time around a pause or a lost
    /// connection is not one of them.
    gaps: VecDeque<f64>,
    /// The last look.
    now: f64,
}

impl Arrivals {
    /// Takes a look at `now`, when the stream has ever received `rows` rows.
    pub(crate) fn observe(&mut self, now: f64, rows: u64, state: ConnectionState) {
        self.now = now;
        if state != ConnectionState::Connected {
            self.changes.clear();
            self.since = None;
            self.row = None;
            self.rows = rows;
            return;
        }
        self.since.get_or_insert(now);
        if rows == self.rows {
            return;
        }
        self.rows = rows;
        self.since = Some(now);
        self.first.get_or_insert(now);
        self.last = Some(now);
        if let Some(before) = self.row.replace(now) {
            if self.gaps.len() == GAPS {
                self.gaps.pop_front();
            }
            self.gaps.push_back(now - before);
        }
        // The last change moves on while it is close to the one before it.
        let before = self.changes.iter().nth_back(1).map(|(at, _)| *at);
        if before.is_some_and(|at| now - at < SAMPLE_S) {
            self.changes.pop_back();
        }
        self.changes.push_back((now, rows));
        while self.changes.len() > 2
            && self
                .changes
                .get(1)
                .is_some_and(|(at, _)| now - at > RATE_SPAN_S)
        {
            self.changes.pop_front();
        }
    }

    /// The first and the last change counted, when they are at least `span` seconds apart.
    fn ends(&self, span: f64) -> Option<((f64, u64), (f64, u64))> {
        let (first, last) = (*self.changes.front()?, *self.changes.back()?);
        (last.0 - first.0 >= span).then_some((first, last))
    }

    /// Rows a second, once it can be measured.
    pub(crate) fn rate(&self) -> Option<f64> {
        let ((from, rows), (to, more)) = self.ends(RATE_MIN_S)?;
        Some(count(more.saturating_sub(rows)) / (to - from))
    }

    /// How long no row may come before the stream is quiet, in seconds: three times the usual
    /// gap between its rows, from 10 seconds to 5 minutes (INFER).
    fn patience(&self) -> f64 {
        if self.gaps.len() < GAPS_MIN {
            return QUIET_S;
        }
        let mut gaps: Vec<f64> = self.gaps.iter().copied().collect();
        gaps.sort_by(f64::total_cmp);
        // Of an even number, the longer of the two in the middle.
        let usual = gaps.get(gaps.len() / 2).copied().unwrap_or_default();
        (QUIET_GAPS * usual).clamp(QUIET_S, QUIET_LIMIT_S)
    }

    /// Whether no row has come for a while, for this stream, while connected.
    pub(crate) fn quiet(&self) -> bool {
        self.since
            .is_some_and(|since| self.now - since >= self.patience())
    }

    /// Whether rows have come and then stopped for a while, while connected.
    pub(crate) fn ran_dry(&self) -> bool {
        self.rows > 0 && self.quiet()
    }

    /// Whether the rows have come for so short a time that their range says little yet.
    fn young(&self) -> bool {
        !matches!((self.first, self.last), (Some(first), Some(last)) if last - first >= YOUNG_S)
    }

    /// Whether enough is known to suggest a sound.
    fn settled(&self) -> bool {
        self.ends(SETTLED_S).is_some()
            || self
                .first
                .is_some_and(|first| self.now - first >= SETTLED_LIMIT_S)
    }
}

#[expect(clippy::cast_precision_loss, reason = "row counts stay far below 2^52")]
fn count(rows: u64) -> f64 {
    rows as f64
}

/// What the rows of a number field show.
#[derive(Debug, Default)]
struct Numbers {
    /// The finite values, oldest first.
    values: Vec<f64>,
    range: Option<[f64; 2]>,
    /// The value on each row where the arrivals begin and end, for the rise between them.
    ends: [Option<f64>; 2],
    /// Whether it never falls or has a gap, and has risen.
    rises: bool,
}

fn numbers(rows: &Snapshot, column: usize, ends: Option<(u64, u64)>) -> Numbers {
    let mut found = Numbers::default();
    let mut last: Option<f64> = None;
    let mut steady = true;
    let mut seq = rows.first_seq();
    for batch in rows.batches() {
        let Some(values) = batch.column(column).as_any().downcast_ref::<Float64Array>() else {
            return Numbers::default();
        };
        for value in values {
            let value = value.filter(|v| v.is_finite());
            if let Some(v) = value {
                let [low, high] = found.range.unwrap_or([v, v]);
                found.range = Some([low.min(v), high.max(v)]);
                found.values.push(v);
            }
            steady &= value.is_some() && !matches!((last, value), (Some(a), Some(b)) if b < a);
            last = value.or(last);
            // The arrivals count rows, so a count of n ends on row n - 1.
            if ends.is_some_and(|(from, _)| from == seq + 1) {
                found.ends[0] = value;
            }
            if ends.is_some_and(|(_, to)| to == seq + 1) {
                found.ends[1] = value;
            }
            seq += 1;
        }
    }
    found.rises = steady && found.range.is_some_and(|[low, high]| high > low);
    found
}

/// A field, and whether its numbers only rise, as a time or a counter does.
struct Read {
    info: StreamFieldInfo,
    rises: bool,
}

fn read(rows: &Snapshot, arrivals: &Arrivals) -> Vec<Read> {
    let ends = arrivals.ends(RATE_MIN_S);
    let schema = rows.schema();
    schema
        .fields()
        .iter()
        .enumerate()
        .filter(|(_, field)| !field.name().starts_with("__snr_"))
        .map(|(column, field)| {
            let first = rows.batches().first().map(|batch| batch.column(column));
            let is = |kind: fn(&dyn Array) -> bool| first.is_some_and(|c| kind(c.as_ref()));
            let kind = if is(|c| c.as_any().is::<Float64Array>()) {
                StreamFieldKind::Number
            } else if is(|c| c.as_any().is::<BooleanArray>()) {
                StreamFieldKind::Boolean
            } else {
                StreamFieldKind::Text
            };
            let found = if kind == StreamFieldKind::Number {
                numbers(rows, column, ends.map(|((_, from), (_, to))| (from, to)))
            } else {
                Numbers::default()
            };
            // Seconds rise by about one a second. The bounds are wide: rows come in bursts.
            // Milliseconds rise by 1000 and minutes by 0.02.
            let time = found.rises
                && match (ends, found.ends) {
                    (Some(((from, _), (to, _))), [Some(a), Some(b)]) => {
                        (0.5..=2.0).contains(&((b - a) / (to - from)))
                    }
                    _ => false,
                };
            Read {
                info: StreamFieldInfo {
                    name: field.name().clone(),
                    kind,
                    range: found.range,
                    domain: suggested_range(found.values, arrivals.young()),
                    time,
                },
                rises: found.rises,
            }
        })
        .collect()
}

/// The fields of stream `id`'s rows, how fast they come, and the suggested first sound.
pub(crate) fn describe(
    id: String,
    rows: Option<&Snapshot>,
    arrivals: &Arrivals,
    preferred: Option<LiveMark>,
    playing: Option<LiveSound>,
) -> StreamFieldsInfo {
    let fields = rows.map_or_else(Vec::new, |rows| read(rows, arrivals));
    let mark = mark(None, preferred, arrivals.rate());
    let suggested = playing
        .and_then(|sound| chosen_before(sound, &fields))
        .or_else(|| suggest(&fields, mark))
        .filter(|_| arrivals.settled());
    StreamFieldsInfo {
        id,
        rows: rows.map_or(0, Snapshot::num_rows),
        rows_per_s: arrivals.rate(),
        fields: fields.into_iter().map(|read| read.info).collect(),
        suggested,
    }
}

/// How a value is heard: as the listener chose in the setup, or before, else as the profile prefers
/// (SDR-38), else single notes up to [`TONES_UP_TO`] rows a second and one continuous sound
/// above (SDR-19).
fn mark(chosen: Option<LiveMark>, preferred: Option<LiveMark>, rate: Option<f64>) -> LiveMark {
    chosen.or(preferred).unwrap_or(match rate {
        Some(rate) if rate > TONES_UP_TO => LiveMark::Glide,
        _ => LiveMark::Tone,
    })
}

/// What `text`, a spec that plays a stream, lets be heard, as far as the setup can show it:
/// `None` for one with several tracks or another mark, which was written by hand. Its domain
/// is not read, because the setup takes that from the data.
pub(crate) fn sound_of(text: &str) -> Option<LiveSound> {
    let spec = sonarithm_spec::parse(text).ok()?;
    let [track] = spec.tracks.as_slice() else {
        return None;
    };
    let mark = match track.mark {
        Mark::Tone => LiveMark::Tone,
        Mark::Glide => LiveMark::Glide,
        _ => return None,
    };
    let time = spec.substrate.and_then(|substrate| substrate.time);
    Some(LiveSound {
        y: track.channels.pitch.as_ref()?.field.clone()?,
        // Any other pace plays the rows as they arrive.
        time: time
            .filter(|time| matches!(time.pace, Some(Pace::SecondsPerUnit(_))))
            .and_then(|time| time.field),
        domain: [0.0; 2],
        events: spec.analysis.is_some_and(|analysis| {
            analysis.detect == [Detector::Outliers]
                && matches!(analysis.cue, None | Some(Cue::Earcon))
        }),
        mark: Some(mark),
    })
}

/// `playing`, what the session's spec plays of this stream, with the range of what has come:
/// someone who sets it up again keeps what they chose. `None` when the stream does not have
/// its fields.
fn chosen_before(playing: LiveSound, fields: &[Read]) -> Option<LiveSound> {
    let of = |name: &str| {
        fields
            .iter()
            .find(|read| read.info.name == name)
            .and_then(|read| read.info.domain)
    };
    let domain = of(&playing.y)?;
    if let Some(time) = &playing.time {
        of(time)?;
    }
    Some(LiveSound { domain, ..playing })
}

/// The first field with numbers that moves both ways, along the time if there is one. A
/// field that only rises is a time or a counter, so it is heard only when no other moves,
/// and one that has not changed yet only when every other one is the time.
fn suggest(fields: &[Read], mark: LiveMark) -> Option<LiveSound> {
    let heard = |read: &&Read| read.info.domain.is_some();
    let moves = |read: &&Read| read.info.range.is_some_and(|[low, high]| high > low);
    let value = fields
        .iter()
        .filter(heard)
        .find(|read| moves(read) && !read.rises)
        .or_else(|| {
            let mut moving = fields.iter().filter(heard).filter(moves);
            moving.find(|read| !read.info.time)
        })
        .or_else(|| fields.iter().filter(heard).find(|read| !read.info.time))
        .or_else(|| fields.iter().find(heard))?;
    let time = fields
        .iter()
        .find(|read| read.info.time && read.info.name != value.info.name);
    Some(LiveSound {
        y: value.info.name.clone(),
        time: time.map(|read| read.info.name.clone()),
        domain: value.info.domain?,
        events: false,
        mark: Some(mark),
    })
}

/// The range to hear `values` in. Lone values far from all others do not stretch it, so that
/// one spike does not press everything else into a few notes; it sounds at the range's end
/// (F-312). While the rows are `young` there is room on both sides, but not across zero: a
/// field without a negative value is not offered one. `None` without values.
pub(crate) fn suggested_range(mut values: Vec<f64>, young: bool) -> Option<[f64; 2]> {
    values.sort_by(f64::total_cmp);
    let full = [*values.first()?, *values.last()?];
    let [mut low, mut high] = without_far(&values).unwrap_or(full);
    if young && high > low {
        let room = (high - low) * ROOM;
        // The sign of all values counts, also of those left out.
        let (least, most) = (
            if full[0] >= 0.0 { 0.0 } else { f64::MIN },
            if full[1] <= 0.0 { 0.0 } else { f64::MAX },
        );
        low = (low - room).max(least);
        high = (high + room).min(most);
    }
    Some(rounded([low, high]))
}

/// The range of `sorted` without its lone extremes; `None` when there are none to leave out.
fn without_far(sorted: &[f64]) -> Option<[f64; 2]> {
    let count = sorted.len();
    if count < FAR_MIN {
        return None;
    }
    let (lower, upper) = (*sorted.get(count / 4)?, *sorted.get(count - 1 - count / 4)?);
    let middle = upper - lower;
    // Most values are equal: how far another one is cannot be told.
    if middle <= 0.0 {
        return None;
    }
    let from = sorted.partition_point(|v| *v < lower - FAR * middle);
    let to = sorted.partition_point(|v| *v <= upper + FAR * middle);
    let far = count - (to - from);
    #[expect(clippy::cast_precision_loss, reason = "row counts stay far below 2^52")]
    let few = far == 1 || far as f64 <= FAR_SHARE * count as f64;
    (far > 0 && few).then_some([*sorted.get(from)?, *sorted.get(to - 1)?])
}

/// The finite numbers of `field` in `rows`, oldest first.
pub(crate) fn values_of(rows: &Snapshot, field: &str) -> Vec<f64> {
    let Some((column, _)) = rows.schema().column_with_name(field) else {
        return Vec::new();
    };
    rows.batches()
        .iter()
        .filter_map(|batch| batch.column(column).as_any().downcast_ref::<Float64Array>())
        .flat_map(|values| values.iter().flatten())
        .filter(|value| value.is_finite())
        .collect()
}

/// `range` rounded outwards to a step of 1, 0.1, 10 and so on that fits its width, so the
/// dialog shows short numbers. A single value gets room on both sides.
fn rounded([low, high]: [f64; 2]) -> [f64; 2] {
    let (low, high) = if high > low {
        (low, high)
    } else {
        let room = (low.abs() * 0.1).max(1.0);
        (low - room, high + room)
    };
    let exponent = ((high - low) / 2.0).log10().floor();
    let step = 10_f64.powf(exponent);
    let clean = |value: f64| {
        // 3 steps of 0.1 are 0.30000000000000004: written with the step's own decimals.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a double has at most 324 decimals"
        )]
        let decimals = (-exponent).clamp(0.0, 324.0) as usize;
        format!("{value:.decimals$}").parse().unwrap_or(value)
    };
    let (down, up) = (
        clean((low / step).floor() * step),
        clean((high / step).ceil() * step),
    );
    // Numbers beyond what a double can step through stay as they are.
    if down.is_finite() && up.is_finite() && down <= low && up >= high && up > down {
        [down, up]
    } else {
        [low, high]
    }
}

/// The parts of an open stream that a spec names: what the protocol shows of it, so no
/// folder, user name, password or query is ever written (AGENTS rule 9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Named {
    pub(crate) transport: String,
    pub(crate) target: String,
    pub(crate) topic: Option<String>,
}

impl Named {
    /// The stream `source` names, read as the protocol shows one; `None` for other sources.
    pub(crate) fn of(source: &Source) -> Option<Self> {
        let Source::Stream {
            transport,
            url,
            port,
            topic,
            path,
            ..
        } = source
        else {
            return None;
        };
        let web = || url.as_deref().map(crate::streams::shown_url);
        let (transport, target, topic) = match transport {
            Transport::Websocket => ("websocket", web(), None),
            Transport::Mqtt => ("mqtt", web(), topic.clone()),
            Transport::Osc => ("osc", port.clone(), None),
            Transport::Serial => ("serial", port.clone(), None),
            Transport::Tail => (
                "tail",
                path.as_deref()
                    .and_then(|path| path.rsplit(['/', '\\']).next())
                    .map(str::to_owned),
                None,
            ),
            // A transport this module does not know plays nothing.
            _ => return None,
        };
        Some(Self {
            transport: transport.to_owned(),
            target: target?,
            topic,
        })
    }

    /// The spec's `data.source` for it, keeping `window` (seconds, or what a spec had).
    fn source(&self, window: &Value) -> Result<Value, IpcError> {
        let key = match self.transport.as_str() {
            "websocket" | "mqtt" => "url",
            "osc" | "serial" => "port",
            "tail" => "path",
            _ => return Err(refused("this kind of stream cannot be named in a spec")),
        };
        let mut source = json!({ "kind": "stream", "transport": self.transport });
        source[key] = json!(self.target);
        if let Some(topic) = &self.topic {
            source["topic"] = json!(topic);
        }
        if !window.is_null() {
            source["window"] = window.clone();
        }
        Ok(source)
    }
}

fn refused(detail: &str) -> IpcError {
    IpcError::new(
        &codes::LIVE_SPEC,
        format!("The spec cannot play live: {detail}."),
    )
}

/// Checks `sound` against the stream's `fields`; before the first row there are none to
/// check it against, and the compile of a window says what is wrong.
fn check(sound: &LiveSound, fields: &[StreamFieldInfo]) -> Result<(), IpcError> {
    let [low, high] = sound.domain;
    if !(low.is_finite() && high.is_finite() && low < high) {
        return Err(refused("the lowest value must be below the highest"));
    }
    if sound.time.as_deref() == Some(sound.y.as_str()) {
        return Err(refused("the value and the time are the same field"));
    }
    if fields.is_empty() {
        return Ok(());
    }
    for name in std::iter::once(&sound.y).chain(&sound.time) {
        match fields.iter().find(|field| field.name == *name) {
            Some(field) if field.kind == StreamFieldKind::Number => {}
            Some(_) => {
                return Err(refused(&format!(
                    "the field `{name}` does not hold numbers"
                )));
            }
            None => return Err(refused(&format!("the stream has no field `{name}`"))),
        }
    }
    Ok(())
}

/// The spec that plays `sound` of `stream`, whose rows hold `fields`.
///
/// - **Domain:** always written, so the same value keeps its pitch from one window to the
///   next (finding 2 of the "Listen live" design).
/// - **Pace:** one second for each second of the time field, else the measured rate of the
///   rows (finding 4), so playback neither runs dry nor falls behind.
/// - **Mode:** monitoring (SDR-35, SDR-36), which uses no ticks, reference tone or legend
///   (sound-design §2).
/// - **Mark:** the one chosen, else the profile's preference (SDR-38), else tones up to 8 rows
///   a second and a glide above (SDR-19).
pub(crate) fn spec_text(
    stream: &Named,
    sound: &LiveSound,
    fields: &StreamFieldsInfo,
    preferred: Option<LiveMark>,
) -> Result<String, IpcError> {
    check(sound, &fields.fields)?;
    let rate = fields.rows_per_s.filter(|rate| *rate > 0.0);
    let mark = match mark(sound.mark, preferred, rate) {
        LiveMark::Tone => Mark::Tone,
        LiveMark::Glide => Mark::Glide,
    };
    let time = if let Some(field) = &sound.time {
        json!({ "field": field, "pace": { "secondsPerUnit": 1 } })
    } else {
        // Three digits: the rate is measured, not exact.
        let rate = format!("{:.2e}", rate.unwrap_or(UNMEASURED_RATE));
        json!({ "pace": { "pointsPerSecond": rate.parse::<f64>().unwrap_or(UNMEASURED_RATE) } })
    };
    let mut spec = json!({
        "specVersion": "0.1",
        "name": "live",
        "mode": "monitoring",
        "data": { "source": stream.source(&json!({ "s": WINDOW_S }))? },
        "substrate": { "time": time },
        "tracks": [{
            // A field's name can hold what an ID cannot, such as a space or a unit.
            "id": sonarithm_spec::track_id(&sound.y),
            "mark": mark,
            "channels": { "pitch": { "field": sound.y, "scale": { "domain": sound.domain } } }
        }],
        "context": {
            "ticks": { "enabled": false },
            "reference": { "kind": "none" },
            "legend": { "speak": "off" }
        }
    });
    if sound.events {
        spec["analysis"] = json!({ "detect": ["outliers"], "cue": "earcon" });
    }
    Ok(serde_json::to_string_pretty(&spec).unwrap_or_default())
}

/// `text` with its stream source changed to `stream`, and nothing else: its window and
/// schema stay too.
///
/// # Errors
///
/// `SNR-APP-073` when `text` does not play a stream.
pub(crate) fn with_source(text: &str, stream: &Named) -> Result<String, IpcError> {
    let mut spec: Value = serde_json::from_str(text)
        .map_err(|_| refused("the project's spec does not read as JSON"))?;
    let old = spec
        .pointer("/data/source")
        .filter(|source| source["kind"] == "stream")
        .cloned()
        .ok_or_else(|| refused("the project's spec does not play a stream"))?;
    let mut source = stream.source(&old["window"])?;
    if !old["schema"].is_null() {
        source["schema"] = old["schema"].clone();
    }
    spec["data"]["source"] = source;
    Ok(serde_json::to_string_pretty(&spec).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::float_cmp,
        reason = "the numbers are written and read back, not computed"
    )]

    use super::*;

    use sonarithm_core::TableId;
    use sonarithm_data::{Capacity, StreamTable};
    use sonarithm_stream::{MessageSchema, RowBuffer, decode};

    /// The rows of these JSON objects, as a connection keeps them.
    fn rows(messages: &[Value]) -> Snapshot {
        let first = messages.first().unwrap().as_object().unwrap();
        let schema = MessageSchema::infer(first).unwrap();
        let mut buffer = RowBuffer::new(schema.clone());
        for message in messages {
            let cells = decode::row(message.as_object().unwrap(), &schema).unwrap();
            buffer.push(cells).unwrap();
        }
        let mut table =
            StreamTable::new(TableId(0), "test", schema.arrow(), Capacity::Rows(1_000)).unwrap();
        table.append(buffer.take().unwrap()).unwrap();
        table.snapshot()
    }

    /// Rows that came one at a time, `every` seconds apart, `count` of them.
    fn arrived(count: u64, every: f64) -> Arrivals {
        let mut arrivals = Arrivals::default();
        for row in 1..=count {
            arrivals.observe(super::count(row) * every, row, ConnectionState::Connected);
        }
        arrivals
    }

    fn field<'a>(info: &'a StreamFieldsInfo, name: &str) -> &'a StreamFieldInfo {
        info.fields.iter().find(|field| field.name == name).unwrap()
    }

    const FILE: &str = "sensor.csv";

    fn file() -> Named {
        Named {
            transport: "tail".to_owned(),
            target: FILE.to_owned(),
            topic: None,
        }
    }

    fn sound(time: Option<&str>) -> LiveSound {
        LiveSound {
            y: "v".to_owned(),
            time: time.map(str::to_owned),
            domain: [0.0, 10.0],
            events: false,
            mark: None,
        }
    }

    fn spec(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn listen_live_4_the_rate_is_that_of_the_rows() {
        // One row every 5 s, and 50 rows a second in bursts of 10.
        assert!((arrived(4, 5.0).rate().unwrap() - 0.2).abs() < 1e-9);
        let mut bursts = Arrivals::default();
        for burst in 0..100 {
            bursts.observe(
                0.2 * super::count(burst),
                (burst + 1) * 10,
                ConnectionState::Connected,
            );
        }
        assert!((bursts.rate().unwrap() - 50.0).abs() < 1.0, "{bursts:?}");
        assert!(bursts.changes.len() < 130, "samples stay few: {bursts:?}");
        // Nothing to measure yet.
        assert_eq!(arrived(1, 1.0).rate(), None);
        assert_eq!(arrived(3, 0.1).rate(), None);
        // Old rows stop counting: a stream that slowed down is slow.
        let mut slowed = arrived(1_000, 0.01);
        for row in 1..=20 {
            slowed.observe(
                10.0 + 5.0 * super::count(row),
                1_000 + row,
                ConnectionState::Connected,
            );
        }
        assert!((slowed.rate().unwrap() - 0.2).abs() < 0.05, "{slowed:?}");
    }

    #[test]
    fn listen_live_7_quiet_is_ten_seconds_without_a_row_while_connected() {
        let on = ConnectionState::Connected;
        let mut arrivals = Arrivals::default();
        arrivals.observe(0.0, 0, ConnectionState::Connecting);
        arrivals.observe(60.0, 0, on);
        assert!(!arrivals.quiet(), "it has only just connected");
        arrivals.observe(70.0, 0, on);
        assert!(arrivals.quiet(), "connected, and nothing came");
        arrivals.observe(71.0, 1, on);
        assert!(!arrivals.quiet());
        arrivals.observe(81.0, 1, on);
        assert!(arrivals.quiet());
        // A pause and a lost connection are said by the connection, not as quiet.
        for state in [ConnectionState::Paused, ConnectionState::Reconnecting] {
            arrivals.observe(200.0, 1, state);
            assert!(!arrivals.quiet());
        }
        arrivals.observe(201.0, 1, on);
        assert!(!arrivals.quiet(), "the ten seconds start again");
    }

    /// A slow stream is not called quiet between two of its rows: the limit is three times
    /// its usual gap, from 10 seconds to 5 minutes.
    #[test]
    fn how_long_is_quiet_follows_the_usual_gap() {
        let on = ConnectionState::Connected;
        // Rows at each of these times; how long after the last one the stream is quiet.
        let patience = |times: &[f64]| {
            let mut arrivals = Arrivals::default();
            for (rows, at) in (1..).zip(times) {
                arrivals.observe(*at, rows, on);
            }
            let (last, rows) = (*times.last().unwrap(), arrivals.rows);
            let quiet = (1..=400_u32).find(|wait| {
                arrivals.observe(last + f64::from(*wait), rows, on);
                arrivals.quiet()
            });
            quiet.unwrap()
        };
        assert_eq!(patience(&[0.0, 0.1, 0.2, 0.3]), 10, "a fast one");
        assert_eq!(patience(&[0.0, 60.0]), 10, "one gap says little");
        assert_eq!(patience(&[0.0, 60.0, 120.0]), 180, "one row a minute");
        assert_eq!(patience(&[0.0, 3_600.0, 7_200.0]), 300, "one an hour");
        // One long gap is not the usual one, and only the newest five count.
        assert_eq!(patience(&[0.0, 20.0, 40.0, 340.0, 360.0]), 60);
        let slower = [0.0, 1.0, 2.0, 3.0, 4.0, 34.0, 64.0, 94.0];
        assert_eq!(patience(&slower), 90);

        // A pause is no gap, and the usual gap is still known after it.
        let mut arrivals = Arrivals::default();
        for (at, rows, state) in [
            (0.0, 1, on),
            (20.0, 2, on),
            (40.0, 3, on),
            (41.0, 3, ConnectionState::Paused),
            (900.0, 3, on),
            (901.0, 4, on),
        ] {
            arrivals.observe(at, rows, state);
        }
        assert_eq!(arrivals.gaps, [20.0, 20.0]);
        arrivals.observe(960.0, 4, on);
        assert!(!arrivals.quiet());
        arrivals.observe(961.0, 4, on);
        assert!(arrivals.quiet());
    }

    #[test]
    fn listen_live_setup_starts_with_the_value_over_the_seconds() {
        let messages: Vec<Value> = (0_u32..12)
            .zip([15.2, 21.7, 18.0].into_iter().cycle())
            .map(|(i, v)| json!({ "n": i, "t": f64::from(i) + 100.0, "v": v }))
            .collect();
        let info = describe(
            "s1".to_owned(),
            Some(&rows(&messages)),
            &arrived(12, 1.0),
            None,
            None,
        );
        assert_eq!(info.rows, 12);
        assert!((info.rows_per_s.unwrap() - 1.0).abs() < 1e-9);
        assert_eq!(field(&info, "v").range, Some([15.2, 21.7]));
        // `n` counts the rows, so at one row a second it cannot be told from seconds.
        assert!(field(&info, "t").time && field(&info, "n").time);
        assert!(!field(&info, "v").time);
        let suggested = info.suggested.unwrap();
        assert_eq!(suggested.y, "v");
        assert!(suggested.time.is_some());
        assert_eq!(suggested.domain, [15.0, 22.0]);
        assert!(!suggested.events, "chimes are off until they are asked for");
    }

    /// C05-T15: what has not changed yet is not suggested while something else moves.
    #[test]
    fn a_field_that_has_not_changed_is_not_suggested() {
        let suggested = |messages: &[Value]| {
            let rows = rows(messages);
            let arrivals = arrived(u64::try_from(messages.len()).unwrap(), 1.0);
            let info = describe("s1".to_owned(), Some(&rows), &arrivals, None, None);
            info.suggested.unwrap()
        };
        // `a` comes first and is 21 on every row.
        let still = |other: fn(u32) -> f64| -> Vec<Value> {
            (0_u32..12)
                .map(|i| json!({ "a": 21.0, "b": other(i), "t": 100.0 + f64::from(i) }))
                .collect()
        };
        let sound = suggested(&still(|i| f64::from(i % 4)));
        assert_eq!((sound.y.as_str(), sound.time.as_deref()), ("b", Some("t")));
        // A counter moves too, by 5 a row here, so that it is not the time.
        assert_eq!(suggested(&still(|i| f64::from(5 * i))).y, "b");
        // Beside the time alone, the still field is the one to hear.
        let alone: Vec<Value> = (0_u32..12)
            .map(|i| json!({ "a": 21.0, "t": 100.0 + f64::from(i) }))
            .collect();
        let sound = suggested(&alone);
        assert_eq!((sound.y.as_str(), sound.time.as_deref()), ("a", Some("t")));
    }

    #[test]
    fn listen_live_setup_plays_rows_as_they_arrive_without_seconds() {
        // Milliseconds and dates as text cannot be the time.
        let messages: Vec<Value> = (0..10)
            .map(|i| {
                json!({ "at": format!("2026-01-01T00:00:{i:02}Z"), "ms": 1000 * i, "ok": true,
                    "v": f64::from(i % 4) })
            })
            .collect();
        let info = describe(
            "s1".to_owned(),
            Some(&rows(&messages)),
            &arrived(10, 1.0),
            None,
            None,
        );
        assert_eq!(field(&info, "at").kind, StreamFieldKind::Text);
        assert_eq!(field(&info, "ok").kind, StreamFieldKind::Boolean);
        assert_eq!(field(&info, "at").range, None);
        assert!(info.fields.iter().all(|field| !field.time), "{info:?}");
        let suggested = info.suggested.unwrap();
        assert_eq!((suggested.y.as_str(), suggested.time), ("v", None));
    }

    #[test]
    fn listen_live_setup_suggests_nothing_without_numbers_or_before_it_can_tell() {
        let text = rows(&[json!({ "state": "open" }), json!({ "state": "shut" })]);
        let info = describe("s1".to_owned(), Some(&text), &arrived(20, 1.0), None, None);
        assert_eq!(info.suggested, None);
        let none = describe("s1".to_owned(), None, &Arrivals::default(), None, None);
        assert_eq!((none.rows, none.fields.len()), (0, 0));
        assert_eq!((none.rows_per_s, none.suggested), (None, None));
        // The first row alone does not tell the time from the value…
        let one = rows(&[json!({ "v": 3.0 })]);
        let mut first = arrived(1, 1.0);
        assert_eq!(
            describe("s1".to_owned(), Some(&one), &first, None, None).suggested,
            None
        );
        // …but nobody waits more than ten seconds.
        first.observe(11.0, 1, ConnectionState::Connected);
        let suggested = describe("s1".to_owned(), Some(&one), &first, None, None).suggested;
        assert_eq!(suggested.unwrap().domain, [2.0, 4.0]);
    }

    /// F-312: lone values far from the others do not stretch the suggested range.
    #[test]
    fn a_lone_extreme_does_not_stretch_the_suggested_range() {
        let sine = |every: u32| -> Vec<f64> {
            (1..=300_u32)
                .map(|n| match n % every {
                    0 => 400.0,
                    _ => 50.0 + 21.0 * (f64::from(n) * 0.125).sin(),
                })
                .collect()
        };
        for every in [20, 50, 300] {
            assert_eq!(
                suggested_range(sine(every), false),
                Some([20.0, 80.0]),
                "one in {every}"
            );
        }
        // One value in ten is not lone: the listener is to hear it as what it is.
        assert_eq!(suggested_range(sine(10), false), Some([0.0, 400.0]));
        // Nor can one be told among a few values.
        let few = vec![50.0, 51.0, 52.0, 400.0];
        assert_eq!(suggested_range(few, false), Some([0.0, 400.0]));
        assert_eq!(suggested_range(Vec::new(), true), None);
    }

    /// F-312: a state that is mostly the same, and two levels, keep their whole range.
    #[test]
    fn states_and_levels_keep_their_whole_range() {
        let of = |common: f64, other: f64, others: usize| {
            let mut values = vec![common; 100 - others];
            values.extend(std::iter::repeat_n(other, others));
            suggested_range(values, false).unwrap()
        };
        // Most values are equal, so nothing says how far another one is.
        assert_eq!(of(0.0, 1.0, 1), [0.0, 1.0]);
        assert_eq!(of(0.0, 1.0, 20), [0.0, 1.0]);
        assert_eq!(of(20.0, 90.0, 50), [20.0, 90.0]);
        // Two noisy levels, one of them much rarer.
        let levels: Vec<f64> = (0..100_u32)
            .map(|n| f64::from(n % 5) * 0.1 + if n % 8 == 0 { 100.0 } else { 10.0 })
            .collect();
        assert_eq!(suggested_range(levels, false), Some([10.0, 110.0]));
    }

    /// F-311: while few seconds of rows have come there is room on both sides, but none beyond
    /// zero for a field that has no value there.
    #[test]
    fn a_young_range_has_room_that_does_not_cross_zero() {
        let young = |low: f64, high: f64| suggested_range(vec![low, high], true).unwrap();
        assert_eq!(young(40.0, 80.0), [30.0, 90.0]);
        assert_eq!(young(2.0, 42.0), [0.0, 60.0]);
        assert_eq!(young(-42.0, -2.0), [-60.0, 0.0]);
        assert_eq!(young(-10.0, 30.0), [-20.0, 40.0]);
        // A single value gets its room from the rounding, young or not.
        assert_eq!(young(5.0, 5.0), [4.0, 6.0]);
        // Rows count for ten seconds, whatever their number.
        assert!(arrived(40, 0.2).young());
        assert!(!arrived(60, 0.2).young());
        assert!(!arrived(2, 60.0).young());
    }

    #[test]
    fn a_range_is_rounded_outwards_to_short_numbers() {
        assert_eq!(rounded([15.2, 21.7]), [15.0, 22.0]);
        assert_eq!(rounded([0.0, 100.0]), [0.0, 100.0]);
        assert_eq!(rounded([0.31, 0.88]), [0.3, 0.9]);
        assert_eq!(rounded([-3.4, 3.4]), [-4.0, 4.0]);
        assert_eq!(rounded([1003.0, 1897.0]), [1000.0, 1900.0]);
        assert_eq!(rounded([5.0, 5.0]), [4.0, 6.0]);
        assert_eq!(rounded([0.0, 0.0]), [-1.0, 1.0]);
        for range in [[-1e300, 1e300], [1.0, 1.0 + f64::EPSILON], [1e-320, 2e-320]] {
            let [low, high] = rounded(range);
            assert!(
                low <= range[0] && high >= range[1] && low < high,
                "{range:?}"
            );
        }
    }

    /// The written domain is what keeps a value on its pitch while the window moves: without
    /// one the scale is fitted to each window again.
    #[test]
    fn listen_live_2_the_spec_always_writes_the_domain() {
        for time in [None, Some("t")] {
            let fields = describe("s1".to_owned(), None, &Arrivals::default(), None, None);
            let text = spec_text(&file(), &sound(time), &fields, None).unwrap();
            assert!(crate::live::plan(&text).is_ok(), "{text}");
            let spec = spec(&text);
            assert_eq!(
                spec["tracks"][0]["channels"]["pitch"]["scale"]["domain"],
                json!([0.0, 10.0])
            );
            assert_eq!(spec["mode"], "monitoring");
            assert_eq!(spec["data"]["source"]["window"], json!({ "s": 30 }));
        }
    }

    #[test]
    fn listen_live_4_the_pace_and_the_mark_follow_the_stream() {
        let written = |time: Option<&str>, every: f64, preferred| {
            let fields = describe("s1".to_owned(), None, &arrived(40, every), None, None);
            let spec = spec(&spec_text(&file(), &sound(time), &fields, preferred).unwrap());
            (
                spec["substrate"]["time"]["pace"].clone(),
                spec["tracks"][0]["mark"].clone(),
            )
        };
        assert_eq!(
            written(None, 0.5, None),
            (json!({ "pointsPerSecond": 2.0 }), json!("tone"))
        );
        // SDR-19: above 8 rows a second single tones blur.
        assert_eq!(written(None, 0.1, None).1, "glide");
        assert_eq!(
            written(Some("t"), 0.1, None),
            (json!({ "secondsPerUnit": 1 }), json!("glide"))
        );
        // SDR-38: the profile's preference wins.
        assert_eq!(written(None, 0.1, Some(LiveMark::Tone)).1, "tone");
    }

    /// SDR-38: the listener chooses between single notes and one continuous sound. The setup
    /// starts with what the app core chose before there was a choice, so nothing changes for
    /// a request without one, nor for a suggestion that is sent back as it came.
    #[test]
    fn sdr_38_the_choice_of_the_mark_wins_and_starts_with_the_default() {
        let messages: Vec<Value> = (0_u32..40)
            .map(|n| json!({ "v": f64::from(n % 7) }))
            .collect();
        let rows = rows(&messages);
        let (tone, glide) = (LiveMark::Tone, LiveMark::Glide);
        for (every, preferred, default) in [
            (0.5, None, tone),
            // SDR-19: above 8 rows a second single tones blur.
            (0.1, None, glide),
            (0.1, Some(tone), tone),
            (0.5, Some(glide), glide),
        ] {
            let fields = describe(
                "s1".to_owned(),
                Some(&rows),
                &arrived(40, every),
                preferred,
                None,
            );
            let mark = |mark: Option<LiveMark>| {
                let sound = LiveSound {
                    mark,
                    ..fields.suggested.clone().unwrap()
                };
                let text = spec_text(&file(), &sound, &fields, preferred).unwrap();
                spec(&text)["tracks"][0]["mark"].clone()
            };
            let case = format!("a row every {every} s, preferred {preferred:?}");
            assert_eq!(
                fields.suggested.as_ref().unwrap().mark,
                Some(default),
                "{case}"
            );
            assert_eq!(mark(None), json!(default), "{case}");
            for chosen in [tone, glide] {
                assert_eq!(mark(Some(chosen)), json!(chosen), "{case}");
            }
        }
    }

    /// SDR-38: a setup that is opened again starts with what was chosen before, in the range of
    /// what has come since. A spec that the setup cannot show is no choice.
    #[test]
    fn sdr_38_a_setup_starts_again_with_what_was_chosen() {
        let messages: Vec<Value> = (0_u32..12)
            .map(|n| json!({ "t": f64::from(n), "a": f64::from(n % 4), "b": f64::from(n % 5) }))
            .collect();
        let rows = rows(&messages);
        let arrivals = arrived(12, 1.0);
        let info = |playing| {
            describe(
                "s1".to_owned(),
                Some(&rows),
                &arrivals,
                Some(LiveMark::Tone),
                playing,
            )
        };
        let first = info(None).suggested.unwrap();
        assert_eq!((first.y.as_str(), first.mark), ("a", Some(LiveMark::Tone)));
        let chosen = LiveSound {
            y: "b".to_owned(),
            time: None,
            domain: [1.0, 2.0],
            events: true,
            mark: Some(LiveMark::Glide),
        };
        let text = spec_text(&file(), &chosen, &info(None), None).unwrap();
        let again = info(sound_of(&text)).suggested.unwrap();
        let expected = LiveSound {
            domain: field(&info(None), "b").domain.unwrap(),
            ..chosen.clone()
        };
        assert_eq!(again, expected);
        // With a time it is kept too.
        let timed = LiveSound {
            time: Some("t".to_owned()),
            events: false,
            ..chosen
        };
        let text = spec_text(&file(), &timed, &info(None), None).unwrap();
        let again = info(sound_of(&text)).suggested.unwrap();
        assert_eq!((again.time.as_deref(), again.events), (Some("t"), false));

        // Written by hand: more tracks, another mark, or fields that the stream does not have.
        let written: Value = serde_json::from_str(&text).unwrap();
        let by_hand = |change: &dyn Fn(&mut Value)| {
            let mut spec = written.clone();
            change(&mut spec);
            info(sound_of(&spec.to_string())).suggested.unwrap()
        };
        assert_eq!(
            by_hand(&|spec| {
                let mut second = spec["tracks"][0].clone();
                second["id"] = json!("second");
                spec["tracks"].as_array_mut().unwrap().push(second);
            }),
            first
        );
        assert_eq!(
            by_hand(&|spec| spec["tracks"][0]["mark"] = json!("grain")),
            first
        );
        assert_eq!(
            by_hand(&|spec| spec["tracks"][0]["channels"]["pitch"]["field"] = json!("gone")),
            first
        );
        assert_eq!(
            by_hand(&|spec| spec["substrate"]["time"]["field"] = json!("gone")),
            first
        );
    }

    #[test]
    fn listen_live_chimes_are_the_outliers_detector() {
        let fields = describe("s1".to_owned(), None, &Arrivals::default(), None, None);
        let text = |events| {
            let sound = LiveSound {
                events,
                ..sound(None)
            };
            spec(&spec_text(&file(), &sound, &fields, None).unwrap())
        };
        assert_eq!(text(true)["analysis"]["detect"], json!(["outliers"]));
        assert!(text(false)["analysis"].is_null());
    }

    #[test]
    fn a_sound_the_stream_cannot_play_is_refused_by_name() {
        let rows = rows(&[json!({ "v": 1.0, "name": "a" })]);
        let fields = describe("s1".to_owned(), Some(&rows), &arrived(1, 1.0), None, None);
        let refusal = |sound: LiveSound| {
            let err = spec_text(&file(), &sound, &fields, None).unwrap_err();
            assert_eq!(err.code, "SNR-APP-073");
            err.message
        };
        let with = |y: &str, time: Option<&str>, domain| LiveSound {
            y: y.to_owned(),
            time: time.map(str::to_owned),
            domain,
            events: false,
            mark: None,
        };
        assert!(refusal(with("w", None, [0.0, 1.0])).contains("no field `w`"));
        assert!(refusal(with("name", None, [0.0, 1.0])).contains("`name` does not hold numbers"));
        assert!(refusal(with("v", Some("v"), [0.0, 1.0])).contains("same field"));
        assert!(refusal(with("v", None, [1.0, 1.0])).contains("below the highest"));
        assert!(refusal(with("v", None, [f64::NAN, 1.0])).contains("below the highest"));
    }

    #[test]
    fn keeping_the_sound_changes_only_the_source() {
        let old = json!({
            "specVersion": "0.4",
            "mode": "monitoring",
            "data": { "source": { "kind": "stream", "transport": "websocket",
                "url": "ws://old.example/feed", "window": { "s": 12 } },
                "fields": { "v": { "unit": "°C" } } },
            "substrate": { "time": { "pace": { "pointsPerSecond": 2 } } },
            "tracks": [{ "id": "mine", "mark": "tone", "channels": { "pitch": { "field": "v" } } }]
        });
        let topic = Named {
            transport: "mqtt".to_owned(),
            target: "mqtt://new.example".to_owned(),
            topic: Some("lab/1".to_owned()),
        };
        let mut new = spec(&with_source(&old.to_string(), &topic).unwrap());
        assert_eq!(
            new["data"]["source"],
            json!({ "kind": "stream", "transport": "mqtt", "url": "mqtt://new.example",
                "topic": "lab/1", "window": { "s": 12 } })
        );
        new["data"]["source"] = old["data"]["source"].clone();
        assert_eq!(new, old);
        let file_spec = json!({ "data": { "source": { "kind": "dataset", "id": "d1" } } });
        let err = with_source(&file_spec.to_string(), &topic).unwrap_err();
        assert_eq!(err.code, "SNR-APP-073");
    }

    /// A spec is compared with an open stream by what the protocol shows of both, so a
    /// hand-written address with a password or a folder still finds its stream.
    #[test]
    fn a_spec_names_a_stream_as_the_protocol_shows_it() {
        let named = |source: Value| {
            Named::of(&serde_json::from_value::<Source>(source).unwrap())
                .map(|named| (named.transport, named.target, named.topic))
        };
        let shown = |transport: &str, target: &str, topic: Option<&str>| {
            Some((
                transport.to_owned(),
                target.to_owned(),
                topic.map(str::to_owned),
            ))
        };
        assert_eq!(
            named(json!({ "kind": "stream", "transport": "websocket",
                "url": "ws://ann:secret@host/feed?token=1" })),
            shown("websocket", "ws://host/feed", None)
        );
        assert_eq!(
            named(json!({ "kind": "stream", "transport": "tail", "path": "C:\\data\\sensor.csv" })),
            shown("tail", FILE, None)
        );
        assert_eq!(
            named(
                json!({ "kind": "stream", "transport": "mqtt", "url": "mqtt://host", "topic": "a" })
            ),
            shown("mqtt", "mqtt://host", Some("a"))
        );
        assert_eq!(named(json!({ "kind": "dataset", "id": "d1" })), None);
    }
}
