// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The insights of an audification have markers at the moments when their rows sound
//! (C05-T13; RFC-0009 §2, amendment note 2026-12-28), whatever rows it plays. Each series here
//! has one spike, so where the encoder put it is read from the waveform itself.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_precision_loss,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use serde_json::{Value, json};
use sonarithm::score::{Audify, ScoreEvent};
use sonarithm::{Compiled, Sonarithm, Spec};

/// The rows `t`, level but for a spike at row `spike`.
fn rows(times: &[f64], spike: usize) -> Vec<Value> {
    times
        .iter()
        .enumerate()
        .map(|(row, t)| json!({ "t": t, "y": if row == spike { 1_000 } else { row % 3 } }))
        .collect()
}

/// An audification of `values` with `outliers` detected.
fn compiled(values: &[Value], filter: Option<&str>) -> Compiled {
    let mut track = json!({ "id": "a", "mark": "audify" });
    if let Some(expr) = filter {
        track["filter"] = json!({ "expr": expr });
    }
    let spec = json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "inline", "values": values } },
        "substrate": { "time": { "field": "t" } },
        "tracks": [track],
        "analysis": { "detect": ["outliers"] }
    });
    Sonarithm::new()
        .compile(&Spec::from_json_str(spec.to_string()).unwrap())
        .unwrap_or_else(|err| panic!("{err}"))
}

fn audify(compiled: &Compiled) -> &Audify {
    let mut events = compiled.score().tracks.iter().flat_map(|t| &t.events);
    events
        .find_map(|event| match event {
            ScoreEvent::Audify(audify) => Some(audify),
            _ => None,
        })
        .unwrap()
}

/// The one marker is about `row` and within a sample of the waveform's peak; returns its
/// place, in samples.
fn at_the_spike(name: &str, compiled: &Compiled, row: u64) -> f64 {
    let [marker] = compiled.score().markers.as_slice() else {
        panic!("{name}: one marker: {:?}", compiled.score().markers)
    };
    assert_eq!(marker.src.unwrap().start, row, "{name}");
    let audify = audify(compiled);
    let peak = (0..audify.samples.len())
        .max_by(|&a, &b| audify.samples[a].abs().total_cmp(&audify.samples[b].abs()))
        .unwrap();
    let place = (marker.t.0 - audify.t.0) * audify.rate;
    assert!(
        (place - peak as f64).abs() <= 1.0,
        "{name}: the marker is at sample {place}, the spike at {peak}"
    );
    place
}

/// Rows 0 to `count` - 1 at one a unit.
fn even(count: u32) -> Vec<f64> {
    (0..count).map(f64::from).collect()
}

#[test]
fn a11y_23_a_filter_that_leaves_gaps_keeps_the_markers() {
    // The filter takes row 10 out, in front of the spike in row 40.
    let gap = compiled(&rows(&even(60), 40), Some("t != 10"));
    assert_eq!(audify(&gap).samples.len(), 59);
    at_the_spike("a gap", &gap, 40);
    // Two of three rows: far more gaps than rows between them.
    let mut thinned = rows(&even(180), 90);
    for (row, value) in thinned.iter_mut().enumerate() {
        value["keep"] = json!(u8::from(row % 3 == 0));
    }
    let thinned = compiled(&thinned, Some("keep > 0"));
    assert_eq!(audify(&thinned).samples.len(), 60);
    at_the_spike("two of three rows left out", &thinned, 90);
}

#[test]
fn a11y_23_rows_stored_out_of_time_order_are_marked_when_they_sound() {
    // Stored backwards: the spike in row 10 sounds after three quarters.
    let mut backwards = even(60);
    backwards.reverse();
    let place = at_the_spike("backwards", &compiled(&rows(&backwards, 10), None), 10);
    assert!((place - 49.0).abs() < 1e-9, "{place}");
    // Two blocks that were appended in the wrong order.
    let blocks: Vec<f64> = (30..60).chain(0..30).map(f64::from).collect();
    let place = at_the_spike("blocks", &compiled(&rows(&blocks, 5), None), 5);
    assert!((place - 35.0).abs() < 1e-9, "{place}");
}

#[test]
fn a11y_23_uneven_rows_are_marked_at_their_share_of_the_time() {
    // 40 rows, a gap of 20, then 40 more. The spike in row 50 is at t = 70 of 99.
    let times: Vec<f64> = (0..40).chain(60..100).map(f64::from).collect();
    let place = at_the_spike("uneven", &compiled(&rows(&times, 50), None), 50);
    assert!((place - 70.0 / 99.0 * 79.0).abs() < 1e-6, "{place}");
    // All three at once.
    let mut mixed = rows(&times, 50);
    mixed.reverse();
    let mixed = compiled(&mixed, Some("t != 5"));
    at_the_spike("uneven, backwards and filtered", &mixed, 29);
}

/// What was right before is the same to the bit: a whole table, in order, with even rows.
#[test]
fn rfc_0009_even_rows_keep_their_times_to_the_bit() {
    for step in [1.0, 0.1, 3_600.0] {
        let times: Vec<f64> = (0..500).map(|row| f64::from(row) * step).collect();
        let compiled = compiled(&rows(&times, 333), None);
        at_the_spike("even", &compiled, 333);
        let audify = audify(&compiled);
        let before = audify.t.0 + 333.0 / audify.rate;
        let now = compiled.score().markers[0].t.0;
        assert_eq!(now.to_bits(), before.to_bits(), "a step of {step}");
    }
}
