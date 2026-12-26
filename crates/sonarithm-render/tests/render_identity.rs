// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The benchmark render is bit-identical to the A05 render graph (PB-03, #185). The speed
//! work changes how voices are computed, never what they compute: the 60 s benchmark Score
//! (DS-006) must render to the same samples, so every golden case and replication record
//! stays valid (ADR-0013). The hash below was taken from the render before the speed work.

#![allow(
    clippy::unwrap_used,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use sonarithm_core::{
    Audify, Breakpoint, Cents, Db, Glide, Pan, SampleRate, ScoreEvent, ScoreTrack, Seconds, TrackId,
};
use sonarithm_render::fixtures::{BENCHMARK_SEED, benchmark_score};
use sonarithm_render::graph::Command;
use sonarithm_render::{Graph, GraphConfig, OfflineRender, PlanConfig, RenderPlan};

/// FNV-1a over the samples' bit patterns: stable across platforms and Rust versions.
fn fnv1a(samples: &[f32]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for sample in samples {
        for byte in sample.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

fn render(block: usize) -> Vec<f32> {
    let score = benchmark_score(60.0, BENCHMARK_SEED);
    let plan = RenderPlan::build(&score, &PlanConfig::new(SampleRate::HZ_48000))
        .unwrap()
        .plan;
    OfflineRender::new(plan, block).render_all()
}

/// The hash of the 60 s benchmark render with the A05 voices (before #185).
const A05_BENCHMARK_HASH: u64 = 4_290_137_234_021_000_538;

#[test]
fn the_benchmark_render_is_bit_identical_to_the_a05_graph() {
    let samples = render(256);
    assert_eq!(samples.len(), 2 * 48_000 * 60, "60 s of stereo frames");
    assert_eq!(fnv1a(&samples), A05_BENCHMARK_HASH);
}

/// F-287: a render that plays at one speed from the start is what it was before voices
/// followed a change of speed, to the bit. The hashes were taken from the graph before that.
#[test]
fn a_steady_speed_renders_as_it_did_before_f_287() {
    let mut score = benchmark_score(4.0, BENCHMARK_SEED);
    let curve = (0..=40_u32)
        .map(|k| {
            let k = f64::from(k);
            let mut point = Breakpoint::new(Seconds(k / 10.0), Cents(k * 37.0 % 900.0));
            point.gain = Db(-6.0 - k % 7.0);
            point.pan = Pan(k % 5.0 / 5.0 - 0.4);
            point.brightness = k % 4.0 / 4.0;
            point
        })
        .collect();
    #[expect(clippy::cast_possible_truncation, reason = "samples are f32")]
    let series = (0..90_000)
        .map(|i| (0.4 * sonarithm_core::math::sin(0.05 * f64::from(i))) as f32)
        .collect();
    for (id, event) in [
        (
            "glide",
            ScoreEvent::Glide(Glide::new(Seconds(0.0), Seconds(4.0), curve)),
        ),
        (
            "series",
            ScoreEvent::Audify(Audify::new(Seconds(0.01), 48_000.0, series)),
        ),
    ] {
        let mut track = ScoreTrack::new(
            TrackId::new(id),
            sonarithm_core::TrackRole::Data,
            sonarithm_core::EngineId::from_static("numisona"),
            sonarithm_core::InstrumentRef("saw".to_owned()),
        );
        track.events = vec![event];
        score.tracks.push(track);
    }
    let plan = RenderPlan::build(&score, &PlanConfig::new(SampleRate::HZ_48000))
        .unwrap()
        .plan;
    let heard = |speed: f64| {
        let mut graph = Graph::new(plan.clone(), GraphConfig::offline(256));
        graph.apply(Command::SetSpeed(speed));
        graph.apply(Command::Play);
        let mut out = vec![0.0; 2 * 96_000];
        for chunk in out.chunks_mut(512) {
            graph.process(chunk);
        }
        fnv1a(&out)
    };
    let hashes = [0.3, 0.7, 1.1, 1.5, 4.0].map(heard);
    assert_eq!(
        hashes,
        [
            11_424_204_743_727_493_382,
            4_764_437_898_588_307_522,
            14_906_723_035_167_000_212,
            14_159_790_879_599_802_659,
            18_022_289_176_298_238_006,
        ]
    );
}

#[test]
fn the_benchmark_render_does_not_depend_on_the_block_size() {
    // An odd block size splits every voice run differently from 256.
    assert_eq!(fnv1a(&render(61)), A05_BENCHMARK_HASH);
}
