// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Conformance tests of the monitoring soundscape (SDR-35, SDR-39, A11Y-08; B06-T04).

use serde_json::json;
use sonarithm_core::diagnostic::Severity;
use sonarithm_core::engine::{
    Annotation, Budget, CancelToken, CompileContext, ContextProvider, SpecFragment,
};
use sonarithm_core::score::{Mode, Note, ScoreHeader, SpecVersion, TrackRole};
use sonarithm_core::{
    AnalyzerId, Cents, Earcon, EarconKind, EngineId, Generation, InstrumentRef, RowRange, RowRef,
    Score, ScoreEvent, ScoreTrack, Seconds, SpecPointer, TableId, TrackId,
};
use sonarithm_data::{BundleId, DataBundle, SourceDescriptor, SourceKind};
use sonarithm_spec::sections::{Detector, Salience};

use super::*;

const ENGINE: EngineId = EngineId::from_static("sonotrace");

fn bed_curve(soundscape: &Soundscape) -> Vec<Breakpoint> {
    match soundscape.bed.events.as_slice() {
        [ScoreEvent::Glide(glide)] => glide.curve.clone(),
        other => unreachable!("one glide, not {other:?}"),
    }
}

fn earcon_kinds(soundscape: &Soundscape) -> Vec<EarconKind> {
    soundscape
        .earcons
        .events
        .iter()
        .filter_map(|event| match event {
            ScoreEvent::Earcon(Earcon { kind, .. }) => Some(*kind),
            _ => None,
        })
        .collect()
}

/// SDR-35 (sound-design §10.2): events change the bed's brightness, never its level, and
/// a more salient event brightens it more.
#[test]
fn sdr_35_salience_changes_brightness_not_level() {
    let events = [
        MonitorEvent::new(Seconds(2.0), Salience::Low, false),
        MonitorEvent::new(Seconds(6.0), Salience::High, false),
    ];
    let soundscape = soundscape(&ENGINE, Seconds(10.0), &events);
    assert_eq!(soundscape.bed.role, TrackRole::Monitor);
    let curve = bed_curve(&soundscape);
    assert!(
        curve.iter().all(|p| p.gain == Db::ZERO),
        "the level never changes"
    );
    assert!(curve.iter().all(|p| p.pitch == BED_PITCH));
    let at = |t: f64| {
        curve
            .iter()
            .find(|p| (p.t.0 - t).abs() < 1e-9)
            .map_or(f64::NAN, |p| p.brightness)
    };
    assert!((at(0.0) - BED_BRIGHTNESS).abs() < 1e-12, "it rests");
    let low = at(2.0 + RISE.0);
    let high = at(6.0 + RISE.0);
    assert!(low > BED_BRIGHTNESS && high > low, "{low} {high}");
    assert!(
        (at(6.0 + RISE.0 + SETTLE.0) - BED_BRIGHTNESS).abs() < 1e-12,
        "it settles back"
    );
}

fn score_with_rows(mode: Mode) -> Score {
    let mut header = ScoreHeader::new(SpecVersion::V0_1, mode, 0);
    header.duration = Seconds(10.0);
    let mut score = Score::new(header);
    let mut data = ScoreTrack::new(
        TrackId::new("y"),
        TrackRole::Data,
        EngineId::from_static("numisona"),
        InstrumentRef("mallet".to_owned()),
    );
    data.events = (0..10_u64)
        .map(|row| {
            #[expect(clippy::cast_precision_loss, reason = "a small row number")]
            let t = Seconds(row as f64);
            let mut note = Note::new(t, Seconds(0.2), Cents(0.0));
            note.src = Some(RowRef {
                table: TableId(1),
                generation: Generation(0),
                row,
            });
            ScoreEvent::Note(note)
        })
        .collect();
    score.tracks.push(data);
    score
}

fn annotation(detector: &str, row: u64) -> Annotation {
    Annotation::new(
        AnalyzerId::new(detector),
        "event",
        RowRange {
            table: TableId(1),
            generation: Generation(0),
            start: row,
            end: row + 1,
        },
    )
}

/// SDR-35 (§10.4): only an alarm the user configured with high salience plays `E-ALARM`;
/// every other event plays `E-STREAM` (§10.3).
#[test]
fn sdr_35_only_configured_alarms_sound_urgent() {
    let score = score_with_rows(Mode::Monitoring);
    let annotations = [annotation("outliers", 3), annotation("changepoints", 7)];
    let unconfigured = events(&score, &annotations, &[]);
    assert_eq!(unconfigured.len(), 2);
    assert!(
        unconfigured
            .iter()
            .all(|e| !e.alarm && e.salience == Salience::Low)
    );
    assert_eq!(
        unconfigured[0].t,
        Seconds(3.0),
        "at the note of the first row"
    );
    let kinds = earcon_kinds(&soundscape(&ENGINE, Seconds(10.0), &unconfigured));
    assert_eq!(kinds, [EarconKind::Stream, EarconKind::Stream]);

    let configured = events(
        &score,
        &annotations,
        &[
            (Detector::Outliers, Salience::High),
            (Detector::Changepoints, Salience::Medium),
        ],
    );
    let kinds = earcon_kinds(&soundscape(&ENGINE, Seconds(10.0), &configured));
    assert_eq!(kinds, [EarconKind::Alarm, EarconKind::Stream]);
    assert_eq!(configured[1].salience, Salience::Medium);
}

