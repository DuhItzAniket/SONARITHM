// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Live playback of a stream (B06-T07; FR-005, PB-11).
//!
//! `live_start` plays an open stream through the session's spec, whose source must be a
//! stream. A worker thread compiles the spec against the stream's newest window about
//! once a second ([`sonarithm::Sonarithm::compile_stream`]) and places each window's
//! Score on the stream's own timeline ([`sonarithm_core::Score::offset`]): a row keeps
//! its Score time from one window to the next. The transport swaps each Score in while it
//! plays (`Player::swap`), so playback goes on from the same position and never stops at
//! a window's end; it trails the newest data by [`LAG`].
//!
//! The worker reads the stream through a snapshot ([`sonarithm_data::Snapshot`]), so the
//! connection keeps appending while a window compiles. Memory stays bounded by the
//! stream's own capacity; the compile sees only the spec's `window` when it has one.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sonarithm::{Compiled, Datasets, Snapshot, Sonarithm, Spec};
use sonarithm_audaxis::announce::{Composer, Settings};
use sonarithm_core::diagnostic::{Diagnostic, SpecPointer};
use sonarithm_core::engine::Budget;
use sonarithm_core::{Score, ScoreEvent, Seconds};
use sonarithm_i18n::Localizer;
use sonarithm_render::EarconSound;
use sonarithm_spec::codes::DEFAULT_LIVE_WINDOW;
use sonarithm_spec::defaults::DEFAULT_LIVE_WINDOW_S;
use sonarithm_spec::track::Domain;
use sonarithm_spec::{Pace, Source};
use sonarithm_stream::TableReader;

use crate::alarms::LiveAlarm;
use crate::codes;
use crate::ipc::IpcError;
use crate::listen;
use crate::transport::{AboutSound, LiveFeed};

/// How often the worker compiles the newest window.
pub(crate) const PERIOD: Duration = Duration::from_secs(1);

/// How far the playhead trails the newest data, in Score seconds: one compile period
/// plus room for a late window. A proposal, like every live default, until the B06
/// evaluation (sound-design §10.7; TODO(verify) with HP-11).
pub(crate) const LAG: f64 = 2.0;

/// A time this many seconds before the latest one means that the stream's clock started
/// again; less is a row that came out of order. Seconds of sound, so that a time field may
/// count in any unit. A proposal, like [`LAG`].
const RESTART_BACK: f64 = 5.0;

/// How long rows from before a restart are kept on the timeline, in Score seconds: until the
/// playhead has passed them, also while it catches up ([`LAG`] is where it belongs). It is
/// never further behind than a window is long, or rows would have left the window.
const KEPT_S: f64 = DEFAULT_LIVE_WINDOW_S as f64 + 3.0 * LAG;

/// Room in the longest Score for the last sound of a window, which starts at its newest row
/// and lasts longer.
const LAST_SOUND_S: f64 = 60.0;

/// Many values are outside the range that is heard when at least this share of the newest
/// ones, and [`OUTSIDE_MIN`] of them, are outside at one end (F-311, INFER).
const OUTSIDE_SHARE: f64 = 0.1;
/// See [`OUTSIDE_SHARE`].
const OUTSIDE_MIN: usize = 3;
/// The newest values are those of the window, and at least this many, for a slow sensor. Fewer
/// say nothing yet (INFER).
const NEWEST_MIN: u64 = 10;
/// …nor does a listening that has just begun (INFER).
const JUDGED_AFTER: Duration = Duration::from_secs(10);

/// How a live spec spaces rows in time (its pace, 07 NUMISONA `encode`).
#[derive(Clone, Debug, PartialEq)]
enum Timing {
    /// `secondsPerUnit` over a time field: Score time follows the field.
    PerUnit { field: String, seconds: f64 },
    /// `pointsPerSecond`, or units without a time field: every row is one step.
    PerRow { seconds: f64 },
}

