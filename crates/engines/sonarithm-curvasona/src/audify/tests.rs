// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

use serde_json::{Value, json};
use sonarithm_compiler::{Compiled, Compiler, Failure, Platform};
use sonarithm_core::engine::CancelToken;
use sonarithm_core::score::Score;

use super::*;
use crate::Curvasona;

fn compile(spec: &Value) -> Result<Compiled, Failure> {
    let platform = Platform::new();
    let curvasona = Curvasona::new();
    let numisona = sonarithm_numisona::Numisona::new();
    let compiler: Compiler<DataBundle> =
        Compiler::new(&[&platform, &curvasona, &numisona]).unwrap();
    compiler.compile(&spec.to_string(), &CancelToken::new())
}

/// A sine of one cycle per unit of x over [0, 10], audified with `audify`.
fn sine_spec(audify: &Value) -> Value {
    json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "function", "expr": "sin(2*pi*x)", "domain": [0, 10], "samples": 1001 } },
        "tracks": [{ "id": "a", "mark": "audify", "audify": audify }]
    })
}

fn event(score: &Score) -> &Audify {
    score
        .tracks
        .iter()
        .flat_map(|t| &t.events)
        .find_map(|e| match e {
            ScoreEvent::Audify(a) => Some(a),
            _ => None,
        })
        .unwrap()
}

/// The output frequency: whole cycles between the first and last rising zero crossing,
/// over the time between them.
fn frequency(audify: &Audify) -> f64 {
    let rising: Vec<usize> = audify
        .samples
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
        .map(|(i, _)| i)
        .collect();
    let (Some(&first), Some(&last)) = (rising.first(), rising.last()) else {
        return 0.0;
    };
    #[expect(clippy::cast_precision_loss, reason = "test sizes")]
    let cycles = (rising.len() - 1) as f64;
    #[expect(clippy::cast_precision_loss, reason = "test sizes")]
    let seconds = (last - first) as f64 / audify.rate;
    cycles / seconds
}

fn codes_of(compiled: &Compiled) -> Vec<&str> {
    compiled
        .diagnostics
        .iter()
        .map(|d| d.code.as_str())
        .collect()
}

/// SDR-31: the seismic preset is k = 2200 (Dombois 2001).
#[test]
fn sdr_31_the_seismic_preset_is_k_2200() {
    assert!((SEISMIC_K - 2200.0).abs() < f64::EPSILON);
    // A day of 1 Hz seismometer data plays in under 40 s; its band, k/T to k·fs/2, runs
    // from about 0.03 Hz to 1.1 kHz.
    let day = calculate(1.0, 86_400, SEISMIC_K);
    assert!((day.duration.0 - 86_400.0 / 2200.0).abs() < 1e-9);
    assert!((day.band[1] - 1100.0).abs() < 1e-9);
    assert_eq!(day.audible.map(|a| a[1]), Some(1100.0));
}

/// SDR-31: the calculator reports k, the duration T/k and the band, and the band comes from
/// the target band's top when `band` is given.
#[test]
fn sdr_31_the_calculator_reports_k_duration_and_band() {
    let speedup = calculate(100.0, 1000, 50.0);
    assert!((speedup.duration.0 - 0.2).abs() < 1e-12);
    assert!((speedup.band[0] - 5.0).abs() < 1e-12 && (speedup.band[1] - 2500.0).abs() < 1e-12);
    assert_eq!(speedup.audible, Some([20.0, 2500.0]));
    assert!((k_for_band(100.0, 4000.0) - 80.0).abs() < 1e-12);
    assert!(calculate(1.0, 100, 1e-3).audible.is_none());
}