/// SDR-35, F-320: an outlier sounds as the configured alarm from a robust z-score of 5. A weaker
/// one is an event as if no alarm were configured, on a glide too, where it has its landmark.
#[test]
fn sdr_35_a_weak_outlier_is_no_alarm() {
    let score = score_with_rows(Mode::Monitoring);
    let outlier = |row, z: f64| {
        let mut found = annotation("outliers", row);
        let z = AnnotationParam::Number(z);
        found.params.insert("robustZ".to_owned(), z);
        found
    };
    let annotations = [outlier(3, 4.9), outlier(5, 5.0), outlier(7, -12.0)];
    let high = [(Detector::Outliers, Salience::High)];
    let found = events(&score, &annotations, &high);
    let alarms: Vec<bool> = found.iter().map(|event| event.alarm).collect();
    assert_eq!(alarms, [false, true, true]);
    assert_eq!(found[0].salience, Salience::Low);
    let kinds = earcon_kinds(&soundscape(&ENGINE, Seconds(10.0), &found));
    assert_eq!(
        kinds,
        [EarconKind::Stream, EarconKind::Alarm, EarconKind::Alarm]
    );
    // The score of another detector means something else.
    let mut other = annotation("changepoints", 3);
    other.params = outlier(3, 1.0).params;
    let found = events(
        &score,
        &[other],
        &[(Detector::Changepoints, Salience::High)],
    );
    assert!(found[0].alarm);
}

/// F-316 review: the place where a list of critical points ends is no event, also with an
/// alarm for its detector.
#[test]
fn f_316_the_end_of_a_list_is_no_event() {
    let score = score_with_rows(Mode::Monitoring);
    let mut rest = annotation("critical-points", 1);
    rest.label = sonarithm_core::engine::NOT_LISTED.to_owned();
    let alarms = [(Detector::CriticalPoints, Salience::High)];
    assert_eq!(events(&score, &[rest.clone()], &alarms), []);
    rest.label = "zero".to_owned();
    assert_eq!(events(&score, &[rest], &alarms).len(), 1);
}

/// A11Y-08, A11Y-24 (RFC-0009 §3 amendment 2026-12-26): an event's earcon carries the
/// event's first row, which leads to the insight marker whose label is its text.
#[test]
fn a11y_24_an_event_earcon_names_its_row() {
    let score = score_with_rows(Mode::Monitoring);
    let found = events(&score, &[annotation("outliers", 3)], &[]);
    let soundscape = soundscape(&ENGINE, Seconds(10.0), &found);
    let [ScoreEvent::Earcon(earcon)] = soundscape.earcons.events.as_slice() else {
        unreachable!("one earcon: {:?}", soundscape.earcons.events)
    };
    assert_eq!(
        earcon.src,
        Some(RowRef {
            table: TableId(1),
            generation: Generation(0),
            row: 3,
        })
    );
}

fn provide(mode: Mode, monitor: &serde_json::Value) -> (Vec<ScoreTrack>, CompileContext) {
    let spec = json!({
        "specVersion": "0.1",
        "mode": if mode == Mode::Monitoring { "monitoring" } else { "analysis" },
        "data": { "source": { "kind": "inline", "values": [{ "y": 1 }] } },
        "tracks": [{ "id": "y", "mark": "tone", "channels": { "pitch": { "field": "y" } } }],
        "playback": { "monitor": monitor }
    });
    let fragment = SpecFragment::new(SpecPointer::root(), &spec).unwrap();
    let mut cx = CompileContext::new(0, Budget::default(), CancelToken::new());
    let score = score_with_rows(mode);
    let tracks = ContextProvider::<DataBundle>::context_tracks(
        &MonitorContext,
        &fragment,
        &score,
        &DataBundle::new(
            BundleId(0),
            SourceDescriptor::new(SourceKind::Inline, "test", "test"),
            Vec::new(),
        )
        .unwrap(),
        &[annotation("outliers", 4)],
        &mut cx,
    )
    .unwrap();
    (tracks, cx)
}

/// SDR-36 with SDR-35: the soundscape exists only in monitoring mode.
#[test]
fn sdr_35_the_soundscape_plays_only_in_monitoring_mode() {
    let (none, _) = provide(Mode::Analysis, &json!({}));
    assert_eq!(none, Vec::new());
    let (tracks, _) = provide(
        Mode::Monitoring,
        &json!({ "alarms": [{ "detector": "outliers", "salience": "high" }] }),
    );
    let roles: Vec<TrackRole> = tracks.iter().map(|t| t.role).collect();
    assert_eq!(roles, [TrackRole::Monitor, TrackRole::Earcon]);
    assert_eq!(tracks[1].events.len(), 1, "the outlier");
}

