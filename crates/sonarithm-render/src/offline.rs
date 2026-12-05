// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The offline driver (06 §6, `OfflineBackend`): a plain loop at a fixed block size over
//! the same [`Graph::process`] that real-time playback calls (P4), so an export sounds
//! exactly like playback. The graph runs without the start-up ramp, and the master
//! limiter's look-ahead delay is compensated: frame 0 of the output is score frame 0.
//!
//! No floating-point mode is changed for the render. The DSP keeps its state free of
//! subnormal numbers by construction (filters flush their state, envelopes settle at exact
//! levels), so the real-time callback and this driver compute the same samples on every
//! platform, wasm32 included (coding-standards §10, §11.4).

use sonarithm_core::{Frames, SampleRate};

use crate::graph::{Command, Graph, GraphConfig};
use crate::plan::{Bus, RenderPlan};

/// The default offline block size: 256 frames (testing-strategy §5.1).
pub const DEFAULT_BLOCK: usize = 256;

/// Renders a plan from its start to its end in fixed blocks.
pub struct OfflineRender {
    graph: Graph,
    block: usize,
    length: u64,
    rendered: u64,
}

impl OfflineRender {
    /// A render of `plan` in blocks of `block_size` frames (at least 1), playing from the
    /// start. Allocates the graph.
    #[must_use]
    pub fn new(plan: RenderPlan, block_size: usize) -> Self {
        Self::with_config(plan, GraphConfig::offline(block_size.max(1)))
    }

    /// A render of `bus`'s part of `plan`'s master: the stem of that bus (C04-T07, 06 §7).
    /// The master is mixed and limited as in [`OfflineRender::new`], and the stem takes its
    /// gains and limiter gain frame by frame, so the stems of all buses sum to the master
    /// render up to f32 rounding. [`OfflineRender::limited_frames`] reports the master's.
    #[must_use]
    pub fn stem(plan: RenderPlan, block_size: usize, bus: Bus) -> Self {
        Self::with_config(plan, GraphConfig::offline(block_size.max(1)).with_stem(bus))
    }

    fn with_config(plan: RenderPlan, config: GraphConfig) -> Self {
        let block = config.max_block;
        let length = plan.length.0;
        let mut graph = Graph::new(plan, config);
        graph.apply(Command::Play);
        // Skip the limiter's delay so the output lines up with the Score.
        let mut skip = vec![0.0; 2 * block];
        let mut latency = graph.latency();
        while latency > 0 {
            let frames = latency.min(block);
            graph.process(&mut skip[..2 * frames]);
            latency -= frames;
        }
        Self {
            graph,
            block,
            length,
            rendered: 0,
        }
    }

    /// Frames processed with the master limiter engaged.
    #[must_use]
    pub fn limited_frames(&self) -> u64 {
        self.graph.limited_frames()
    }

    /// The sample rate of the plan.
    #[must_use]
    pub fn sample_rate(&self) -> SampleRate {
        self.graph.plan().sample_rate
    }

    /// The block size in frames.
    #[must_use]
    pub fn block_size(&self) -> usize {
        self.block
    }

    /// The total length in frames.
    #[must_use]
    pub fn length(&self) -> Frames {
        Frames(self.length)
    }

    /// Frames not rendered yet.
    #[must_use]
    pub fn remaining(&self) -> u64 {
        self.length - self.rendered
    }