/// SDR-31, C03-T05: a sine in gives the expected tone out. One cycle per unit of x, at
/// k = 440, sounds at 440 Hz, though the function table has extra rows at its critical
/// points (it is interpolated onto an even grid first).
#[test]
fn sdr_31_a_sine_in_gives_the_expected_tone_out() {
    let compiled = compile(&sine_spec(&json!({ "k": 440 }))).unwrap();
    let audify = event(&compiled.score);
    let f = frequency(audify);
    assert!((f - 440.0).abs() < 2.0, "{f} Hz");
    assert!((audify.duration().0 - 10.0 / 440.0).abs() < 1e-3);
    assert!(audify.samples.iter().all(|s| s.abs() <= 1.0));
    assert!(
        codes_of(&compiled).contains(&"SNR-ENG-460"),
        "{:?}",
        codes_of(&compiled)
    );
    // The Audify event needs IR version 2 (RFC-0007 §4); the header's fingerprint scheme 2
    // needs 3 (RFC-0008 §6).
    assert_eq!(compiled.score.header.ir_version, 3);
    let mut events_only = compiled.score.clone();
    events_only.header.data_fingerprint_scheme = 1;
    assert_eq!(events_only.required_ir_version(), 2);
}

/// `audify.band` chooses k so that the series' top frequency lands at the band's top.
#[test]
fn sdr_31_a_target_band_sets_k() {
    let compiled = compile(&sine_spec(&json!({ "band": { "hz": [20, 2000] } }))).unwrap();
    let audify = event(&compiled.score);
    // k = 2·2000/fs, so the playback rate k·fs is 4000 samples per second.
    assert!((audify.rate - 4000.0).abs() < 1e-6, "{}", audify.rate);
}

/// RFC-0007 amendments 3 and 4: k outside 0.001 to 10 billion is refused; a band wholly outside
/// hearing is refused; a band partly outside is a warning.
#[test]
fn sdr_31_k_bounds_and_inaudible_bands() {
    let refused = |audify: &Value, code: &str| {
        let Err(Failure::Invalid(diagnostics)) = compile(&sine_spec(audify)) else {
            unreachable!("{audify} should be refused");
        };
        assert!(
            diagnostics.iter().any(|d| d.code.as_str() == code),
            "{audify}: {diagnostics:?}"
        );
    };
    refused(&json!({ "k": 1.1e10 }), "SNR-ENG-463");
    refused(&json!({ "k": 0.0001 }), "SNR-ENG-463");
    // About 100 samples per unit: k = 0.01 puts the whole band below 20 Hz.
    refused(&json!({ "k": 0.01 }), "SNR-ENG-462");
    // k = 5 sounds from 0.5 Hz to 250 Hz: partly below hearing.
    let partly = compile(&sine_spec(&json!({ "k": 5 }))).unwrap();
    assert!(
        codes_of(&partly).contains(&"SNR-ENG-461"),
        "{:?}",
        codes_of(&partly)
    );
}

/// F-258: when the listener gave no k, and the one chosen from the rows is out of range, the
/// message says how far apart the rows are and what to do. It names no number that nobody
/// entered. A k that was given keeps its message.
#[test]
fn f_258_rows_too_far_apart_are_named_and_not_the_k() {
    let message = |step: f64, audify: &Value| -> String {
        let values: Vec<Value> = (0..40)
            .map(|i| json!({ "x": f64::from(i) * step, "y": i % 7 }))
            .collect();
        let mut track = json!({ "id": "a", "mark": "audify" });
        if !audify.is_null() {
            track["audify"] = audify.clone();
        }
        let spec = json!({
            "specVersion": "0.1",
            "data": { "source": { "kind": "inline", "values": values } },
            "substrate": { "time": { "field": "x" } },
            "tracks": [track]
        });
        let Err(Failure::Invalid(diagnostics)) = compile(&spec) else {
            unreachable!("a step of {step} should be refused");
        };
        let found = diagnostics
            .iter()
            .find(|d| d.code.as_str() == "SNR-ENG-463");
        let found = found.unwrap_or_else(|| unreachable!("{step}, {audify}: {diagnostics:?}"));
        found.message.clone()
    };
    let far = "The rows are too far apart for audification: 2000000 on average in `x`. Play the data as notes instead.";
    assert_eq!(message(2e6, &Value::Null), far);
    // Rows 1,000,000 apart would play (k = 8 billion), but not in this band: it is about the
    // band.
    assert_eq!(
        message(1e6, &json!({ "band": { "hz": [20, 16_000] } })),
        "A band up to 16000 Hz needs the speed-up k = 32000000000, which is outside 0.001 to 10 billion. Choose another band, or leave it out."
    );
    // Rows that do not play by default either: it is about them.
    assert_eq!(message(2e6, &json!({ "band": { "hz": [20, 8_000] } })), far);
    assert_eq!(
        message(1e-9, &Value::Null),
        "The rows are too close together for audification. Play the data as notes instead."
    );
    assert_eq!(
        message(2e6, &json!({ "k": 2e10 })),
        "The speed-up k = 20000000000 is outside 0.001 to 10 billion."
    );
}