/// What the worker needs from the effective spec.
pub(crate) struct LivePlan {
    spec: Spec,
    timing: Timing,
    /// The time field, which orders the rows.
    time: Option<String>,
    /// The spec's `window`, or the default.
    window: Window,
    /// [`RESTART_BACK`] in the time field's units.
    back: f64,
    /// The fields heard as pitch in a range the spec writes.
    ranged: Vec<Ranged>,
    /// What the user should know about the spec: that the window is the default.
    pub(crate) warning: Option<Diagnostic>,
}

/// A track whose pitch has a written range. A value outside sounds at its nearest end.
#[derive(Clone, Debug, PartialEq)]
struct Ranged {
    field: String,
    /// The lowest and highest value.
    range: [f64; 2],
    /// The ends, low and high, that were said to have many values beyond them.
    said: [bool; 2],
}

/// The tracks that say what values they can tell apart. Those with a filter or a transform are
/// left out, because the stream's rows are not what they play.
fn ranged(spec: &sonarithm_spec::Spec) -> Vec<Ranged> {
    if !spec.transform.is_empty() {
        return Vec::new();
    }
    spec.tracks
        .iter()
        .filter(|track| track.filter.is_none())
        .filter_map(|track| {
            let pitch = track.channels.pitch.as_ref()?;
            let Some(Domain::Range([a, b])) = pitch.scale.as_ref()?.domain else {
                return None;
            };
            Some(Ranged {
                field: pitch.field.clone()?,
                range: [a.min(b), a.max(b)],
                said: [false; 2],
            })
        })
        .collect()
}

/// Many of a field's newest values are outside the range that is heard, so they all sound as
/// the same note (F-311).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OutOfRange {
    pub(crate) field: String,
    /// Whether they are below and above it.
    pub(crate) ends: [bool; 2],
    /// The range that is heard.
    pub(crate) range: [f64; 2],
    /// Whether most of those values are inside the range that the setup would suggest now.
    pub(crate) better: bool,
}

impl Ranged {
    /// Whether `newest`, the newest values heard, are often outside at an end that was not said
    /// yet; `all` gives every value kept, for the suggestion.
    fn judge(&mut self, newest: &[f64], all: impl FnOnce() -> Vec<f64>) -> Option<OutOfRange> {
        let [low, high] = self.range;
        #[expect(clippy::cast_precision_loss, reason = "row counts stay far below 2^52")]
        let many = |count: usize| {
            count >= OUTSIDE_MIN && count as f64 >= OUTSIDE_SHARE * newest.len() as f64
        };
        let beyond = [
            newest.iter().filter(|v| **v < low).count(),
            newest.iter().filter(|v| **v > high).count(),
        ];
        let ends = [
            many(beyond[0]) && !self.said[0],
            many(beyond[1]) && !self.said[1],
        ];
        if ends == [false; 2] {
            return None;
        }
        self.said = [self.said[0] || ends[0], self.said[1] || ends[1]];
        let better = listen::suggested_range(all(), false).is_some_and(|[from, to]| {
            let gone = |v: &&f64| (ends[0] && **v < low) || (ends[1] && **v > high);
            let outside = newest.iter().filter(gone).count();
            let inside = newest
                .iter()
                .filter(gone)
                .filter(|v| from <= **v && **v <= to)
                .count();
            2 * inside > outside
        });
        Some(OutOfRange {
            field: self.field.clone(),
            ends,
            range: self.range,
            better,
        })
    }
}

/// Which rows a window compiles (`data.source.window`).
#[derive(Clone, Debug, PartialEq)]
enum Window {
    /// The rows within this many of the time field's units of its newest value.
    Time { field: String, units: f64 },
    /// The newest rows: as many as play in the window at the pace.
    Rows(u64),
}

impl std::fmt::Debug for LivePlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LivePlan")
            .field("timing", &self.timing)
            .field("window", &self.window)
            .finish_non_exhaustive()
    }
}