/// SDR-39 (INFER): the comfort budget is reported, flagged experimental, never enforced.
#[test]
fn sdr_39_the_comfort_budget_is_reported_as_experimental() {
    let (_, cx) = provide(Mode::Monitoring, &json!({}));
    let report = cx
        .diagnostics()
        .iter()
        .find(|d| d.code.to_string() == "SNR-ENG-241")
        .unwrap();
    assert_eq!(report.severity, Severity::Info);
    assert!(
        report.message.contains("experimental"),
        "{}",
        report.message
    );
    assert!(report.message.contains("SDR-39"));
}

#[test]
fn an_unknown_soundscape_falls_back_to_the_default_bed() {
    let (tracks, cx) = provide(Mode::Monitoring, &json!({ "soundscape": "forest" }));
    assert_eq!(tracks.len(), 2);
    assert!(
        cx.diagnostics()
            .iter()
            .any(|d| d.code.to_string() == "SNR-ENG-240")
    );
}

#[test]
fn the_comfort_share_measures_the_bright_part_of_the_session() {
    let quiet = soundscape(&ENGINE, Seconds(10.0), &[]);
    assert!(quiet.bright_share.abs() < 1e-12);
    let busy: Vec<MonitorEvent> = (0..10)
        .map(|i| MonitorEvent::new(Seconds(f64::from(i)), Salience::High, false))
        .collect();
    let bright = soundscape(&ENGINE, Seconds(10.0), &busy);
    assert!(bright.bright_share > 0.5, "{}", bright.bright_share);
    assert!(bright.bright_share <= 1.0);
}

/// The golden case `monitoring-soundscape` is this module's output, so the reference
/// audio follows the code (tests/golden/README.md). Set `SONOTRACE_WRITE_GOLDEN=1` to
/// rewrite `score.json` after a deliberate change, then update the reference.
#[test]
fn the_golden_monitoring_score_is_the_soundscape() {
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Monitoring, 35);
    header.duration = Seconds(10.0);
    let mut score = Score::new(header);
    let events = [
        MonitorEvent::new(Seconds(1.5), Salience::Low, false),
        MonitorEvent::new(Seconds(4.0), Salience::Medium, false),
        MonitorEvent::new(Seconds(7.0), Salience::High, true),
    ];
    let soundscape = soundscape(&ENGINE, Seconds(10.0), &events);
    score.tracks = vec![soundscape.bed, soundscape.earcons];
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/golden/monitoring-soundscape/score.json");
    let mut text = serde_json::to_string_pretty(&score).unwrap();
    text.push('\n');
    if std::env::var_os("SONOTRACE_WRITE_GOLDEN").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let committed = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(committed, text);
}

/// RFC-0009 §3 (5), C05-T14: taking series out mutes one `E-STREAM` per event of theirs and
/// no other, also on a row where two series have an event. An alarm, and an event of no
/// series, still sound.
#[test]
fn sdr_35_muting_a_series_keeps_the_others_and_the_alarms() {
    let of = |detector: &str, row: u64, track: Option<&str>| {
        let mut annotation = annotation(detector, row);
        annotation.track = track.map(TrackId::new);
        annotation
    };
    let mut score = score_with_rows(Mode::Monitoring);
    let found = events(
        &score,
        &[
            of("extrema", 3, Some("y")),
            of("extrema", 3, Some("z")),
            of("outliers", 3, Some("z")),
            of("extrema", 5, Some("z")),
            of("critical-points", 7, None),
        ],
        &[(Detector::Outliers, Salience::High)],
    );
    score
        .tracks
        .push(soundscape(&ENGINE, Seconds(10.0), &found).earcons);
    let sounds = |score: &Score| -> Vec<(EarconKind, u64)> {
        let mut sounds: Vec<(EarconKind, u64)> = score.tracks[1]
            .events
            .iter()
            .filter_map(|event| match event {
                ScoreEvent::Earcon(earcon) => Some((earcon.kind, earcon.src?.row)),
                _ => None,
            })
            .collect();
        sounds.sort_by_key(|&(kind, row)| (row, kind == EarconKind::Alarm));
        sounds
    };
    let (stream, alarm) = (EarconKind::Stream, EarconKind::Alarm);
    assert_eq!(
        sounds(&score),
        [
            (stream, 3),
            (stream, 3),
            (alarm, 3),
            (stream, 5),
            (stream, 7)
        ]
    );
    mute_series(&mut score, &found, &BTreeSet::from([TrackId::new("z")]));
    assert_eq!(sounds(&score), [(stream, 3), (alarm, 3), (stream, 7)]);

    // The alarm's text names its series (A11Y-08, A11Y-24).
    assert_eq!(alarm_log(&found), ["3.000 s: event, z"]);
}