/// RFC-0007 amendment 4: k = 10^10 passes and the next number above it does not. The output's
/// rate is k·fs whatever the size of k.
#[test]
fn rfc_0007_amendment_4_k_ends_at_ten_billion() {
    assert!(in_range(1e10) && !in_range(1e10_f64.next_up()));
    assert!(in_range(1e-3) && !in_range(1e-3_f64.next_down()));
    // Rows 1,250,000 apart put the default k at the bound.
    let fs = 1.0 / 1_250_000.0;
    assert!((choose_k(None, None, fs) - 1e10).abs() < 1e-3);
    assert_eq!(spacing(fs, None), None);
    for gap in [1.0, 3_600.0, 86_400.0, 604_800.0, 1_250_000.0] {
        let fs = 1.0 / gap;
        let speedup = calculate(fs, 4_000, choose_k(None, None, fs));
        assert!(
            (speedup.duration.0 - 0.5).abs() < 1e-12,
            "{gap}: {speedup:?}"
        );
        assert!(
            (speedup.band[1] - 4_000.0).abs() < 1e-9,
            "{gap}: {speedup:?}"
        );
    }
}

/// RFC-0007 amendment 4 (`INFER`): an audification shorter than 0.2 s is noted as Info, by a
/// compile and by the calculator; one of 0.2 s is not, nor one that nobody can hear.
#[test]
fn rfc_0007_amendment_4_a_very_short_sound_is_noted() {
    let at_8000 = |count: usize| calculate(1.0, count, 8_000.0);
    assert!(is_short(&at_8000(1_599)) && !is_short(&at_8000(1_600)));
    // The sine has about 1,000 samples over 10 units: k = 100 is 0.1 s, k = 20 is 0.5 s.
    let short = compile(&sine_spec(&json!({ "k": 100 }))).unwrap();
    let note = short
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "SNR-ENG-467");
    let note = note.unwrap();
    assert_eq!(note.severity, sonarithm_core::Severity::Info);
    assert!(
        note.message
            .ends_with("s long, so it may be heard as a click."),
        "{note:?}"
    );
    let long = compile(&sine_spec(&json!({ "k": 20 }))).unwrap();
    assert!(
        !codes_of(&long).contains(&"SNR-ENG-467"),
        "{:?}",
        codes_of(&long)
    );
}

/// F-258: the distance is said in the longest unit of time that fits, rounded for reading.
#[test]
fn f_258_the_distance_is_said_in_a_unit_that_fits() {
    let day = 86_400.0;
    for (seconds, count, unit) in [
        (180.0, 3.0, "minute"),
        (3_599.0, 1.0, "hour"),
        (3_600.0, 1.0, "hour"),
        (5_400.0, 1.5, "hour"),
        (day, 1.0, "day"),
        (7.0 * day, 7.0, "day"),
        (30.44 * day, 30.0, "day"),
        (365.0 * day, 1.0, "year"),
        (4_265_000_000.0, 135.0, "year"),
        (30.0, 30.0, "second"),
    ] {
        let spacing = Spacing {
            far: true,
            gap: seconds,
            field: None,
        };
        let (found, name) = spacing.time().unwrap();
        assert!(
            (found - count).abs() < 1e-9 && name == unit,
            "{seconds}: {found} {name}"
        );
    }
    let hour = Spacing {
        far: true,
        gap: 3_600.0,
        field: None,
    };
    assert_eq!(
        hour.to_string(),
        "The rows are too far apart for audification: 1 hour on average. Play the data as notes instead."
    );
}