/// Whether the effective spec text plays a stream.
pub(crate) fn is_stream(effective: &str) -> bool {
    sonarithm_spec::parse(effective)
        .is_ok_and(|spec| matches!(spec.data.source, Source::Stream { .. }))
}

/// Reads the live timing from the effective spec text.
///
/// # Errors
///
/// `SNR-APP-073` when the source is not a stream, the pace is a total duration or the window
/// is longer than a Score may last; the spec's own error when it does not parse.
pub(crate) fn plan(effective: &str) -> Result<LivePlan, IpcError> {
    let refused = |detail: &str| {
        IpcError::new(
            &codes::LIVE_SPEC,
            format!("The spec cannot play live: {detail}."),
        )
    };
    let parsed = sonarithm_spec::parse(effective).map_err(|diagnostics| {
        diagnostics
            .iter()
            .next()
            .map_or_else(|| refused("it does not parse"), IpcError::from_diagnostic)
    })?;
    let (parsed, _) = sonarithm_spec::defaults::apply_defaults(&parsed);
    let Source::Stream { window, .. } = &parsed.data.source else {
        return Err(refused("its data source is not a stream"));
    };
    let time = parsed.substrate.as_ref().and_then(|s| s.time.as_ref());
    let field = time.and_then(|t| t.field.clone());
    let pace = time.and_then(|t| t.pace).unwrap_or(Pace::PointsPerSecond(
        sonarithm_spec::defaults::DEFAULT_POINTS_PER_SECOND,
    ));
    let timing = match (pace, &field) {
        (Pace::SecondsPerUnit(seconds), Some(field)) => Timing::PerUnit {
            field: field.clone(),
            seconds,
        },
        (Pace::SecondsPerUnit(seconds), None) => Timing::PerRow { seconds },
        (Pace::PointsPerSecond(rate), _) => Timing::PerRow {
            seconds: 1.0 / rate,
        },
        _ => {
            return Err(refused(
                "a pace of a total duration has no fixed place for new rows; use secondsPerUnit or pointsPerSecond",
            ));
        }
    };
    let spec = Spec::from_json_str(effective).map_err(|err| refused(&err.to_string()))?;
    let written = window.map(sonarithm_spec::values::DurationValue::seconds);
    check_length(written, field.is_some(), &timing).map_err(|detail| refused(&detail))?;
    let default = f64::from(DEFAULT_LIVE_WINDOW_S);
    let window = match (written, &field, &timing) {
        // The default is in seconds of sound: the time field can count in any unit, or not
        // be what the pace follows.
        (None, _, Timing::PerUnit { field, seconds }) => Window::Time {
            field: field.clone(),
            units: default / seconds,
        },
        (Some(units), Some(field), _) => Window::Time {
            field: field.clone(),
            units,
        },
        (written, _, Timing::PerRow { seconds } | Timing::PerUnit { seconds, .. }) => {
            Window::Rows(rows_in(written.unwrap_or(default), *seconds))
        }
    };
    let back = match &timing {
        Timing::PerUnit { seconds, .. } => RESTART_BACK / seconds,
        Timing::PerRow { .. } => RESTART_BACK,
    };
    let warning = written.is_none().then(|| {
        Diagnostic::new(
            &DEFAULT_LIVE_WINDOW,
            format!(
                "This live spec has no window, so the newest {DEFAULT_LIVE_WINDOW_S} seconds of sound are used. Write `data.source.window` to choose."
            ),
        )
        .at(SpecPointer::root().key("data").key("source"))
    });
    Ok(LivePlan {
        spec,
        timing,
        time: field,
        window,
        back,
        ranged: ranged(&parsed),
        warning,
    })
}

