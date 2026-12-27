// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Insight markers (C05-T04, RFC-0009 §2; A11Y-23): one `Insight` marker per annotation of
//! the spec's ECHOMETRIC detectors, so an insight has a time in the Score and playback can
//! cue it.
//!
//! A marker names the data track whose series its insight is about, when the annotation does
//! (RFC-0009 §3, C05-T14), so playback without that series can leave the insight out too.
//!
//! A marker's time is the time of the annotation's first row on that track or, when that
//! track does not play the row, in the first data track that does: a note's onset, or a glide's breakpoint for the row (RFC-0007 §2's rule;
//! a glide's last breakpoint is a hold, not a row, F-203), or the place of the row in an
//! audification, which its data and its filter tell (C05-T13). A
//! row no event plays takes its time from the two nearest timed rows of the first data
//! track, by the time field (by row number without one), kept within the played span.
//! Markers are sorted by time, then analyzer ID, then label (ADR-0013). Specs without
//! ECHOMETRIC detectors get none, so their Scores do not change.

use std::collections::BTreeMap;

use sonarithm_core::engine::Annotation;
use sonarithm_core::ids::{TableId, TrackId};
use sonarithm_core::score::{Marker, MarkerKind, Score, ScoreEvent, ScoreTrack, TrackRole};
use sonarithm_core::units::Seconds;
use sonarithm_spec::Spec;

use crate::pipeline::{CompilerData, echometric_detectors, time_field};

/// Row → Score time on one data track.
type RowTimes = BTreeMap<(TableId, u64), f64>;

/// The insight markers of `annotations` on the encoded `score` (RFC-0009 §2).
pub(crate) fn insight_markers<D: CompilerData>(
    spec: &Spec,
    data: &D,
    score: &Score,
    annotations: &[Annotation],
) -> Vec<Marker> {
    let detectors = echometric_detectors(spec);
    let ours: Vec<&Annotation> = annotations
        .iter()
        .filter(|a| detectors.contains(&a.source.as_str()))
        .collect();
    if ours.is_empty() {
        return Vec::new();
    }
    let time = time_field(spec);
    let tracks: Vec<(&TrackId, RowTimes)> = score
        .tracks
        .iter()
        .filter(|t| t.role == TrackRole::Data)
        .map(|track| (&track.id, row_times(track, spec, data, time.as_deref())))
        .filter(|(_, times)| !times.is_empty())
        .collect();
    let xs = time
        .as_deref()
        .and_then(|field| data.field_numbers(field))
        .unwrap_or_else(|| Vec::new().into());
    let mut markers: Vec<(Marker, &str)> = Vec::new();
    for annotation in ours {
        let range = annotation.range;
        let key = (range.table, range.start);
        // The annotation's own track first: two tracks can play a row at different times.
        let own = annotation
            .track
            .as_ref()
            .and_then(|own| tracks.iter().find(|(id, _)| *id == own));
        let played = own
            .into_iter()
            .chain(&tracks)
            .find_map(|(_, times)| times.get(&key).copied());
        let t = played.or_else(|| {
            let (_, first) = tracks.first()?;
            interpolated(first, range.table, range.start, &xs)
        });
        let Some(t) = t else { continue };
        let mut marker = Marker::new(Seconds(t), MarkerKind::Insight, annotation.label.clone());
        marker.src = Some(range);
        marker.track.clone_from(&annotation.track);
        markers.push((marker, annotation.source.as_str()));
    }
    markers.sort_by(|(a, a_source), (b, b_source)| {
        a.t.0
            .total_cmp(&b.t.0)
            .then_with(|| a_source.cmp(b_source))
            .then_with(|| a.label.cmp(&b.label))
            .then_with(|| a.src.map(|r| r.start).cmp(&b.src.map(|r| r.start)))
    });
    markers.into_iter().map(|(marker, _)| marker).collect()
}

/// Row → time on one data track, from the events that name their rows, and for an
/// audification from the rows that its track plays.
fn row_times<D: CompilerData>(
    track: &ScoreTrack,
    spec: &Spec,
    data: &D,
    time: Option<&str>,
) -> RowTimes {
    let mut times = BTreeMap::new();
    for event in &track.events {
        match event {
            ScoreEvent::Note(note) => {
                if let Some(src) = note.src {
                    times.entry((src.table, src.row)).or_insert(note.t.0);
                }
            }
            ScoreEvent::Glide(glide) => {
                let Some(src) = glide.src else { continue };
                // One breakpoint per row of `src`, then a hold that is not a row (F-203).
                let count = u64::try_from(glide.curve.len()).unwrap_or(0);
                if count != src.len() + 1 && count != src.len() {
                    continue;
                }
                for (row, point) in (src.start..src.end).zip(&glide.curve) {
                    times.entry((src.table, row)).or_insert(point.t.0);
                }
            }
            ScoreEvent::Audify(audify) => {
                // The event has as many samples as its track plays rows, but names only the
                // first and the last of them: a filter can leave gaps, the rows can be stored
                // out of time order, and they need not be evenly spaced (C05-T13).
                let Some(src) = audify.src else { continue };
                if audify.rate.is_nan() || audify.rate <= 0.0 {
                    continue;
                }
                let filter = spec
                    .tracks
                    .iter()
                    .find(|t| t.id == track.id.as_str())
                    .and_then(|t| t.filter.as_ref())
                    .map(|f| f.expr.as_str());
                let Some(rows) = data.play_positions(filter, time) else {
                    continue;
                };
                if rows.len() != audify.samples.len() {
                    continue;
                }
                for (row, place) in rows {
                    times
                        .entry((src.table, row))
                        .or_insert(audify.t.0 + place / audify.rate);
                }
            }
            _ => {}
        }
    }
    times
}

