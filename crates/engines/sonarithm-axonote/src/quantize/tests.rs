// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

#![allow(clippy::panic, reason = "unit tests panic on the wrong variant")]

use proptest::prelude::*;
use serde_json::json;
use sonarithm_core::engine::{Budget, CancelToken};
use sonarithm_core::ids::{EngineId, TrackId};
use sonarithm_core::score::{
    Breakpoint, Glide, InstrumentRef, Mode, Note, ScoreHeader, ShaperStage, SpecVersion,
};
use sonarithm_core::units::Seconds;

use super::*;

fn c_major() -> Quantize {
    Quantize::new(Scale::from_spec(&json!("C major"), None).unwrap())
}

fn cx() -> CompileContext {
    CompileContext::new(0, Budget::default(), CancelToken::new())
}

fn track(role: TrackRole, pitches: &[f64]) -> ScoreTrack {
    let mut track = ScoreTrack::new(
        TrackId::new("t"),
        role,
        EngineId::from_static("numisona"),
        InstrumentRef("mallet".to_owned()),
    );
    track.pitch_range = Some(PitchRange {
        low: Cents(-2400.0),
        high: Cents(2400.0),
    });
    for (index, pitch) in (0_u32..).zip(pitches) {
        let t = Seconds(f64::from(index) * 0.25);
        track
            .events
            .push(ScoreEvent::Note(Note::new(t, Seconds(0.2), Cents(*pitch))));
    }
    track
}

fn score(mode: Mode, tracks: Vec<ScoreTrack>) -> Score {
    let mut header = ScoreHeader::new(SpecVersion::V0_2, mode, 0);
    header.duration = Seconds(10.0);
    let mut score = Score::new(header);
    score.tracks = tracks;
    score
}

fn pitches(track: &ScoreTrack) -> Vec<f64> {
    track
        .events
        .iter()
        .filter_map(|event| match event {
            ScoreEvent::Note(note) => Some(note.pitch.0),
            _ => None,
        })
        .collect()
}

#[test]
fn sdr_10_shaper_refuses_analysis_mode_and_leaves_the_score() {
    for mode in [Mode::Analysis, Mode::Monitoring] {
        let mut score = score(mode, vec![track(TrackRole::Data, &[-850.0, 30.0])]);
        let before = score.clone();
        let Err(CompileError::Diagnostic(refusal)) = c_major().shape(&mut score, &mut cx()) else {
            panic!("the guard must refuse {mode:?}");
        };
        assert_eq!(refusal.code.as_str(), "SNR-ENG-500");
        assert_eq!(score, before);
    }
}

#[test]
fn rfc_0004_data_pitches_snap_and_the_loss_is_reported_in_cents() {
    let mut score = score(
        Mode::Presentation,
        vec![track(TrackRole::Data, &[-850.0, -700.0, 30.0, 250.0])],
    );
    let mut cx = cx();
    c_major().shape(&mut score, &mut cx).unwrap();
    // C4 -900 (50), D4 -700 (0), A4 0 (30), B4 200 (tie, 50).
    assert_eq!(pitches(&score.tracks[0]), vec![-900.0, -700.0, 0.0, 200.0]);
    let notes: Vec<_> = cx.diagnostics().iter().collect();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].code.as_str(), "SNR-ENG-501");
    assert!(
        notes[0]
            .message
            .contains("4 pitches moved to C major; largest shift 50.0 cents, mean 32.5 cents"),
        "{}",
        notes[0].message
    );
}

#[test]
fn context_tracks_keep_their_pitches() {
    let mut score = score(
        Mode::Presentation,
        vec![track(TrackRole::Context, &[-850.0, 30.0])],
    );
    c_major().shape(&mut score, &mut cx()).unwrap();
    assert_eq!(pitches(&score.tracks[0]), vec![-850.0, 30.0]);
}

#[test]
fn glide_breakpoints_snap() {
    let mut data = track(TrackRole::Data, &[]);
    data.events.push(ScoreEvent::Glide(Glide::new(
        Seconds(0.0),
        Seconds(1.0),
        vec![
            Breakpoint::new(Seconds(0.0), Cents(-860.0)),
            Breakpoint::new(Seconds(1.0), Cents(-480.0)),
        ],
    )));
    let mut score = score(Mode::Presentation, vec![data]);
    c_major().shape(&mut score, &mut cx()).unwrap();
    let ScoreEvent::Glide(glide) = &score.tracks[0].events[0] else {
        panic!("a glide");
    };
    let snapped: Vec<_> = glide.curve.iter().map(|point| point.pitch.0).collect();
    assert_eq!(snapped, vec![-900.0, -500.0]);
}

#[test]
fn a_range_without_a_degree_keeps_the_pitch_and_warns() {
    let mut data = track(TrackRole::Data, &[-790.0]);
    data.pitch_range = Some(PitchRange {
        low: Cents(-800.0),
        high: Cents(-750.0),
    });
    let mut score = score(Mode::Presentation, vec![data]);
    let mut cx = cx();
    c_major().shape(&mut score, &mut cx).unwrap();
    assert_eq!(pitches(&score.tracks[0]), vec![-790.0]);
    let codes: Vec<_> = cx
        .diagnostics()
        .iter()
        .map(|d| d.code.as_str().to_owned())
        .collect();
    assert_eq!(codes, vec!["SNR-ENG-502"]);
}

#[test]
fn an_unreadable_scale_is_an_error() {
    let mut score = score(Mode::Presentation, vec![track(TrackRole::Data, &[0.0])]);
    let shaper = Quantize::unreadable(ScaleError::UnknownScale);
    let Err(CompileError::Diagnostic(error)) = shaper.shape(&mut score, &mut cx()) else {
        panic!("an unreadable scale must fail");
    };
    assert_eq!(error.code.as_str(), "SNR-ENG-503");
}

proptest! {
    /// On any valid Presentation Score, quantizing keeps every invariant (05 §4.2), changes
    /// only pitches, and moves no pitch further than the scale allows.
    #[test]
    fn quantizing_keeps_the_invariants(mut score in sonarithm_core::testing::valid_score()) {
        score.header.mode = Mode::Presentation;
        score.header.shapers.retain(|stage| *stage != ShaperStage::Quantize);
        let before = score.clone();
        let shaper = Quantize::new(Scale::from_spec(&json!("F# minor pentatonic"), None).unwrap());
        shaper.shape(&mut score, &mut cx()).unwrap();
        prop_assert!(score.check().is_ok(), "{:?}", score.check());
        // Half the widest step, or a whole step where the range pushes a pitch to the
        // degree on its other side.
        let limit = 2.0 * shaper.scale().unwrap().max_shift().0 + 1e-9;
        for (after, before) in score.tracks.iter().zip(&before.tracks) {
            prop_assert_eq!(after.events.len(), before.events.len());
            for (a, b) in after.events.iter().zip(&before.events) {
                prop_assert_eq!(a.start(), b.start());
                if let (ScoreEvent::Note(a), ScoreEvent::Note(b)) = (a, b) {
                    prop_assert!((a.pitch.0 - b.pitch.0).abs() <= limit);
                    prop_assert_eq!((a.dur, a.gain, a.pan, a.taps), (b.dur, b.gain, b.pan, b.taps));
                }
            }
        }
    }
}
