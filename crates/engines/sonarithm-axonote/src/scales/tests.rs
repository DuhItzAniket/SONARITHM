// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

#![allow(
    clippy::float_cmp,
    reason = "snapped pitches are computed exactly from degree indices"
)]

use proptest::prelude::*;
use serde_json::json;

use super::*;

fn named(name: &str) -> Scale {
    Scale::from_spec(&json!(name), None).unwrap()
}

fn range(low: f64, high: f64) -> PitchRange {
    PitchRange {
        low: Cents(low),
        high: Cents(high),
    }
}

#[test]
fn rfc_0004_named_scale_degrees_in_12_tet() {
    let scale = named("D minor pentatonic");
    assert_eq!(scale.degrees(), &[0.0, 300.0, 500.0, 700.0, 1000.0]);
    assert_eq!(scale.label(), "D minor pentatonic");
    // D4 is 700 cents below A4.
    assert_eq!(scale.snap(Cents(-700.0)), Cents(-700.0));
    // A4 is the fifth of D, a degree.
    assert_eq!(scale.snap(Cents(0.0)), Cents(0.0));
}

#[test]
fn rfc_0004_twelve_tet_is_the_default_tuning() {
    let default = named("C major");
    let explicit = Scale::from_spec(&json!("C major"), Some(&json!("12-TET"))).unwrap();
    assert_eq!(default, explicit);
}

#[test]
fn rfc_0004_custom_tuning_moves_degrees() {
    let cents = [
        0.0, 90.0, 204.0, 294.0, 386.0, 498.0, 590.0, 702.0, 792.0, 884.0, 996.0, 1088.0,
    ];
    let scale = Scale::from_spec(&json!("C major"), Some(&json!({ "cents": cents }))).unwrap();
    assert_eq!(
        scale.degrees(),
        &[0.0, 204.0, 386.0, 498.0, 702.0, 884.0, 1088.0]
    );
}

#[test]
fn rfc_0004_custom_scale_carries_its_cents() {
    let scale = Scale::from_spec(
        &json!({ "tonic": "D", "cents": [0, 150, 350, 500, 700, 850, 1050] }),
        None,
    )
    .unwrap();
    assert_eq!(scale.label(), "custom scale on D");
    assert_eq!(scale.snap(Cents(-700.0 + 160.0)), Cents(-700.0 + 150.0));
}

#[test]
fn rfc_0004_refusals_match_the_spec_codes() {
    assert_eq!(
        Scale::from_spec(&json!("C ionian"), None),
        Err(ScaleError::UnknownScale)
    );
    assert_eq!(
        Scale::from_spec(&json!("C major"), Some(&json!("just"))),
        Err(ScaleError::InvalidTuning)
    );
    assert_eq!(
        Scale::from_spec(&json!("C major"), Some(&json!({ "cents": [0, 100] }))),
        Err(ScaleError::InvalidTuning)
    );
    assert_eq!(
        Scale::from_spec(
            &json!({ "tonic": "D", "cents": [0, 700] }),
            Some(&json!("12-TET"))
        ),
        Err(ScaleError::TuningOnCustomScale)
    );
    assert_eq!(
        Scale::from_spec(&json!({ "tonic": "H", "cents": [0, 700] }), None),
        Err(ScaleError::UnknownScale)
    );
    assert_eq!(
        Scale::from_spec(&json!({ "tonic": "D", "cents": [0, 700, 600] }), None),
        Err(ScaleError::UnknownScale)
    );
}

#[test]
fn rfc_0004_exact_tie_goes_to_the_lower_degree() {
    let scale = named("C major");
    // C4 = -900, D4 = -700: -800 is exactly between them.
    assert_eq!(scale.snap(Cents(-800.0)), Cents(-900.0));
    // Across the octave: B4 = 200, C5 = 300; 250 ties and goes to B4.
    assert_eq!(scale.snap(Cents(250.0)), Cents(200.0));
}

#[test]
fn snapping_crosses_the_octave_downward() {
    let scale = named("C major");
    // Just below C4 snaps up to C4, not to B3.
    assert_eq!(scale.snap(Cents(-910.0)), Cents(-900.0));
    // Just above B3 (-1000) snaps to B3.
    assert_eq!(scale.snap(Cents(-990.0)), Cents(-1000.0));
}

#[test]
fn sdr_10_max_shift_is_half_the_widest_step() {
    assert_eq!(named("C chromatic").max_shift(), Cents(50.0));
    assert_eq!(named("C major").max_shift(), Cents(100.0));
    // Minor pentatonic: steps 300, 200, 200, 300, 200.
    assert_eq!(named("A minor pentatonic").max_shift(), Cents(150.0));
}

