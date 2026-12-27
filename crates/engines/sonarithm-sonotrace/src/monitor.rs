// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The monitoring soundscape (sound-design §10, §11; SDR-35, SDR-39, A11Y-08; B06-T04).
//!
//! In `mode: "monitoring"` the Score gains a continuous ambient bed on the monitor bus and
//! the earcons of detected events:
//!
//! - **Salience, not volume** (§10.2). Each event brightens the bed for a moment and lets
//!   it settle back; the bed's level never changes (hearing safety, §12). A more salient
//!   event brightens it more.
//! - **Events** (§10.3). Every detector event plays `E-STREAM`.
//! - **Alarms** (§10.4, SDR-35). `E-ALARM` sounds only for an alarm the user configured in
//!   `playback.monitor.alarms` with `salience: "high"` (07 SONOTRACE); nothing else sounds
//!   urgent.
//! - **Comfort** (§11, SDR-39). The share of the session the bed spends bright is reported
//!   as an experimental `Info` diagnostic: SDR-39 is an inference, not a validated budget.
//!
//! - **A series taken out** (RFC-0009 §3, C05-T14). Playback without a series also leaves out
//!   its `E-STREAM` earcons ([`mute_series`]). A configured alarm still sounds, because the
//!   user asked for it, and [`alarm_log`] names its series. The bed does not change.
//!
//! Detector events are the compile's annotations (ECHOMETRIC's detectors from C05, or any
//! analyzer), placed at the time of the data note of their first row. The bed's design is
//! provisional: §10.7 makes the default soundscape a B06 deliverable evaluated with users
//! before it becomes a default, so every value below is a proposal.

use std::borrow::Borrow;
use std::collections::BTreeSet;

use sonarithm_core::diagnostic::Diagnostic;
use sonarithm_core::engine::{
    Annotation, AnnotationParam, CompileContext, CompileError, ContextProvider, SpecFragment,
};
use sonarithm_core::score::{MarkerKind, Mode, TrackRole};
use sonarithm_core::{
    AnalyzerId, Breakpoint, Cents, Db, Earcon, EarconKind, EngineId, Glide, InstrumentRef, RowRef,
    Score, ScoreEvent, ScoreTrack, Seconds, TrackId,
};
use sonarithm_data::DataBundle;
use sonarithm_spec::Spec;
use sonarithm_spec::sections::{Detector, Salience};

use crate::codes;

/// The bed's pitch: A3, 220 Hz, low and calm. Proposal (§10.7).
pub const BED_PITCH: Cents = Cents(-1_200.0);
/// The bed's resting brightness. Proposal (§10.7).
pub const BED_BRIGHTNESS: f64 = 0.15;
/// The brightness an event of low, medium and high salience lifts the bed to. Proposal.
pub const SALIENCE_BRIGHTNESS: [f64; 3] = [0.35, 0.55, 0.8];
/// How fast the bed brightens on an event, and how long it takes to settle. Proposals.
pub const RISE: Seconds = Seconds(0.25);
/// See [`RISE`].
pub const SETTLE: Seconds = Seconds(2.0);
/// The built-in bed's instrument until B06's evaluation chooses a soundscape (§10.7).
pub const BED_INSTRUMENT: &str = "triangle";
/// The ID of the track that holds the events' earcons.
pub const EVENTS_TRACK: &str = "monitor-events";
/// The one soundscape this build has.
pub const DEFAULT_SOUNDSCAPE: &str = "default";
/// Brightness above which the bed counts as bright for the comfort report (SDR-39, INFER).
pub const COMFORT_BRIGHT: f64 = 0.5;

/// The robust z-score an outlier must have to sound as a configured alarm; the detector itself
/// names a value from 3.5. In five values a second of plain noise about 50 an hour are beyond
/// 3.5, and in two hours none was beyond 5 (F-320). An outlier in between plays as one without an alarm. INFER
/// (ADR-0031).
pub const ALARM_ROBUST_Z: f64 = 5.0;

/// A detector event the soundscape reacts to.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MonitorEvent {
    /// When it happened in the Score.
    pub t: Seconds,
    /// How salient it is.
    pub salience: Salience,
    /// A configured alarm: plays `E-ALARM` instead of `E-STREAM`.
    pub alarm: bool,
    /// The event's first row, which its earcon carries. It links the earcon to the
    /// insight's marker, whose label is the text equivalent (A11Y-08, A11Y-24).
    pub src: Option<RowRef>,
    /// The detector that found it.
    pub detector: Option<AnalyzerId>,
    /// What happened: the annotation's label, such as `outlier`.
    pub label: String,
    /// The data track whose series it is about, when the detector read one.
    pub track: Option<TrackId>,
    /// The data field that series plays.
    pub field: Option<String>,
}