    /// Renders the next block into the start of `out` (interleaved stereo; at least
    /// `2 × block_size` samples) and returns the samples written: a full block, a shorter
    /// last block, or nothing at the end.
    pub fn next_block<'a>(&mut self, out: &'a mut [f32]) -> &'a [f32] {
        let frames = usize::try_from(self.remaining())
            .unwrap_or(usize::MAX)
            .min(self.block)
            .min(out.len() / 2);
        let block = &mut out[..2 * frames];
        if frames > 0 {
            self.graph.process(block);
            self.rendered += frames as u64;
        }
        block
    }

    /// Renders everything into one interleaved stereo buffer.
    #[must_use]
    pub fn render_all(mut self) -> Vec<f32> {
        let total = usize::try_from(self.length).unwrap_or(usize::MAX);
        let mut out = Vec::with_capacity(2 * total);
        let mut block = vec![0.0; 2 * self.block];
        loop {
            let samples = self.next_block(&mut block);
            if samples.is_empty() {
                break;
            }
            out.extend_from_slice(samples);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use sonarithm_core::{
        Cents, EngineId, InstrumentRef, Mode, Note, Score, ScoreEvent, ScoreHeader, ScoreTrack,
        Seconds, SpecVersion, TrackId, TrackRole,
    };

    use super::*;
    use crate::plan::PlanConfig;

    fn plan() -> RenderPlan {
        let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 1);
        header.duration = Seconds(0.5);
        let mut score = Score::new(header);
        let mut track = ScoreTrack::new(
            TrackId::new("t"),
            TrackRole::Data,
            EngineId::from_static("numisona"),
            InstrumentRef("mallet".to_owned()),
        );
        track.events = vec![ScoreEvent::Note(Note::new(
            Seconds(0.1),
            Seconds(0.3),
            Cents(0.0),
        ))];
        score.tracks = vec![track];
        RenderPlan::build(&score, &PlanConfig::new(SampleRate::HZ_48000))
            .unwrap()
            .plan
    }

    #[test]
    fn the_render_covers_the_plan_exactly_in_any_block_size() {
        let reference = OfflineRender::new(plan(), DEFAULT_BLOCK).render_all();
        assert_eq!(reference.len(), 2 * 24_000);
        assert!(reference.iter().any(|s| s.abs() > 0.1));
        for block in [1, 100, 1_000, 30_000] {
            assert!(
                OfflineRender::new(plan(), block).render_all() == reference,
                "block {block}"
            );
        }
    }

    /// A data track and a context track, loud enough (`gain`) to engage the limiter.
    fn two_buses(gain: f64) -> RenderPlan {
        let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 1);
        header.duration = Seconds(1.5);
        let mut score = Score::new(header);
        for (id, role, pitch) in [
            ("d", TrackRole::Data, 0.0),
            ("c", TrackRole::Context, 700.0),
        ] {
            let mut track = ScoreTrack::new(
                TrackId::new(id),
                role,
                EngineId::from_static("numisona"),
                InstrumentRef("mallet".to_owned()),
            );
            track.gain = sonarithm_core::Db(gain);
            track.events = (0..5_u32)
                .map(|i| {
                    ScoreEvent::Note(Note::new(
                        Seconds(0.05 + f64::from(i) * 0.2),
                        Seconds(0.3),
                        Cents(pitch + f64::from(i) * 100.0),
                    ))
                })
                .collect();
            score.tracks.push(track);
        }
        RenderPlan::build(&score, &PlanConfig::new(SampleRate::HZ_48000))
            .unwrap()
            .plan
    }

    /// The largest |Σ stems − master| over every sample, summed in f64.
    fn residual(plan: &RenderPlan) -> (f64, u64) {
        let master = OfflineRender::new(plan.clone(), DEFAULT_BLOCK);
        let master_limited = {
            let mut render = OfflineRender::new(plan.clone(), DEFAULT_BLOCK);
            let mut buffer = vec![0.0; 2 * DEFAULT_BLOCK];
            while !render.next_block(&mut buffer).is_empty() {}
            render.limited_frames()
        };
        let master = master.render_all();
        let mut sum = vec![0.0_f64; master.len()];
        for bus in Bus::ALL {
            let stem = OfflineRender::stem(plan.clone(), DEFAULT_BLOCK, bus).render_all();
            assert_eq!(stem.len(), master.len());
            for (total, sample) in sum.iter_mut().zip(&stem) {
                *total += f64::from(*sample);
            }
        }
        let worst = sum
            .iter()
            .zip(&master)
            .map(|(s, m)| (s - f64::from(*m)).abs())
            .fold(0.0, f64::max);
        (worst, master_limited)
    }

    /// C04-T07 (FR-102): the stems of all buses sum to the master, below −120 dBFS.
    #[test]
    fn stems_sum_to_the_master() {
        let (worst, limited) = residual(&two_buses(-18.0));
        assert_eq!(limited, 0);
        assert!(worst < 1e-6, "largest residual {worst}");
    }

    /// The same while the master limiter engages and releases: each stem takes the master's
    /// limiter gain, so the sum still matches.
    #[test]
    fn stems_sum_to_the_master_under_limiting() {
        let (worst, limited) = residual(&two_buses(18.0));
        assert!(limited > 0, "the fixture must engage the limiter");
        assert!(worst < 1e-6, "largest residual {worst}");
    }

    #[test]
    fn a_bus_without_tracks_gives_a_silent_stem_and_stems_ignore_block_size() {
        let plan = two_buses(0.0);
        assert!(
            OfflineRender::stem(plan.clone(), DEFAULT_BLOCK, Bus::Monitor)
                .render_all()
                .iter()
                .all(|s| *s == 0.0)
        );
        let reference = OfflineRender::stem(plan.clone(), DEFAULT_BLOCK, Bus::Data).render_all();
        assert!(reference.iter().any(|s| s.abs() > 0.01));
        for block in [1, 1_000, 30_000] {
            assert!(
                OfflineRender::stem(plan.clone(), block, Bus::Data).render_all() == reference,
                "block {block}"
            );
        }
    }

    #[test]
    fn the_last_block_is_short_and_then_empty() {
        let mut render = OfflineRender::new(plan(), 1_000);
        let mut buffer = vec![0.0; 2_000];
        for _ in 0..24 {
            assert_eq!(render.next_block(&mut buffer).len(), 2_000);
        }
        assert_eq!(render.remaining(), 0);
        assert_eq!(render.next_block(&mut buffer).len(), 0);
    }
}
