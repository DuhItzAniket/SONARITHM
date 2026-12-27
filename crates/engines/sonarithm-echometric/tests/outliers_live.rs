// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The `outliers` detector on sliding windows, as a live stream shows them, and on rounded
//! readings (F-320).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    reason = "integration test; made numbers"
)]

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use sonarithm_core::math;
use sonarithm_echometric::detect::{Series, outliers};

/// Numbers that look random and are the same everywhere (`SplitMix64`).
struct Numbers(u64);

impl Numbers {
    /// Evenly between 0 and 1.
    fn even(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// Normal, with a standard deviation of 1.
    fn normal(&mut self) -> f64 {
        (-2.0 * math::ln(1.0 - self.even())).sqrt() * math::cos(TAU * self.even())
    }

    /// Student's t with 3 degrees of freedom: noise with heavy tails.
    fn heavy(&mut self) -> f64 {
        let normal = self.normal();
        let squares: f64 = (0..3).map(|_| self.normal()).map(|v| v * v).sum();
        normal / (squares / 3.0).sqrt()
    }

    /// A count of events whose mean is `mean`.
    fn count(&mut self, mean: f64) -> f64 {
        let (mut events, mut product) = (0, self.even());
        while product > math::exp(-mean) {
            events += 1;
            product *= self.even();
        }
        f64::from(events)
    }
}

/// The places of the outliers in `values`.
fn found(values: &[f64]) -> Vec<usize> {
    let series = Series::new(values.iter().enumerate().map(|(i, &v)| (i as u64, Some(v))));
    outliers::detect(&series)
        .iter()
        .map(|finding| finding.first as usize)
        .collect()
}

/// Every row that is an outlier in one of the windows of 150 rows, five rows apart (30 s at 5
/// rows a second, once a second), with how many newer rows there were when it first was.
fn live(values: &[f64]) -> BTreeMap<usize, usize> {
    let mut out = BTreeMap::new();
    for end in (150..=values.len()).step_by(5) {
        for at in found(&values[end - 150..end]) {
            let row = end - 150 + at;
            out.entry(row).or_insert(end - 1 - row);
        }
    }
    out
}

/// The recorded rows, `(seconds, value)`.
fn recorded() -> Vec<(f64, f64)> {
    let text = include_str!("data/f-320-live-wave.json");
    let file: serde_json::Value = serde_json::from_str(text).unwrap();
    serde_json::from_value(file["rows"].clone()).unwrap()
}

/// F-320: a live wave in which 400 came twice. Every window of 30 s names at most those two
/// rows, and each is named as soon as one more row is there, or a few more.
#[test]
fn f_320_the_recorded_wave_has_only_its_two_spikes() {
    let rows = recorded();
    let mut first = BTreeMap::new();
    for end in 120..=rows.len() {
        let newest = rows[end - 1].0;
        let start = rows.iter().position(|row| row.0 >= newest - 30.0).unwrap();
        let values: Vec<f64> = rows[start..end].iter().map(|row| row.1).collect();
        for at in found(&values) {
            first.entry(start + at).or_insert(end - 1 - start - at);
        }
    }
    let named: Vec<f64> = first.keys().map(|&row| rows[row].1).collect();
    assert_eq!(named, [400.0, 400.0], "{first:?}");
    assert!(first.values().all(|&newer| newer <= 3), "{first:?}");
}

/// F-320: ten minutes of smooth data with noise and without any outlier. Of these the detector
/// named hundreds to a thousand rows before. The limits are the most in 40 other seeds, or more.
#[test]
fn f_320_smooth_data_gives_hardly_any_false_outlier() {
    type Shape = fn(usize, &mut Numbers) -> f64;
    let shapes: [(&str, Shape, usize); 6] = [
        (
            "wave of 10 s",
            |i, r| 20.0 * math::sin(TAU * i as f64 / 50.0) + r.normal(),
            2,
        ),
        (
            "wave of 20 s",
            |i, r| 20.0 * math::sin(TAU * i as f64 / 100.0) + r.normal(),
            12,
        ),
        (
            "wave of 60 s",
            |i, r| 20.0 * math::sin(TAU * i as f64 / 300.0) + 0.2 * r.normal(),
            2,
        ),
        (
            "wave, no noise",
            |i, _| 20.0 * math::sin(TAU * i as f64 / 50.0),
            0,
        ),
        ("ramp", |i, r| i as f64 + r.normal(), 2),
        ("counter that starts again", |i, _| (i % 80) as f64, 0),
    ];
    for (name, shape, most) in shapes {
        for seed in 0..3 {
            let mut numbers = Numbers(seed);
            let values: Vec<f64> = (0..3_000).map(|i| shape(i, &mut numbers)).collect();
            let named = live(&values);
            assert!(named.len() <= most, "{name}, seed {seed}: {named:?}");
        }
    }
}

/// F-320: a spike as high as the wave is found at its top, on its slope and at its bottom, near
/// both ends of a window too, and one spike does not hide the next. Only the first and the last
/// value are never judged (F-205).
#[test]
fn f_320_a_spike_on_a_wave_is_found_wherever_it_is() {
    for place in [1, 2, 3, 5, 10, 60, 75, 87, 139, 144, 146, 147, 148] {
        for seed in 0..12 {
            let mut numbers = Numbers(seed);
            let mut values: Vec<f64> = (0..150)
                .map(|i| 20.0 * math::sin(TAU * (i + 4 * seed as usize) as f64 / 50.0))
                .map(|v| v + 0.2 * numbers.normal())
                .collect();
            values[place] += 20.0;
            assert_eq!(found(&values), [place], "place {place}, seed {seed}");
            let other = if place < 75 { place + 50 } else { place - 50 };
            values[other] += 20.0;
            assert_eq!(found(&values).len(), 2, "place {place}, seed {seed}");
        }
    }
}

/// F-320: in noise an event of up to four values is found at every one of them; one of five is a
/// shift, for `changepoints`.
#[test]
fn f_320_an_event_may_last_four_values() {
    for (length, named) in [(1, 1), (2, 2), (4, 4), (5, 0)] {
        let mut numbers = Numbers(length as u64);
        let mut values: Vec<f64> = (0..100).map(|_| 0.3 * numbers.normal()).collect();
        for value in &mut values[50..50 + length] {
            *value += 40.0;
        }
        assert_eq!(found(&values).len(), named, "{length} values");
    }
}

/// `values` with the numbers of `changes` in place of the ones at their rows.
fn with(mut values: Vec<f64>, changes: &[(usize, f64)]) -> Vec<f64> {
    for &(row, value) in changes {
        values[row] = value;
    }
    values
}

/// F-208, F-320 review: on a still line one row that differs is an outlier. A change of a few
/// rows is not, whatever its size: 20.0 to 20.1 is no alarm, but 400 for two rows is none either
/// (a known limit).
#[test]
fn f_320_on_a_still_line_only_a_single_row_is_an_outlier() {
    for (level, other) in [(20.0, 20.1), (20.0, 21.0), (50.0, 400.0)] {
        let still = vec![level; 150];
        assert_eq!(found(&with(still.clone(), &[(60, other)])), [60]);
        for rows in 2..=4 {
            let changes: Vec<(usize, f64)> = (60..60 + rows).map(|row| (row, other)).collect();
            let named = found(&with(still.clone(), &changes));
            assert_eq!(named, Vec::<usize>::new(), "{rows} rows of {other}");
        }
    }
    // A set point that is reached with a little too much, and a counter that waits at 100.
    let settling = [(100, 26.0), (101, 25.5), (102, 25.2), (103, 25.1)];
    let steps: Vec<f64> = (0..150)
        .map(|i| if i < 100 { 20.0 } else { 25.0 })
        .collect();
    assert_eq!(found(&with(steps, &settling)), Vec::<usize>::new());
    let counter: Vec<f64> = (0..150)
        .map(|i| if i < 100 { 100.0 } else { f64::from(i - 100) })
        .collect();
    assert_eq!(found(&counter), Vec::<usize>::new());
}

/// F-320 review: on a still line a second spike is an outlier at once when it is at least three
/// times as high as the first, and otherwise once the first has left the window (F-208). It is
/// late then, but it is found.
#[test]
fn f_320_a_second_spike_on_a_still_line_is_found_late() {
    for (first, second, late) in [
        (30.0, 30.0, true),
        (30.0, 80.0, true),
        (75.0, 40.0, true),
        (30.0, 90.0, false),
    ] {
        let still = vec![20.0; 400];
        let values = with(still, &[(160, 20.0 + first), (200, 20.0 + second)]);
        let named = live(&values);
        assert_eq!(named.keys().copied().collect::<Vec<_>>(), [160, 200]);
        assert_eq!(named[&200] > 100, late, "{first}, then {second}: {named:?}");
        assert!(named[&160] < 10);
    }
}

/// F-320 review: a counter that starts again has no outliers there, also when no value comes
/// twice in the window, and few when its steps are not all the same.
#[test]
fn f_320_a_counter_that_starts_again_has_no_outliers() {
    for (start, step, size) in [(100, 1, 200), (0, 3, 200), (0, 7, 500), (40, 1, 80)] {
        let counter: Vec<f64> = (0..600)
            .map(|i| f64::from((start + step * i) % size))
            .collect();
        assert!(live(&counter).is_empty(), "{step} a row, up to {size}");
    }
    // About 180 restarts in an hour of 18,000 rows. The limits are the measured shares with
    // room; steps between 0 and 10 are a known limit (ADR-0031).
    let of = |most: usize, step: fn(&mut Numbers) -> f64| {
        let mut numbers = Numbers(5);
        let mut count = 0.0;
        let values: Vec<f64> = (0..6_000)
            .map(|_| {
                count = (count + step(&mut numbers)) % 500.0;
                count
            })
            .collect();
        let named = live(&values).len();
        assert!(named <= most, "{named} instead of at most {most}");
    };
    of(15, |r| 3.0 + r.normal());
    of(25, |r| r.count(1.0));
    of(80, |r| r.count(3.0));
}

/// F-320 review: spikes in short tables. A spike makes two large steps, so a scale of all steps
/// was too large there.
#[test]
fn f_320_spikes_in_short_tables_are_found() {
    let tables: [(&[f64], &[usize]); 6] = [
        (&[5.0, 5.0, 900.0, 5.0, 5.0], &[2]),
        (&[10.2, 11.1, 3_000.0, 10.3, 11.0], &[2]),
        (&[10.2, 11.1, 10.4, 3_000.0, 10.3, 11.0, 10.9], &[3]),
        (
            &[10.2, 11.1, 3_000.0, 10.3, 11.0, 3_100.0, 10.7, 10.4, 10.9],
            &[2, 5],
        ),
        (
            &[
                10.2, 11.1, 3_000.0, 10.3, 11.0, 3_100.0, 10.7, 10.4, 10.9, 2_900.0, 10.1, 10.6,
            ],
            &[2, 5, 9],
        ),
        (&[10.2, 11.1, 10.4, 10.3, 11.0], &[]),
    ];
    for (values, spikes) in tables {
        assert_eq!(found(values), spikes, "{values:?}");
    }
}

/// Known limits (ADR-0031), so that a change of them is noticed. Several spikes close together
/// in a short table hide each other; where values go up and down in turn, a spike must be higher
/// than about 6 of these steps; and on still data 6 values give a score of at most 4.8, too
/// little for an alarm.
#[test]
fn f_320_known_limits() {
    let none = Vec::<usize>::new();
    assert_eq!(found(&[12.0, 95.0, 13.0, 92.0, 11.0, 13.0]), none);
    let three = [
        10.2, 3_000.0, 10.3, 11.0, 3_100.0, 10.7, 2_900.0, 10.4, 10.9,
    ];
    assert_eq!(found(&three), none);
    let turns: Vec<f64> = (0..150)
        .map(|i| if i % 2 == 0 { 18.0 } else { 24.0 })
        .collect();
    assert_eq!(found(&with(turns.clone(), &[(75, 60.0)])), none);
    assert_eq!(found(&with(turns, &[(75, 79.0)])), [75]);
    let score = |values: &[f64]| -> f64 {
        let series = Series::new(values.iter().enumerate().map(|(i, &v)| (i as u64, Some(v))));
        outliers::detect(&series)[0].score.unwrap()
    };
    assert!(score(&[20.0, 20.0, 20.0, 900.0, 20.0, 20.0]) < 5.0);
    assert!(score(&[20.0, 20.0, 20.0, 900.0, 20.0, 20.0, 20.0]) > 5.0);
}

/// ADR-0031, F-320 review: the outliers do not depend on the unit, also for numbers so small
/// that a product of two of them is 0, and for huge ones.
#[test]
fn f_320_outliers_do_not_depend_on_the_unit() {
    let mut numbers = Numbers(3);
    let noise: Vec<f64> = (0..60).map(|_| numbers.normal()).collect();
    let values = with(noise, &[(20, 12.0), (41, -9.0)]);
    let named = found(&values);
    assert!(named.contains(&20) && named.contains(&41), "{named:?}");
    for factor in [1e-300, 1e-170, 1e-6, 1e9, 1e300, -1.0] {
        let scaled: Vec<f64> = values.iter().map(|v| v * factor).collect();
        assert_eq!(found(&scaled), named, "{factor:e}");
    }
}

/// How many of 200 series of 200 values have an outlier, in percent, and how often one of the
/// `length` values that are `shift` higher is named.
fn rate(length: usize, shift: f64, value: impl Fn(&mut Numbers) -> f64) -> f64 {
    let mut hits = 0;
    for seed in 0..200 {
        let mut numbers = Numbers(seed * 7_919);
        let mut values: Vec<f64> = (0..200).map(|_| value(&mut numbers)).collect();
        for v in &mut values[90..90 + length] {
            *v += shift;
        }
        for v in &mut values {
            *v = v.round();
        }
        let named = found(&values);
        let hit = if length == 0 {
            !named.is_empty()
        } else {
            named.iter().any(|at| (90..90 + length).contains(at))
        };
        hits += usize::from(hit);
    }
    hits as f64 / 2.0
}

/// F-320: readings rounded to whole numbers. The shares are what was measured, with some room:
/// before, 73 % of the series with noise 2 had a false outlier, and 61 % of the counts with a
/// mean of 3.
#[test]
fn f_320_rounded_readings_give_few_false_outliers() {
    let shares = [
        ("noise 0.8", rate(0, 0.0, |r| 0.8 * r.normal()), 4.0),
        ("noise 1", rate(0, 0.0, Numbers::normal), 5.0),
        ("noise 2", rate(0, 0.0, |r| 2.0 * r.normal()), 8.0),
        ("counts, mean 1", rate(0, 0.0, |r| r.count(1.0)), 5.0),
        ("counts, mean 3", rate(0, 0.0, |r| r.count(3.0)), 25.0),
    ];
    for (name, share, most) in shares {
        assert!(share <= most, "{name}: {share} %");
    }
    // Heavy tails have real far values: rounding must not add to them.
    let named = |rounded: bool| -> usize {
        (0..100)
            .map(|seed| {
                let mut numbers = Numbers(seed);
                let values: Vec<f64> = (0..200)
                    .map(|_| numbers.heavy())
                    .map(|v| if rounded { v.round() } else { v })
                    .collect();
                found(&values).len()
            })
            .sum()
    };
    assert!(named(true) <= named(false));
}

/// F-320: short shifts in rounded readings, which the MAD in whole numbers hid.
#[test]
fn f_320_short_shifts_in_rounded_readings_are_found() {
    let shares = [
        (
            "noise 1, 4 for 3 values",
            rate(3, 4.0, Numbers::normal),
            30.0,
        ),
        (
            "noise 1, 6 for 3 values",
            rate(3, 6.0, Numbers::normal),
            90.0,
        ),
        (
            "noise 2, 12 for 3 values",
            rate(3, 12.0, |r| 2.0 * r.normal()),
            95.0,
        ),
    ];
    for (name, share, least) in shares {
        assert!(share >= least, "{name}: {share} %");
    }
}