#[test]
fn snap_within_keeps_to_the_range() {
    let scale = named("C major");
    // -800 would snap to C4 (-900), below the range; it moves up to D4 instead.
    assert_eq!(
        scale.snap_within(Cents(-800.0), Some(range(-850.0, 0.0))),
        Some(Cents(-700.0))
    );
    // No degree between C#4 and C#4 + 50 cents.
    assert_eq!(
        scale.snap_within(Cents(-790.0), Some(range(-800.0, -750.0))),
        None
    );
}

proptest! {
    /// The snapped pitch is a scale degree, no other degree is strictly nearer, and the
    /// shift never exceeds the scale's largest possible shift.
    #[test]
    fn sdr_10_snapping_moves_to_a_nearest_degree(
        mode in prop::sample::select(sonarithm_spec::v02::MODES.iter().map(|(m, _)| *m).collect::<Vec<_>>()),
        tonic in prop::sample::select(vec!["C", "C#", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"]),
        pitch in -6000.0_f64..6000.0,
    ) {
        let scale = named(&format!("{tonic} {mode}"));
        let snapped = scale.snap(Cents(pitch)).0;
        let shift = (snapped - pitch).abs();
        prop_assert!(shift <= scale.max_shift().0 + 1e-9, "shift {shift}");
        // The snapped pitch is a degree: its offset from the tonic, modulo the octave, is
        // one of the degrees.
        let offset = (snapped - scale.tonic).rem_euclid(OCTAVE);
        prop_assert!(scale.degrees().iter().any(|d| (d - offset).abs() < 1e-9 || (offset - OCTAVE - d).abs() < 1e-9));
        // Idempotent: a degree stays where it is.
        prop_assert_eq!(scale.snap(Cents(snapped)).0, snapped);
    }

    /// Snapping is monotonic: a higher pitch never snaps lower.
    #[test]
    fn snapping_is_monotonic(a in -6000.0_f64..6000.0, b in -6000.0_f64..6000.0) {
        let scale = named("E blues");
        let (low, high) = if a <= b { (a, b) } else { (b, a) };
        prop_assert!(scale.snap(Cents(low)).0 <= scale.snap(Cents(high)).0);
    }

    /// Within a range, the result is in the range or there is none.
    #[test]
    fn snap_within_stays_in_range(low in -3000.0_f64..3000.0, width in 0.0_f64..2400.0, at in 0.0_f64..=1.0) {
        let scale = named("G major pentatonic");
        let range = range(low, low + width);
        let pitch = low + width * at;
        if let Some(snapped) = scale.snap_within(Cents(pitch), Some(range)) {
            prop_assert!(range.contains(snapped));
        } else {
            prop_assert!(width < 2.0 * scale.max_shift().0 + 1e-9);
        }
    }
}

/// SDR-10 (C04-T09): the cost that is told before a scale is chosen is what snapping does. For
/// each of the 14 modes on each tonic, against every cent of the range.
#[test]
fn sdr_10_the_cost_of_a_scale_is_what_snapping_does() {
    // The default range, 400 to 1,400 Hz (SDR-08), in whole cents, and one without an octave.
    for (low, high) in [(-165_i32, 2_004_i32), (-1_000, -710)] {
        let range = range(f64::from(low), f64::from(high));
        for tonic in [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ] {
            for (mode, _) in sonarithm_spec::v02::MODES {
                let name = format!("{tonic} {mode}");
                let scale = named(&name);
                let mut largest = 0.0_f64;
                let mut stretches: Vec<(f64, f64, f64)> = Vec::new();
                for cent in low..=high {
                    let pitch = f64::from(cent);
                    let snapped = scale.snap_within(Cents(pitch), Some(range)).unwrap().0;
                    largest = largest.max((snapped - pitch).abs());
                    match stretches.last_mut() {
                        Some((at, _, to)) if *at == snapped => *to = pitch,
                        _ => stretches.push((snapped, pitch, pitch)),
                    }
                }
                let cost = scale.cost_within(range).unwrap();
                assert_eq!(cost.pitches, stretches.len(), "{name}");
                assert_eq!(cost.largest_shift.0, largest, "{name}");
                let widest = stretches.iter().map(|(_, a, b)| b - a).fold(0.0, f64::max);
                // The search goes from cent to cent, so it can miss up to one at a border.
                let more = cost.widest.0 - widest;
                assert!((0.0..=1.0).contains(&more), "{name}: {more}");
            }
        }
    }
}

/// A range between two degrees holds none, and one on a single degree holds it.
#[test]
fn sdr_10_a_range_without_a_degree_has_no_cost() {
    let scale = named("C major pentatonic");
    // C5 is 300 cents above A4, D5 500.
    assert_eq!(scale.cost_within(range(310.0, 490.0)), None);
    assert_eq!(scale.cost_within(range(f64::NAN, 490.0)), None);
    let one = scale.cost_within(range(300.0, 490.0)).unwrap();
    assert_eq!(
        (one.pitches, one.largest_shift.0, one.widest.0),
        (1, 190.0, 190.0)
    );
}