impl MonitorEvent {
    /// An event at `t`, with no source row.
    #[must_use]
    pub const fn new(t: Seconds, salience: Salience, alarm: bool) -> Self {
        Self {
            t,
            salience,
            alarm,
            src: None,
            detector: None,
            label: String::new(),
            track: None,
            field: None,
        }
    }

    /// The same event about `row`.
    #[must_use]
    pub const fn at_row(mut self, row: RowRef) -> Self {
        self.src = Some(row);
        self
    }

    /// The same event, with the detector, the name and the series of `annotation`.
    #[must_use]
    pub fn about(mut self, annotation: &Annotation) -> Self {
        self.detector = Some(annotation.source.clone());
        self.label.clone_from(&annotation.label);
        self.track.clone_from(&annotation.track);
        self.field.clone_from(&annotation.field);
        self
    }
}

/// The soundscape of a session: the bed, the event earcons, and the comfort report.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Soundscape {
    /// The ambient bed on the monitor bus.
    pub bed: ScoreTrack,
    /// The events' earcons, on the earcon bus.
    pub earcons: ScoreTrack,
    /// The share of the session the bed is brighter than [`COMFORT_BRIGHT`], in [0, 1].
    pub bright_share: f64,
}

fn level(salience: Salience) -> f64 {
    match salience {
        Salience::Low => SALIENCE_BRIGHTNESS[0],
        Salience::Medium => SALIENCE_BRIGHTNESS[1],
        Salience::High => SALIENCE_BRIGHTNESS[2],
    }
}

/// The bed's brightness at `t`: the resting level, or the brightest event envelope
/// (a linear rise over [`RISE`], then a linear settle over [`SETTLE`]).
fn brightness(events: &[MonitorEvent], t: f64) -> f64 {
    events.iter().fold(BED_BRIGHTNESS, |bright, event| {
        let peak = level(event.salience);
        let since = t - event.t.0;
        let envelope = if since < 0.0 {
            BED_BRIGHTNESS
        } else if since < RISE.0 {
            BED_BRIGHTNESS + (peak - BED_BRIGHTNESS) * since / RISE.0
        } else if since < RISE.0 + SETTLE.0 {
            peak - (peak - BED_BRIGHTNESS) * (since - RISE.0) / SETTLE.0
        } else {
            BED_BRIGHTNESS
        };
        bright.max(envelope)
    })
}

/// The soundscape of a session of `duration` with `events` (SDR-35).
#[must_use]
pub fn soundscape(engine: &EngineId, duration: Seconds, events: &[MonitorEvent]) -> Soundscape {
    let end = duration.0.max(0.0);
    // Breakpoints at the session's ends and at each event's corners, so the linear
    // interpolation between them follows the envelope.
    let mut times = vec![0.0, end];
    for event in events {
        for t in [event.t.0, event.t.0 + RISE.0, event.t.0 + RISE.0 + SETTLE.0] {
            if (0.0..=end).contains(&t) {
                times.push(t);
            }
        }
    }
    times.sort_by(f64::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let curve: Vec<Breakpoint> = times
        .iter()
        .map(|&t| {
            let mut point = Breakpoint::new(Seconds(t), BED_PITCH);
            point.brightness = brightness(events, t);
            point
        })
        .collect();
    let bright_share = bright_share(&curve, end);
    let mut bed = ScoreTrack::new(
        TrackId::new("monitor-bed"),
        TrackRole::Monitor,
        engine.clone(),
        InstrumentRef(BED_INSTRUMENT.to_owned()),
    );
    if end > 0.0 {
        bed.events = vec![ScoreEvent::Glide(Glide::new(
            Seconds(0.0),
            Seconds(end),
            curve,
        ))];
    }
    let mut earcons = ScoreTrack::new(
        TrackId::new(EVENTS_TRACK),
        TrackRole::Earcon,
        engine.clone(),
        InstrumentRef("sine".to_owned()),
    );
    let mut sorted: Vec<&MonitorEvent> = events
        .iter()
        .filter(|e| (0.0..end).contains(&e.t.0))
        .collect();
    sorted.sort_by(|a, b| a.t.0.total_cmp(&b.t.0));
    earcons.events = sorted
        .into_iter()
        .map(|event| {
            let kind = if event.alarm {
                EarconKind::Alarm
            } else {
                EarconKind::Stream
            };
            let mut earcon = Earcon::new(event.t, kind);
            earcon.src = event.src;
            ScoreEvent::Earcon(earcon)
        })
        .collect();
    earcons.gain = Db::ZERO;
    Soundscape {
        bed,
        earcons,
        bright_share,
    }
}

/// The share of `[0, end]` where the piecewise-linear `curve` is brighter than
/// [`COMFORT_BRIGHT`].
fn bright_share(curve: &[Breakpoint], end: f64) -> f64 {
    if end <= 0.0 {
        return 0.0;
    }
    let mut bright = 0.0;
    for pair in curve.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let span = b.t.0 - a.t.0;
        if span <= 0.0 {
            continue;
        }
        let (ya, yb) = (a.brightness - COMFORT_BRIGHT, b.brightness - COMFORT_BRIGHT);
        bright += match (ya > 0.0, yb > 0.0) {
            (true, true) => span,
            (false, false) => 0.0,
            // One crossing: the part above the threshold.
            (true, false) => span * ya / (ya - yb),
            (false, true) => span * yb / (yb - ya),
        };
    }
    (bright / end).clamp(0.0, 1.0)
}

