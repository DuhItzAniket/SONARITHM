// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Invariant, canonical-form and review-form tests for the Score IR (05 §4.2, §4.3).

use proptest::prelude::*;

use super::invariants::Location;
use super::review::ReviewOptions;
use super::*;
use crate::ids::{Generation, TableId};
use crate::testing::valid_score;
use crate::units::Hz;

/// A small Score whose values come from unit conversions, so the canonical hash below
/// also checks that those conversions are identical on every platform.
fn fixture() -> Score {
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 1729);
    header.duration = Seconds(2.0);
    header.spec_hash = Sha256Digest::of(b"spec");
    header.data_fingerprint = Sha256Digest::of(b"data");
    header.engines.insert(
        EngineId::from_static("numisona"),
        EngineVersion("0.0.0".to_owned()),
    );
    header.shapers = vec![ShaperStage::Loudness, ShaperStage::Lint];
    let mut track = ScoreTrack::new(
        TrackId::new("anomaly"),
        TrackRole::Data,
        EngineId::from_static("numisona"),
        InstrumentRef("mallet".to_owned()),
    );
    let range = PitchRange {
        low: Hz(400.0).to_cents(),
        high: Hz(1400.0).to_cents(),
    };
    track.pitch_range = Some(range);
    for (i, hz) in [400.0, 523.251_130_6, 1400.0, 987.766_6]
        .into_iter()
        .enumerate()
    {
        let index = u32::try_from(i).unwrap();
        let mut note = Note::new(
            Seconds(f64::from(index) / 3.0),
            Seconds(0.25),
            Hz(hz).to_cents(),
        );
        note.gain = Db::from_gain(0.125);
        note.src = Some(RowRef {
            table: TableId(0),
            generation: Generation(1),
            row: u64::from(index),
        });
        note.conf = Confidence::new(0.875);
        track.events.push(ScoreEvent::Note(note));
    }
    track.events.push(ScoreEvent::Glide(Glide::new(
        Seconds(1.5),
        Seconds(1.75),
        vec![
            Breakpoint::new(Seconds(1.5), range.low),
            Breakpoint::new(Seconds(1.75), range.mirror(range.low)),
        ],
    )));
    let mut score = Score::new(header);
    score.tracks.push(track);
    score
        .markers
        .push(Marker::new(Seconds(1.0), MarkerKind::Insight, "maximum"));
    score
}

#[test]
fn fixture_satisfies_the_invariants() {
    assert_eq!(fixture().check(), Ok(()));
}

/// Invariant 6 (H-08): the canonical bytes, and so this hash, are the same on every OS.
/// CI runs this test on Linux, macOS and Windows. A change here is a determinism bug or an
/// intentional format change that bumps `IR_VERSION`.
/// B06-T07: a live window's Score moves onto its stream's timeline whole, and stays valid.
#[test]
fn an_offset_moves_every_event_and_the_end() {
    let before = fixture();
    let mut after = before.clone();
    after.offset(Seconds(10.0));
    assert_eq!(after.check(), Ok(()));
    assert_eq!(after.header.duration, Seconds(12.0));
    let starts = |score: &Score| -> Vec<f64> {
        score.tracks[0].events.iter().map(|e| e.start().0).collect()
    };
    for (a, b) in starts(&before).iter().zip(starts(&after)) {
        assert!((b - a - 10.0).abs() < 1e-12);
    }
    let ScoreEvent::Glide(glide) = &after.tracks[0].events[4] else {
        unreachable!("the fixture ends with a glide")
    };
    assert_eq!(
        (glide.t1, glide.curve[1].t),
        (Seconds(11.75), Seconds(11.75))
    );
    assert_eq!(after.markers[0].t, Seconds(11.0));
    for nothing in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let mut same = before.clone();
        same.offset(Seconds(nothing));
        assert_eq!(same, before);
    }
}

/// F-321: a note that ends exactly with the Score still does after the move, though the sums
/// round differently. Otherwise the player refused the live window, and the sound stood still.
#[test]
fn f_321_an_offset_score_ends_with_its_last_note() {
    let mut refused = 0;
    for step in 1..=2_000 {
        for dur in [0.1, 0.15, 0.2, 0.3] {
            let mut score = fixture();
            let duration = score.header.duration.0;
            let ScoreEvent::Note(note) = first_event_mut(&mut score) else {
                unreachable!("the fixture starts with a note")
            };
            note.t = Seconds(duration - dur);
            note.dur = Seconds(dur);
            score.header.duration = Seconds(note.t.0 + dur);
            score.tracks[0].events.truncate(1);
            assert_eq!(score.check(), Ok(()));
            score.offset(Seconds(0.2 * f64::from(step)));
            refused += u32::from(score.check().is_err());
        }
    }
    assert_eq!(refused, 0, "of 8,000 moved Scores");
}