/// The time of `row`, which no event plays, between the timed rows around it on `track`:
/// by the time field's value (`xs`), else by row number; within the played span.
#[expect(
    clippy::cast_precision_loss,
    reason = "row numbers stay far below 2^53"
)]
fn interpolated(track: &RowTimes, table: TableId, row: u64, xs: &[Option<f64>]) -> Option<f64> {
    let x_of = |r: u64| -> Option<f64> {
        if xs.is_empty() {
            return Some(r as f64);
        }
        usize::try_from(r)
            .ok()
            .and_then(|i| xs.get(i).copied().flatten())
    };
    let mut timed: Vec<(f64, f64)> = track
        .iter()
        .filter(|((t, _), _)| *t == table)
        .filter_map(|((_, r), &t)| x_of(*r).map(|x| (x, t)))
        .collect();
    timed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let x = x_of(row)?;
    let (first, last) = (timed.first()?.1, timed.last()?.1);
    let (low, high) = (first.min(last), first.max(last));
    let after = timed.partition_point(|&(px, _)| px < x);
    let t = match (
        after.checked_sub(1).and_then(|i| timed.get(i)),
        timed.get(after),
    ) {
        (Some(&(x0, t0)), Some(&(x1, t1))) if x1 > x0 => t0 + (t1 - t0) * (x - x0) / (x1 - x0),
        (_, Some(&(_, t))) | (Some(&(_, t)), None) => t,
        (None, None) => return None,
    };
    Some(t.clamp(low, high))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use sonarithm_core::engine::Annotation;
    use sonarithm_core::ids::{
        AnalyzerId, EngineId, Generation, RowRange, RowRef, TableId, TrackId,
    };
    use sonarithm_core::score::{
        InstrumentRef, Mode, Note, Score, ScoreEvent, ScoreHeader, ScoreTrack, SpecVersion,
        TrackRole,
    };
    use sonarithm_core::units::{Cents, Seconds};
    use sonarithm_data::{BundleId, DataBundle, SourceDescriptor, SourceKind};

    use super::{insight_markers, interpolated};

    /// RFC-0009 §3 (2), C05-T14: two tracks play row 3 at different times. The insight of
    /// each is marked where its own track plays it, and one of no track, or of a track that
    /// does not play the row, where the first track does. Each marker names its track.
    #[test]
    fn rfc_0009_a_marker_is_timed_on_its_own_track() {
        let mut score = Score::new(ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 0));
        for (id, t) in [("a", 1.0), ("b", 2.0)] {
            let mut note = Note::new(Seconds(t), Seconds(0.1), Cents(0.0));
            note.src = Some(RowRef {
                table: TableId(1),
                generation: Generation(0),
                row: 3,
            });
            let mut track = ScoreTrack::new(
                TrackId::new(id),
                TrackRole::Data,
                EngineId::from_static("numisona"),
                InstrumentRef("sine".to_owned()),
            );
            track.events = vec![ScoreEvent::Note(note)];
            score.tracks.push(track);
        }
        let annotation = |label: &str, track: Option<&str>| {
            let range = RowRange {
                table: TableId(1),
                generation: Generation(0),
                start: 3,
                end: 4,
            };
            let mut annotation = Annotation::new(AnalyzerId::new("outliers"), label, range);
            annotation.track = track.map(TrackId::new);
            annotation
        };
        let spec = sonarithm_spec::parse(
            r#"{ "specVersion": "0.1",
                "data": { "source": { "kind": "inline", "values": [{ "y": 1 }] } },
                "tracks": [{ "id": "a", "mark": "tone", "channels": { "pitch": { "field": "y" } } }],
                "analysis": { "detect": ["outliers"] } }"#,
        )
        .unwrap();
        let source = SourceDescriptor::new(SourceKind::Inline, "test", "test");
        let data = DataBundle::new(BundleId(0), source, Vec::new()).unwrap();
        let markers = insight_markers(
            &spec,
            &data,
            &score,
            &[
                annotation("of b", Some("b")),
                annotation("of a", Some("a")),
                annotation("of none", None),
                annotation("of c", Some("c")),
            ],
        );
        let found: Vec<(f64, &str, Option<&str>)> = markers
            .iter()
            .map(|m| {
                (
                    m.t.0,
                    m.label.as_str(),
                    m.track.as_ref().map(TrackId::as_str),
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                (1.0, "of a", Some("a")),
                (1.0, "of c", Some("c")),
                (1.0, "of none", None),
                (2.0, "of b", Some("b")),
            ]
        );
    }

    fn track(points: &[(u64, f64)]) -> BTreeMap<(TableId, u64), f64> {
        points
            .iter()
            .map(|&(row, t)| ((TableId(1), row), t))
            .collect()
    }

    /// RFC-0009 §2: a row no event plays is timed between its neighbours, by the time field.
    #[test]
    fn rfc_0009_an_unplayed_row_is_timed_between_its_neighbours() {
        let timed = track(&[(0, 0.0), (2, 1.0)]);
        let xs = [Some(10.0), Some(15.0), Some(30.0)];
        // Row 1 is at x = 15, a quarter of the way from x = 10 to x = 30.
        assert_eq!(interpolated(&timed, TableId(1), 1, &xs), Some(0.25));
        // Without a time field, by row number.
        assert_eq!(interpolated(&timed, TableId(1), 1, &[]), Some(0.5));
        // Outside the played span: held at its end, never past the Score.
        assert_eq!(interpolated(&timed, TableId(1), 9, &[]), Some(1.0));
        // Another table's rows do not time it.
        assert_eq!(interpolated(&timed, TableId(2), 1, &[]), None);
    }
}