/// Refuses a `written` window that is longer, in seconds of sound, than a Score may last: its
/// windows would compile until the stream had filled it, hours later. With a time field that
/// the pace does not follow, how long the rows of a window sound is not known here.
fn check_length(written: Option<f64>, has_field: bool, timing: &Timing) -> Result<(), String> {
    let (sound, last) = match (written, timing) {
        (Some(units), Timing::PerUnit { seconds, .. }) => (units * seconds, *seconds),
        (Some(window), Timing::PerRow { seconds }) if !has_field => (window, *seconds),
        _ => return Ok(()),
    };
    let longest = Budget::default().max_duration.0 - last.max(LAST_SOUND_S);
    if sound <= longest {
        return Ok(());
    }
    Err(format!(
        "its window is {:.0} minutes of sound, and a live window can have at most {:.0}",
        sound / 60.0,
        (longest / 60.0).floor()
    ))
}

/// How many rows of `each` seconds play in `window` seconds: at least one.
fn rows_in(window: f64, each: f64) -> u64 {
    let rows = (window / each).ceil();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a finite count of at least 1; a larger one saturates"
    )]
    if rows.is_finite() && rows >= 1.0 {
        rows as u64
    } else {
        1
    }
}

/// How the worker words the stream's alarms.
pub(crate) struct Said {
    /// The stream's ID.
    pub(crate) stream: String,
    /// The listener's verbosity when monitoring started.
    pub(crate) settings: Settings,
    /// The catalogue; without it no alarm has a text.
    pub(crate) localizer: Option<Localizer>,
}

/// The worker thread; it stops when dropped.
pub(crate) struct LiveWorker {
    stop: Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for LiveWorker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveWorker").finish_non_exhaustive()
    }
}