/// SDR-44 (`INFER`, experimental, no study): without `k` or `band`, k puts the top of the
/// band at 4 kHz.
#[test]
fn sdr_44_infer_the_default_k_puts_the_top_of_the_band_at_4_khz() {
    let spec = json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "function", "expr": "sin(2*pi*x)", "domain": [0, 10], "samples": 1001 } },
        "tracks": [{ "id": "a", "mark": "audify" }]
    });
    let compiled = compile(&spec).unwrap();
    let audify = event(&compiled.score);
    assert!(
        (audify.rate - 2.0 * DEFAULT_TOP_HZ).abs() < 1e-6,
        "{}",
        audify.rate
    );
}

/// SDR-23: the level is the `loudness` value, or −18 dB.
#[test]
fn audification_level_follows_loudness() {
    let default = compile(&sine_spec(&json!({ "k": 440 }))).unwrap();
    assert!((event(&default.score).gain.0 - DEFAULT_LOUDNESS.0).abs() < f64::EPSILON);
    let quiet = json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "function", "expr": "sin(2*pi*x)", "domain": [0, 10], "samples": 1001 } },
        "tracks": [{ "id": "a", "mark": "audify", "audify": { "k": 440 },
                     "channels": { "loudness": { "value": -24 } } }]
    });
    if let Ok(compiled) = compile(&quiet) {
        assert!((event(&compiled.score).gain.0 + 24.0).abs() < f64::EPSILON);
    }
}

#[test]
fn uniform_interpolates_uneven_rows() {
    let values = [Some(0.0), Some(1.0), Some(3.0)];
    let times = [Some(0.0), Some(1.0), Some(3.0)];
    let (even, fs) = uniform(&values, &times).unwrap();
    assert!((fs - 2.0 / 3.0).abs() < 1e-12);
    let got: Vec<f64> = even.into_iter().flatten().collect();
    assert_eq!(got.len(), 3);
    assert!((got[1] - 1.5).abs() < 1e-12, "{got:?}");
    assert!(uniform(&values, &[Some(1.0), Some(1.0), Some(1.0)]).is_none());
}

/// #520 review: audify reads every time type `play_rows` orders by, temporal ones in
/// seconds, so its rate is per second whatever the unit.
#[test]
fn times_are_read_in_seconds_for_every_temporal_type() {
    use std::sync::Arc;

    use arrow_array::{
        ArrayRef, Date32Array, Float64Array, RecordBatch, TimestampMicrosecondArray, UInt16Array,
    };
    use arrow_schema::{DataType, Field, Schema, TimeUnit};
    use sonarithm_core::TableId;

    let schema = Arc::new(Schema::new(vec![
        Field::new("day", DataType::Date32, true),
        Field::new("at", DataType::Timestamp(TimeUnit::Microsecond, None), true),
        Field::new("step", DataType::UInt16, true),
        Field::new("y", DataType::Float64, true),
    ]));
    let columns: Vec<ArrayRef> = vec![
        Arc::new(Date32Array::from(vec![0, 1, 2])),
        Arc::new(TimestampMicrosecondArray::from(vec![0, 500_000, 1_000_000])),
        Arc::new(UInt16Array::from(vec![10, 20, 30])),
        Arc::new(Float64Array::from(vec![1.0, 2.0, 3.0])),
    ];
    let batch = RecordBatch::try_new(Arc::clone(&schema), columns).unwrap();
    let table = Table::new(TableId(1), "t", schema, vec![batch]).unwrap();
    let seconds = |name| times(&table, name).unwrap();
    assert_eq!(seconds("day"), [Some(0.0), Some(86_400.0), Some(172_800.0)]);
    assert_eq!(seconds("at"), [Some(0.0), Some(0.5), Some(1.0)]);
    assert_eq!(seconds("step"), [Some(10.0), Some(20.0), Some(30.0)]);
}
