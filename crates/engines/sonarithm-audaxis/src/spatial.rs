// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Spatial placement (07 AUDAXIS, `spatial`; 06 §3): the `Spatial` shaper.
//!
//! In stereo, the default spatial mode, the render engine places every voice with a
//! constant-power panner, so a position never changes a voice's power. The shaper keeps
//! every position finite and within [−1, 1]. The never-alone guard (A11Y-14), which ran here
//! until issue #500, is part of ECHOMETRIC's lint pass (ADR-0032). Binaural and multichannel
//! placement arrive in D03 (SDR-30).

use sonarithm_core::engine::{CompileContext, CompileError, Shaper};
use sonarithm_core::score::{Score, ScoreEvent, ScoreTrack};
use sonarithm_core::units::Pan;

/// The `Spatial` shaper AUDAXIS registers.
pub struct Spatial;

impl Shaper for Spatial {
    fn shape(&self, score: &mut Score, cx: &mut CompileContext) -> Result<(), CompileError> {
        for track in &mut score.tracks {
            place(track);
        }
        cx.check_cancelled()
    }
}

/// Keeps every position of a track finite and within [−1, 1].
fn place(track: &mut ScoreTrack) {
    track.pan = Pan::clamped(track.pan.0);
    for event in &mut track.events {
        match event {
            ScoreEvent::Note(note) => note.pan = Pan::clamped(note.pan.0),
            ScoreEvent::Glide(glide) => {
                for point in &mut glide.curve {
                    point.pan = Pan::clamped(point.pan.0);
                }
            }
            _ => {}
        }
    }
}