impl LiveWorker {
    /// Starts compiling `plan` against `reader`'s stream and feeding the transport.
    pub(crate) fn spawn(
        snr: Sonarithm,
        plan: LivePlan,
        said: Said,
        datasets: Datasets,
        reader: TableReader,
        feed: LiveFeed,
    ) -> Result<Self, IpcError> {
        let (stop, stopped) = mpsc::channel();
        let mut run = Run {
            snr,
            plan,
            said,
            datasets,
            reader,
            feed,
            clock: None,
            started_again: 0,
            unheard: None,
            end: 0.0,
            seen: None,
            began: None,
            last_error: None,
        };
        let thread = std::thread::Builder::new()
            .name("sonarithm-live".to_owned())
            .spawn(move || {
                loop {
                    run.step();
                    match stopped.recv_timeout(PERIOD) {
                        Err(RecvTimeoutError::Timeout) => {}
                        Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .map_err(|err| {
                IpcError::new(
                    &codes::CONTROL_THREAD,
                    format!("Live playback could not start: {err}."),
                )
            })?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for LiveWorker {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Run {
    snr: Sonarithm,
    plan: LivePlan,
    said: Said,
    datasets: Datasets,
    reader: TableReader,
    feed: LiveFeed,
    /// Where the stream's own clock is on the timeline.
    clock: Option<Clock>,
    /// The row at which the stream's clock last started again, or 0.
    started_again: u64,
    /// The last window from before that. Playback runs behind the newest data, so its end is
    /// still to be heard when the clock starts again.
    unheard: Option<Unheard>,
    /// Where the last window ended on the timeline, in Score seconds.
    end: f64,
    /// One past the newest row compiled.
    seen: Option<u64>,
    /// When the first window came, and one past its newest row: from there on rows are heard.
    began: Option<(Instant, u64)>,
    last_error: Option<String>,
}

impl Run {
    /// Compiles the newest window if rows arrived since the last one.
    fn step(&mut self) {
        let Some(snapshot) = self.reader.read(sonarithm_data::StreamTable::snapshot) else {
            return;
        };
        if snapshot.num_rows() == 0 || self.seen == Some(snapshot.next_seq()) {
            return;
        }
        let before = self.seen.replace(snapshot.next_seq());
        let first = before.is_none();
        self.began
            .get_or_insert_with(|| (Instant::now(), snapshot.next_seq()));
        let again = self.plan.clock_start(&snapshot);
        if again > self.started_again {
            self.started_again = again;
            // The first window starts wherever the stream is.
            if !first {
                self.start_again(&snapshot.before(again));
            }
        }
        if let Some(mut score) = self.compile(&snapshot) {
            if let Some(unheard) = &self.unheard {
                if score.0.header.duration.0 > unheard.until {
                    self.unheard = None;
                } else {
                    unheard.put_before(&mut score.0);
                }
            }
            // Rows that no window had: more came at once than one holds.
            let missed = before.is_some_and(|seen| seen.max(again) < score.2);
            self.feed.score(score.0, score.1, score.2);
            if missed {
                self.feed.about_sound(AboutSound::NotPlayed);
            }
        }
        self.judge_ranges(&snapshot);
    }

    /// Reports the fields whose newest values are often outside the range that is heard.
    fn judge_ranges(&mut self, snapshot: &Snapshot) {
        let Some((since, from)) = self.began else {
            return;
        };
        let heard = snapshot.next_seq().saturating_sub(from);
        if heard < NEWEST_MIN || since.elapsed() < JUDGED_AFTER {
            return;
        }
        let window = self.plan.window(snapshot).num_rows();
        let newest = snapshot.last(window.max(NEWEST_MIN).min(heard));
        for ranged in &mut self.plan.ranged {
            if ranged.said == [true; 2] {
                continue;
            }
            let field = ranged.field.clone();
            let values = listen::values_of(&newest, &field);
            if let Some(found) = ranged.judge(&values, || listen::values_of(snapshot, &field)) {
                self.feed.about_sound(AboutSound::OutOfRange(found));
            }
        }
    }

    /// The stream's clock has started again after the rows `old`: compiles their last window,
    /// which can have rows that no window had yet, and keeps it until it has been heard. The
    /// new clock goes on where it ends.
    fn start_again(&mut self, old: &Snapshot) {
        if let Some((mut score, alarms, first_row)) = self.compile(old) {
            if let Some(unheard) = &self.unheard {
                unheard.put_before(&mut score);
            }
            self.unheard = Some(Unheard {
                until: self.end + KEPT_S,
                score: score.clone(),
            });
            self.feed.score(score, alarms, first_row);
        }
        if matches!(self.plan.timing, Timing::PerUnit { .. }) {
            self.clock = None;
        }
    }

    /// The newest window of `rows` as a Score on the stream's timeline, with its alarms and
    /// its first row; `None`, and the reason is said, when it does not compile.
    fn compile(&mut self, rows: &Snapshot) -> Option<(Score, Vec<LiveAlarm>, u64)> {
        let window = self.plan.window(rows);
        let offset = self.offset(&window);
        match self
            .snr
            .compile_stream(&self.plan.spec, &self.datasets, &window)
        {
            Ok(compiled) => {
                let alarms = self.alarms(&compiled, window.first_seq(), offset);
                let mut score = compiled.into_score();
                score.offset(Seconds(offset));
                self.end = score.header.duration.0;
                self.last_error = None;
                Some((score, alarms, window.first_seq()))
            }
            Err(err) => {
                let error = crate::app::first_error(&err);
                if self.last_error.as_ref() != Some(&error.message) {
                    self.last_error = Some(error.message.clone());
                    self.feed.failed(error.message);
                }
                None
            }
        }
    }

    /// The configured alarms of a window that starts at row `first` of the stream and at
    /// `offset` on its timeline, with their texts (08 §4).
    fn alarms(&self, compiled: &Compiled, first: u64, offset: f64) -> Vec<LiveAlarm> {
        let (Some(localizer), Some(tree)) = (&self.said.localizer, compiled.nav()) else {
            return Vec::new();
        };
        let composer = Composer::new(localizer, self.said.settings.clone());
        let length = EarconSound::Alarm.duration().0;
        compiled
            .alarms()
            .into_iter()
            .filter_map(|event| {
                let (detector, row) = (event.detector?, event.src?);
                let track = event.track.as_ref();
                let announcement = composer
                    .alarm(tree, &detector, track, row)
                    .or_else(|_| composer.alarm_not_worded().map(Some))
                    .ok()??;
                Some(LiveAlarm {
                    stream: self.said.stream.clone(),
                    condition: match track {
                        Some(track) => format!("{detector} {track}"),
                        None => detector.to_string(),
                    },
                    row: first + row.row,
                    sounded_s: offset + event.t.0 + length,
                    announcement,
                })
            })
            .collect()
    }

    /// Where `window` starts on the stream's timeline, in Score seconds. A clock that has just
    /// started, or started again, goes on after everything before it.
    fn offset(&mut self, window: &Snapshot) -> f64 {
        let (here, scale) = match &self.plan.timing {
            Timing::PerUnit { field, seconds } => {
                let Some((earliest, _)) = window.time_span(field) else {
                    return self.end;
                };
                (earliest, *seconds)
            }
            #[expect(
                clippy::cast_precision_loss,
                reason = "sequence numbers stay far below 2^52"
            )]
            Timing::PerRow { seconds } => (window.first_seq() as f64, *seconds),
        };
        let clock = self.clock.get_or_insert(Clock {
            start: here,
            at: self.end,
        });
        clock.at + (here - clock.start).max(0.0) * scale
    }
}

/// How the stream's own clock (its time field, or its row numbers) maps to the timeline.
struct Clock {
    /// The clock's value at [`Clock::at`].
    start: f64,
    /// Where that is on the timeline, in Score seconds.
    at: f64,
}

/// A window from before the stream's clock started again, on the stream's timeline.
struct Unheard {
    score: Score,
    /// A timeline that is longer than this has it behind the playhead.
    until: f64,
}

impl Unheard {
    /// Puts its events before those of `score`, for playback: the rows they name are those of
    /// their own window. Only the newest ones, so that a clock that starts again every few
    /// seconds does not gather them for ever.
    fn put_before(&self, score: &mut Score) {
        let from = score.header.duration.0 - KEPT_S;
        let kept = |event: &&ScoreEvent| event.start().0 >= from;
        for old in &self.score.tracks {
            if let Some(track) = score.tracks.iter_mut().find(|track| track.id == old.id) {
                track
                    .events
                    .splice(0..0, old.events.iter().filter(kept).cloned());
            } else {
                let mut old = old.clone();
                old.events.retain(|event| kept(&event));
                score.tracks.push(old);
            }
        }
        score
            .markers
            .splice(0..0, self.score.markers.iter().cloned());
    }
}

impl LivePlan {
    /// The row of `rows` at which the stream's clock last started again; 0 when it did not.
    fn clock_start(&self, rows: &Snapshot) -> u64 {
        let Some(field) = &self.time else {
            return 0;
        };
        let first = rows.since_restart(field, self.back).first_seq();
        if first > rows.first_seq() { first } else { 0 }
    }

    /// The rows of `rows` that the next window compiles.
    pub(crate) fn window(&self, rows: &Snapshot) -> Snapshot {
        // Only rows on the clock the newest ones have: older rows of a restarted sensor have
        // later times, and would hold the new ones back until it had caught up.
        let rows = match &self.time {
            Some(field) => rows.since_restart(field, self.back),
            None => rows.clone(),
        };
        match &self.window {
            Window::Time { field, units } => rows.within(field, *units),
            Window::Rows(count) => rows.last(*count),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(source: &str, substrate: &str) -> String {
        format!(
            r#"{{"specVersion": "0.1", "data": {{"source": {source}}}, {substrate} "tracks": [{{"id": "v", "mark": "tone", "channels": {{"pitch": {{"field": "v"}}}}}}]}}"#
        )
    }

    const STREAM: &str =
        r#"{"kind": "stream", "transport": "tail", "path": "/data/live.csv", "window": {"s": 10}}"#;

    #[test]
    fn the_timing_follows_the_pace() {
        let per_unit = plan(&spec(
            STREAM,
            r#""substrate": {"time": {"field": "t", "pace": {"secondsPerUnit": 0.5}}},"#,
        ))
        .unwrap();
        assert_eq!(
            per_unit.timing,
            Timing::PerUnit {
                field: "t".to_owned(),
                seconds: 0.5
            }
        );
        assert_eq!(
            per_unit.window,
            Window::Time {
                field: "t".to_owned(),
                units: 10.0
            }
        );
        // The spec's default pace, 3 points per second (SDR-19), steps by rows.
        let default = plan(&spec(STREAM, "")).unwrap();
        assert_eq!(default.timing, Timing::PerRow { seconds: 1.0 / 3.0 });
        // Without a time field the window is as many rows as play in it (finding 3).
        assert_eq!(default.window, Window::Rows(30));
    }

    /// F-268: the default window is 30 seconds of sound, whatever the time field counts in and
    /// whether or not the pace follows it. A written window keeps its meaning and no warning.
    #[test]
    fn a_live_spec_without_a_window_has_thirty_seconds_of_sound() {
        let bare = STREAM.replace(r#", "window": {"s": 10}"#, "");
        let time = |pace: &str| format!(r#""substrate": {{"time": {{"field": "t", {pace}}}}},"#);
        let of = |substrate: &str| plan(&spec(&bare, substrate)).unwrap();
        // Seconds, and milliseconds.
        for (per_unit, units) in [("1", 30.0), ("0.001", 30_000.0)] {
            let plan = of(&time(&format!(
                r#""pace": {{"secondsPerUnit": {per_unit}}}"#
            )));
            assert!(
                matches!(&plan.window, Window::Time { field, units: found }
                    if field == "t" && (found - units).abs() < 1e-6),
                "{:?}",
                plan.window
            );
            // So is the jump back that means a restart.
            assert!((plan.back - units / 6.0).abs() < 1e-6, "{}", plan.back);
        }
        let by_rows = of(&time(r#""pace": {"pointsPerSecond": 20}"#));
        assert_eq!(by_rows.window, Window::Rows(600));
        assert_eq!(of("").window, Window::Rows(90));
        let warning = by_rows.warning.unwrap();
        assert_eq!(warning.code.as_str(), "SNR-SPEC-049");
        assert!(
            warning.message.contains("30 seconds of sound"),
            "{}",
            warning.message
        );
        assert!(plan(&spec(STREAM, "")).unwrap().warning.is_none());
    }

    /// F-268: a window longer than a Score may last is refused at the start, not when the
    /// stream has filled it. The limit itself is refused too: the last sound comes on top.
    #[test]
    fn a_window_longer_than_a_score_is_refused_at_the_start() {
        let limit = Budget::default().max_duration.0;
        let with = |seconds: f64, substrate: &str| {
            let source = STREAM.replace("10}", &format!("{seconds}}}"));
            plan(&spec(&source, substrate))
        };
        let per_unit = |pace: &str| {
            format!(
                r#""substrate": {{"time": {{"field": "t", "pace": {{"secondsPerUnit": {pace}}}}}}},"#
            )
        };
        for substrate in ["", &per_unit("1")] {
            let refused = with(limit, substrate).unwrap_err();
            assert_eq!(refused.code, "SNR-APP-073");
            assert!(
                refused.message.contains("360 minutes"),
                "{}",
                refused.message
            );
            assert!(with(limit - 60.0, substrate).is_ok());
        }
        // In sound: six hours of milliseconds are 21,600,000 units.
        assert!(with(limit, &per_unit("0.001")).is_ok());
        assert!(with(limit * 1_000.0, &per_unit("0.001")).is_err());
        // How long this one sounds depends on the rows.
        let by_rows = r#""substrate": {"time": {"field": "t", "pace": {"pointsPerSecond": 20}}},"#;
        assert!(with(limit * 2.0, by_rows).is_ok());
    }

    /// Finding 3: a window's rows without a time field, whatever the pace.
    #[test]
    fn a_window_in_rows_has_at_least_one() {
        assert_eq!(rows_in(5.0, 0.05), 100);
        assert_eq!(rows_in(5.0, 60.0), 1);
        assert_eq!(rows_in(f64::INFINITY, 1.0), 1);
    }

    #[test]
    fn only_a_stream_spec_with_a_fixed_pace_plays_live() {
        let inline = spec(r#"{"kind": "inline", "values": [{"v": 1}]}"#, "");
        assert_eq!(plan(&inline).unwrap_err().code, "SNR-APP-073");
        let total = spec(
            STREAM,
            r#""substrate": {"time": {"field": "t", "pace": {"duration": {"s": 10}}}},"#,
        );
        assert_eq!(plan(&total).unwrap_err().code, "SNR-APP-073");
    }

    /// F-311: only a noticeable share at an end is reported, once for each end, and a new range
    /// is offered only when it helps.
    #[test]
    fn many_values_outside_the_range_are_reported_once_for_each_end() {
        let new = || Ranged {
            field: "v".to_owned(),
            range: [40.0, 80.0],
            said: [false; 2],
        };
        let mix = |inside: usize, outside: usize, value: f64| {
            let mut values = vec![60.0; inside];
            values.extend(std::iter::repeat_n(value, outside));
            values
        };
        // One outlier, two in ten, and one in twenty say nothing.
        for few in [mix(9, 1, 400.0), mix(8, 2, 400.0), mix(95, 5, 400.0)] {
            assert_eq!(new().judge(&few, || few.clone()), None);
        }
        let low = mix(80, 20, 30.0);
        let mut ranged = new();
        let found = ranged.judge(&low, || low.clone()).unwrap();
        assert_eq!((found.ends, found.range), ([true, false], [40.0, 80.0]));
        assert_eq!(ranged.judge(&low, || low.clone()), None, "said once");
        // The other end is news, and it alone.
        let both = [low.clone(), mix(0, 20, 90.0)].concat();
        let found = ranged.judge(&both, || both.clone()).unwrap();
        assert_eq!(found.ends, [false, true]);
        assert_eq!(new().judge(&both, || both.clone()).unwrap().ends, [true; 2]);

        // The new range holds most of them, or it is not offered.
        let rising: Vec<f64> = (0..100_u32).map(|n| 30.0 + f64::from(n) / 2.0).collect();
        let found = new().judge(&rising, || rising.clone()).unwrap();
        assert!(found.better);
        let found = new().judge(&rising, || vec![60.0; 5_000]).unwrap();
        assert!(!found.better);
    }

    /// F-311: only a track that plays the stream's own values in a written range is judged.
    #[test]
    fn only_written_ranges_are_judged() {
        let of = |tracks: &str| {
            let spec = spec(STREAM, "").replace(
                r#"[{"id": "v", "mark": "tone", "channels": {"pitch": {"field": "v"}}}]"#,
                tracks,
            );
            plan(&spec).unwrap().ranged
        };
        let track = |scale: &str, more: &str| {
            format!(
                r#"[{{"id": "v", "mark": "tone", "channels": {{"pitch": {{"field": "v"{scale}}}}}{more}}}]"#
            )
        };
        let written = r#", "scale": {"domain": [80, 40]}"#;
        assert_eq!(
            of(&track(written, "")),
            [Ranged {
                field: "v".to_owned(),
                range: [40.0, 80.0],
                said: [false; 2]
            }]
        );
        assert_eq!(of(&track("", "")), []);
        assert_eq!(of(&track(r#", "scale": {"domain": "auto"}"#, "")), []);
        let filtered = r#", "filter": {"expr": "v > 0"}"#;
        assert_eq!(of(&track(written, filtered)), []);
    }
}