/// Whether `annotation` is strong enough for an alarm ([`ALARM_ROBUST_Z`]).
fn alarming(annotation: &Annotation) -> bool {
    if annotation.source.as_str() != detector_name(Detector::Outliers) {
        return true;
    }
    match annotation.params.get("robustZ") {
        Some(AnnotationParam::Number(z)) => z.abs() >= ALARM_ROBUST_Z,
        _ => true,
    }
}

/// The events of `annotations`: each at the time of the first data note of its first
/// row, with the salience its detector's configured alarm gives (`low` when none does).
/// A finding that is not strong enough for its configured alarm ([`ALARM_ROBUST_Z`]) is an
/// event as if none were configured.
///
/// Where no note plays that row, as on a glide or an audification, only a configured alarm
/// is an event: it is at the time of its insight's marker, because an alarm is never left
/// out (F-265; RFC-0009 §3, first amendment 2026-12-26). Any other insight keeps its
/// landmark there.
#[must_use]
pub fn events(
    score: &Score,
    annotations: &[Annotation],
    alarms: &[(Detector, Salience)],
) -> Vec<MonitorEvent> {
    annotations
        .iter()
        // Where a list of critical points ends, nothing happens.
        .filter(|annotation| !annotation.is_rest())
        .filter_map(|annotation| {
            let configured = alarms
                .iter()
                .find(|(detector, _)| detector_name(*detector) == annotation.source.as_str())
                .map(|(_, salience)| *salience)
                .filter(|salience| *salience != Salience::High || alarming(annotation));
            let alarm = configured == Some(Salience::High);
            let played = score
                .tracks
                .iter()
                .filter(|track| track.role == TrackRole::Data)
                .flat_map(|track| &track.events)
                .filter_map(|event| match event {
                    ScoreEvent::Note(note) => note
                        .src
                        .filter(|src| src.row == annotation.range.start)
                        .map(|_| note.t),
                    _ => None,
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let t = match played {
                Some(t) => t,
                None if alarm => marked(score, annotation)?,
                None => return None,
            };
            let salience = configured.unwrap_or(Salience::Low);
            let range = annotation.range;
            Some(
                MonitorEvent::new(t, salience, alarm)
                    .at_row(RowRef {
                        table: range.table,
                        generation: range.generation,
                        row: range.start,
                    })
                    .about(annotation),
            )
        })
        .collect()
}

/// The time of `annotation`'s insight marker, which the compiler puts at its first row on
/// whatever plays it (RFC-0009 §2).
fn marked(score: &Score, annotation: &Annotation) -> Option<Seconds> {
    score
        .markers
        .iter()
        .find(|marker| {
            marker.kind == MarkerKind::Insight
                && marker.src == Some(annotation.range)
                && marker.label == annotation.label
                && marker.track == annotation.track
        })
        .map(|marker| marker.t)
}

/// The alarms `spec` configures (`playback.monitor.alarms`), as [`events`] takes them.
#[must_use]
pub fn configured_alarms(spec: &Spec) -> Vec<(Detector, Salience)> {
    spec.playback
        .iter()
        .filter_map(|playback| playback.monitor.as_ref())
        .flat_map(|monitor| &monitor.alarms)
        .map(|alarm| (alarm.detector, alarm.salience))
        .collect()
}

/// Takes the `E-STREAM` earcons of the `excluded` series out of `score`, a playback copy of
/// the Score that `events` are of (RFC-0009 §3, C05-T14). A configured `E-ALARM` stays.
///
/// Every event of a row plays at the same time with the same earcon, so taking out one
/// earcon of its row for each excluded event leaves exactly the other series' ones.
pub fn mute_series(score: &mut Score, events: &[MonitorEvent], excluded: &BTreeSet<TrackId>) {
    let Some(track) = score
        .tracks
        .iter_mut()
        .find(|track| track.id.as_str() == EVENTS_TRACK)
    else {
        return;
    };
    let muted = events
        .iter()
        .filter(|event| !event.alarm && event.track.as_ref().is_some_and(|t| excluded.contains(t)));
    for event in muted {
        let earcon = track.events.iter().position(|earcon| {
            matches!(earcon, ScoreEvent::Earcon(earcon)
                if earcon.kind == EarconKind::Stream && earcon.src == event.src)
        });
        if let Some(earcon) = earcon {
            track.events.remove(earcon);
        }
    }
}

/// The text of each `E-ALARM` in `events` (A11Y-08, A11Y-24), in time order: its time, what
/// happened and in which series, such as `2.000 s: outlier, humidity`. The series is always
/// named, because an alarm sounds even when its series is taken out of playback.
#[must_use]
pub fn alarm_log(events: &[MonitorEvent]) -> Vec<String> {
    let mut alarms: Vec<&MonitorEvent> = events.iter().filter(|event| event.alarm).collect();
    alarms.sort_by(|a, b| a.t.0.total_cmp(&b.t.0));
    alarms
        .into_iter()
        .map(|event| match &event.track {
            Some(track) => {
                let name = sonarithm_spec::track_name(track.as_str(), event.field.as_deref());
                format!("{:.3} s: {}, {name}", event.t.0, event.label)
            }
            None => format!("{:.3} s: {}", event.t.0, event.label),
        })
        .collect()
}

/// The analyzer ID a detector's annotations carry: its spec name.
fn detector_name(detector: Detector) -> &'static str {
    match detector {
        Detector::Extrema => "extrema",
        Detector::Outliers => "outliers",
        Detector::Changepoints => "changepoints",
        Detector::Periodicity => "periodicity",
        Detector::TrendSegments => "trend-segments",
        _ => "critical-points",
    }
}

/// The context provider SONOTRACE registers: the soundscape of a monitoring Score.
pub(crate) struct MonitorContext;

impl<D: Borrow<DataBundle>> ContextProvider<D> for MonitorContext {
    fn context_tracks(
        &self,
        spec: &SpecFragment,
        score: &Score,
        _data: &D,
        annotations: &[Annotation],
        cx: &mut CompileContext,
    ) -> Result<Vec<ScoreTrack>, CompileError> {
        if score.header.mode != Mode::Monitoring {
            return Ok(Vec::new());
        }
        let spec: Spec = spec.parse()?;
        let alarms = configured_alarms(&spec);
        let soundscape_name = spec
            .playback
            .and_then(|playback| playback.monitor)
            .and_then(|monitor| monitor.soundscape);
        if let Some(name) = soundscape_name.filter(|n| n != DEFAULT_SOUNDSCAPE) {
            cx.report(Diagnostic::new(
                &codes::SOUNDSCAPE_UNAVAILABLE,
                format!(
                    "SONOTRACE: the soundscape `{name}` is not in this build; the default bed \
                     plays instead (sound-design §10.7)."
                ),
            ));
        }
        let events = events(score, annotations, &alarms);
        let soundscape = soundscape(&crate::ENGINE, score.header.duration, &events);
        cx.report(Diagnostic::new(
            &codes::COMFORT_BUDGET,
            format!(
                "SONOTRACE (experimental, SDR-39 INFER): the soundscape is bright for {:.0}% of \
                 the session. The comfort budget is an inference, not a validated limit.",
                soundscape.bright_share * 100.0
            ),
        ));
        Ok(vec![soundscape.bed, soundscape.earcons])
    }
}

#[cfg(test)]
#[path = "monitor/tests.rs"]
mod tests;
