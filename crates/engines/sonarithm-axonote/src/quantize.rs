// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The `Quantize` shaper (05 §2, slot 1): in Presentation mode, every pitch of every data
//! track moves to the nearest degree of the spec's scale, and the resolution that costs is
//! reported in cents (RFC-0004 §7, SDR-10).
//!
//! What it touches: the pitch of each `Note` and of each `Glide` breakpoint on tracks with
//! the `Data` role. Context tracks (ticks, the reference tone), earcons, speech and
//! audification keep their pitches: their sound designs are AUDAXIS's and CURVASONA's, and
//! the reference tone marks the data's true extreme (SDR-17). A pitch moves only to a degree
//! inside its track's resolved range (05 §4.2 invariant 3); when the range holds no degree
//! the pitch stays and `SNR-ENG-502` says so. Times, gains, pans, timbres and source rows
//! are never changed.

use sonarithm_core::diagnostic::{Diagnostic, SpecPointer};
use sonarithm_core::engine::{CompileContext, CompileError, Shaper};
use sonarithm_core::score::{PitchRange, Score, ScoreEvent, ScoreTrack, TrackRole};
use sonarithm_core::units::Cents;

use crate::codes;
use crate::guard;
use crate::scales::{Scale, ScaleError};

/// How much pitch resolution quantizing one track cost (RFC-0004 §7).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResolutionLoss {
    /// Pitches moved to a degree (a pitch already on a degree counts, with a 0 shift).
    pub quantized: usize,
    /// Pitches left where they were, because no degree lies in the track's range.
    pub kept: usize,
    /// The largest shift, in cents.
    pub largest: Cents,
    /// The sum of the shifts, in cents.
    total: f64,
}

impl ResolutionLoss {
    /// The mean shift over the quantized pitches, in cents; 0 when none was quantized.
    #[must_use]
    pub fn mean(&self) -> Cents {
        if self.quantized == 0 {
            return Cents(0.0);
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a pitch count stays far below 2^53 (coding-standards §2.2)"
        )]
        let count = self.quantized as f64;
        Cents(self.total / count)
    }

    /// Counts one pitch moved by `shift` cents.
    fn add(&mut self, shift: f64) {
        self.quantized += 1;
        self.total += shift;
        if shift > self.largest.0 {
            self.largest = Cents(shift);
        }
    }
}

/// The `Quantize` shaper, holding the scale the spec's `music.quantize` names, or why it
/// could not be read.
#[derive(Clone, Debug, PartialEq)]
pub struct Quantize {
    scale: Result<Scale, ScaleError>,
}

impl Quantize {
    /// A shaper that quantizes to `scale`.
    #[must_use]
    pub fn new(scale: Scale) -> Self {
        Self { scale: Ok(scale) }
    }

    /// A shaper for a `music.quantize` section that could not be read; shaping reports
    /// `SNR-ENG-503`. A compile never reaches it, because validation refuses such a section
    /// first (`SNR-SPEC-043`, `SNR-SPEC-044`); it guards a host that skips validation.
    #[must_use]
    pub fn unreadable(error: ScaleError) -> Self {
        Self { scale: Err(error) }
    }

    /// The scale, when it could be read.
    #[must_use]
    pub fn scale(&self) -> Option<&Scale> {
        self.scale.as_ref().ok()
    }

    /// Quantizes `track`'s note and glide pitches to `scale`, within the track's range.
    /// Tracks without the `Data` role are left alone (module docs).
    #[must_use]
    pub fn quantize_track(scale: &Scale, track: &mut ScoreTrack) -> ResolutionLoss {
        let mut loss = ResolutionLoss::default();
        if track.role != TrackRole::Data {
            return loss;
        }
        let range = track.pitch_range;
        for event in &mut track.events {
            match event {
                ScoreEvent::Note(note) => snap(scale, &mut note.pitch, range, &mut loss),
                ScoreEvent::Glide(glide) => {
                    for point in &mut glide.curve {
                        snap(scale, &mut point.pitch, range, &mut loss);
                    }
                }
                _ => {}
            }
        }
        loss
    }
}

/// Moves `pitch` to its nearest degree in `range` and counts the shift.
fn snap(scale: &Scale, pitch: &mut Cents, range: Option<PitchRange>, loss: &mut ResolutionLoss) {
    match scale.snap_within(*pitch, range) {
        Some(snapped) => {
            loss.add((snapped.0 - pitch.0).abs());
            *pitch = snapped;
        }
        None => loss.kept += 1,
    }
}

/// The pointer every AXONOTE quantize diagnostic is about.
fn quantize_pointer() -> SpecPointer {
    SpecPointer::root().key("music").key("quantize")
}

impl Shaper for Quantize {
    fn shape(&self, score: &mut Score, cx: &mut CompileContext) -> Result<(), CompileError> {
        // SDR-10: never quantize outside Presentation, whoever calls the shaper.
        guard::check(score.header.mode).map_err(CompileError::Diagnostic)?;
        let scale = match &self.scale {
            Ok(scale) => scale,
            Err(error) => {
                return Err(CompileError::Diagnostic(Box::new(
                    Diagnostic::new(
                        &codes::UNREADABLE_SCALE,
                        format!("`music.quantize` cannot be read: {error}."),
                    )
                    .at(quantize_pointer()),
                )));
            }
        };
        for track in &mut score.tracks {
            let loss = Quantize::quantize_track(scale, track);
            if loss.quantized > 0 {
                cx.report(
                    Diagnostic::new(
                        &codes::RESOLUTION_LOSS,
                        format!(
                            "Track `{}`: {} pitches moved to {}; largest shift {:.1} cents, mean {:.1} cents. This scale moves a pitch up to {:.1} cents, and up to a whole step at the edges of the track's range.",
                            track.id.as_str(),
                            loss.quantized,
                            scale.label(),
                            loss.largest.0,
                            loss.mean().0,
                            scale.max_shift().0,
                        ),
                    )
                    .at(quantize_pointer()),
                );
            }
            if loss.kept > 0 {
                cx.report(
                    Diagnostic::new(
                        &codes::NO_DEGREE_IN_RANGE,
                        format!(
                            "Track `{}`: {} pitches stayed unquantized, because no degree of {} lies in the track's pitch range.",
                            track.id.as_str(),
                            loss.kept,
                            scale.label(),
                        ),
                    )
                    .at(quantize_pointer()),
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