#[test]
fn canonical_hash_is_identical_on_every_platform() {
    let score = fixture();
    assert_eq!(
        score.canonical_hash().unwrap().to_string(),
        "fccb2f16ce20217bd166776552f565a397166237b148b2c965249933b71c0e58"
    );
}

#[test]
fn canonical_form_is_compact_json_in_declaration_order() {
    let mut score = Score::new(ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 7));
    score.header.duration = Seconds(0.5);
    let text = String::from_utf8(score.canonical_json().unwrap()).unwrap();
    assert_eq!(
        text,
        concat!(
            r#"{"header":{"ir_version":1,"spec_version":"0.1","#,
            r#""spec_hash":"0000000000000000000000000000000000000000000000000000000000000000","#,
            r#""data_fingerprint":"0000000000000000000000000000000000000000000000000000000000000000","#,
            r#""seed":7,"mode":"analysis","duration":0.5,"engines":{},"shapers":[]},"#,
            r#""tracks":[],"markers":[]}"#
        )
    );
}

/// RFC-0008 §6: a header that names fingerprint scheme 2 writes the field and needs IR
/// version 3; a header without the field reads as scheme 1, and writes nothing new, so
/// earlier Scores keep their form and hash.
#[test]
fn rfc_0008_the_fingerprint_scheme_is_named_and_raises_the_ir_version() {
    let mut score = fixture();
    let before = score.canonical_hash().unwrap();
    let ir_version = score.header.ir_version;
    assert_eq!(score.header.data_fingerprint_scheme, 1);

    score.header.data_fingerprint_scheme = 2;
    assert_eq!(score.required_ir_version(), 3);
    score.header.ir_version = 3;
    let text = String::from_utf8(score.canonical_json().unwrap()).unwrap();
    assert!(text.contains(r#""data_fingerprint_scheme":2"#));
    let read: Score = serde_json::from_str(&text).unwrap();
    assert_eq!(read.header.data_fingerprint_scheme, 2);

    score.header.data_fingerprint_scheme = 1;
    score.header.ir_version = ir_version;
    let text = String::from_utf8(score.canonical_json().unwrap()).unwrap();
    assert!(!text.contains("data_fingerprint_scheme"));
    assert_eq!(score.canonical_hash().unwrap(), before);
    let read: Score = serde_json::from_str(&text).unwrap();
    assert_eq!(read.header.data_fingerprint_scheme, 1);
}

/// RFC-0009 §3 (C05-T14): a marker that names its track writes the field and needs IR
/// version 4; a marker without one writes nothing new, so earlier Scores keep their form.
#[test]
fn rfc_0009_a_marker_track_is_named_and_raises_the_ir_version() {
    let mut score = fixture();
    let before = score.required_ir_version();
    let text = String::from_utf8(score.canonical_json().unwrap()).unwrap();
    let read: Score = serde_json::from_str(&text).unwrap();
    assert_eq!(read.markers[0].track, None, "an earlier Score still reads");
    assert!(!text.contains(r#""track""#));

    score.markers[0].track = Some(TrackId::new("temps"));
    assert!(before < 4);
    assert_eq!(score.required_ir_version(), 4);
    assert_eq!(IR_VERSION, 4);
    let text = String::from_utf8(score.canonical_json().unwrap()).unwrap();
    let read: Score = serde_json::from_str(&text).unwrap();
    assert_eq!(read, score);
}

#[test]
fn a_score_that_breaks_an_invariant_has_no_canonical_form() {
    let mut score = fixture();
    score.header.duration = Seconds(f64::NAN);
    assert!(matches!(
        score.canonical_json(),
        Err(canonical::CanonicalError::Invariant(_))
    ));
}

#[test]
fn review_form_rounds_for_legible_diffs() {
    insta::assert_snapshot!(fixture().review_json(&ReviewOptions::default()));
}

#[test]
fn review_form_summarizes_long_tracks() {
    let mut score = fixture();
    let options = ReviewOptions {
        max_events: 3,
        edge_events: 1,
    };
    score.markers.clear();
    insta::assert_snapshot!(score.review_json(&options));
}

fn first_event_mut(score: &mut Score) -> &mut ScoreEvent {
    &mut score.tracks[0].events[0]
}

#[test]
fn invariant_1_events_must_be_sorted_and_start_at_or_after_zero() {
    let mut score = fixture();
    score.tracks[0].events.swap(0, 1);
    assert_eq!(
        score.check(),
        Err(InvariantViolation::Unsorted {
            at: Location::Event(0, 1)
        })
    );
    let mut score = fixture();
    if let ScoreEvent::Note(note) = first_event_mut(&mut score) {
        note.t = Seconds(-0.1);
    }
    assert!(matches!(
        score.check(),
        Err(InvariantViolation::Unsorted { .. })
    ));
}

#[test]
fn invariant_2_notes_end_by_the_duration_and_glides_are_monotonic() {
    let mut score = fixture();
    score.header.duration = Seconds(1.2);
    assert!(matches!(
        score.check(),
        Err(InvariantViolation::PastEnd { .. })
    ));
    let mut score = fixture();
    if let Some(ScoreEvent::Glide(glide)) = score.tracks[0].events.last_mut() {
        glide.curve.reverse();
    }
    assert!(matches!(
        score.check(),
        Err(InvariantViolation::GlideNotMonotonic { .. })
    ));
}

#[test]
fn invariant_3_pitches_stay_in_the_track_range() {
    let mut score = fixture();
    if let ScoreEvent::Note(note) = first_event_mut(&mut score) {
        note.pitch = Hz(1500.0).to_cents();
    }
    assert_eq!(
        score.check(),
        Err(InvariantViolation::PitchOutOfRange {
            at: Location::Event(0, 0)
        })
    );
}

/// SDR-10: Analysis mode keeps pitch unquantized, so the quantization shaper must not run.
#[test]
fn sdr_10_invariant_5_no_quantization_in_analysis_mode() {
    let mut score = fixture();
    score.header.shapers.insert(0, ShaperStage::Quantize);
    assert_eq!(score.check(), Err(InvariantViolation::QuantizedInAnalysis));
    score.header.mode = Mode::Presentation;
    assert_eq!(score.check(), Ok(()));
}

#[test]
fn numbers_must_be_finite_and_in_their_declared_ranges() {
    let mut score = fixture();
    if let ScoreEvent::Note(note) = first_event_mut(&mut score) {
        note.pan = Pan(1.5);
    }
    assert!(matches!(
        score.check(),
        Err(InvariantViolation::OutOfRange { field: "pan", .. })
    ));
    let mut score = fixture();
    if let ScoreEvent::Note(note) = first_event_mut(&mut score) {
        note.taps = 0;
    }
    assert!(matches!(
        score.check(),
        Err(InvariantViolation::OutOfRange { field: "taps", .. })
    ));
}

proptest! {
    /// Generated Scores satisfy invariants 1–3 and 5.
    #[test]
    fn generated_scores_satisfy_the_invariants(score in valid_score()) {
        prop_assert_eq!(score.check(), Ok(()));
    }

    /// Invariant 6 at the format level: the canonical form round-trips to the same value
    /// and the same bytes, and serializing twice gives identical bytes.
    #[test]
    fn canonical_form_round_trips_byte_for_byte(score in valid_score()) {
        let bytes = score.canonical_json().unwrap();
        let back: Score = serde_json::from_slice(&bytes).unwrap();
        prop_assert_eq!(&back, &score);
        prop_assert_eq!(back.canonical_json().unwrap(), bytes);
        prop_assert_eq!(
            score.review_json(&ReviewOptions::default()),
            back.review_json(&ReviewOptions::default())
        );
    }

    /// Invariant 4 / SDR-15 at the range level: mirroring stays in range and mirroring
    /// twice returns the pitch within 1e-9 cents.
    #[test]
    fn sdr_15_mirroring_twice_is_the_identity(
        low in -6000.0_f64..6000.0,
        width in 1.0_f64..6000.0,
        w in 0.0_f64..=1.0,
    ) {
        let range = PitchRange { low: Cents(low), high: Cents(low + width) };
        let pitch = Cents((low + w * width).clamp(low, low + width));
        let once = range.mirror(pitch);
        prop_assert!(range.contains(once));
        prop_assert!((range.mirror(once).0 - pitch.0).abs() < 1e-9);
    }
}
