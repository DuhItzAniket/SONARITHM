// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What carries a data track's information (A11Y-14; issue #500, moved from AUDAXIS's
//! `Spatial` shaper): essential information must survive mono output, NVDA's sound split and
//! high-frequency hearing loss, so it may not be carried only by pan, only by timbre, or by
//! pitches outside the expanded SDR-08 range. The check reads the finished Score, so it
//! covers every encoder.

use sonarithm_core::score::{ScoreEvent, ScoreTrack};
use sonarithm_core::units::Cents;

/// The lowest data pitch that stays inside the expanded SDR-08 range, in Hz.
pub(super) const LOWEST_HZ: f64 = 65.0;

/// The highest data pitch that stays inside the expanded SDR-08 range, in Hz.
pub(super) const HIGHEST_HZ: f64 = 1480.0;

/// Differences below this count as no variation.
const EPSILON: f64 = 1e-9;

/// Which sound properties vary along a data track.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per sound property; the rules read them together"
)]
pub(super) struct Carriers {
    pan: bool,
    pitch: bool,
    timing: bool,
    gain: bool,
    timbre: bool,
    /// The lowest and highest pitch, in Hz.
    hz: Option<(f64, f64)>,
}

/// The range of a set of values seen so far.
#[derive(Clone, Copy, Default)]
struct Span(Option<(f64, f64)>);

impl Span {
    fn add(&mut self, value: f64) {
        if value.is_finite() {
            self.0 = Some(
                self.0
                    .map_or((value, value), |(lo, hi)| (lo.min(value), hi.max(value))),
            );
        }
    }

    fn varies(self) -> bool {
        self.0.is_some_and(|(lo, hi)| hi - lo > EPSILON)
    }
}

impl Carriers {
    /// The carriers of a track's notes and glides.
    pub(super) fn of(track: &ScoreTrack) -> Self {
        let (mut pan, mut pitch, mut duration, mut taps, mut gain, mut brightness) = (
            Span::default(),
            Span::default(),
            Span::default(),
            Span::default(),
            Span::default(),
            Span::default(),
        );
        let mut presets = Vec::new();
        for event in &track.events {
            match event {
                ScoreEvent::Note(note) => {
                    pan.add(note.pan.0);
                    pitch.add(note.pitch.0);
                    duration.add(note.dur.0);
                    taps.add(f64::from(note.taps));
                    gain.add(note.gain.0);
                    brightness.add(note.timbre.brightness);
                    if !presets.contains(&note.timbre.preset) {
                        presets.push(note.timbre.preset.clone());
                    }
                }
                ScoreEvent::Glide(glide) => {
                    for point in &glide.curve {
                        pan.add(point.pan.0);
                        pitch.add(point.pitch.0);
                        gain.add(point.gain.0);
                        brightness.add(point.brightness);
                    }
                }
                _ => {}
            }
        }
        Self {
            pan: pan.varies(),
            pitch: pitch.varies(),
            timing: duration.varies() || taps.varies(),
            gain: gain.varies(),
            timbre: presets.len() > 1 || brightness.varies(),
            hz: pitch
                .0
                .map(|(lo, hi)| (Cents(lo).to_hz().0, Cents(hi).to_hz().0)),
        }
    }

    /// Whether something that survives mono and one ear varies: pitch, timing or level.
    fn survives_mono(self) -> bool {
        self.pitch || self.timing || self.gain
    }

    /// Only the stereo position varies.
    pub(super) fn pan_alone(self) -> bool {
        self.pan && !self.survives_mono()
    }

    /// Only the timbre varies.
    pub(super) fn timbre_alone(self) -> bool {
        self.timbre && !self.survives_mono()
    }

    /// The lowest and highest pitch, when they leave the expanded SDR-08 range. Only a pitch
    /// that varies carries data; a constant one out there is no information lost.
    pub(super) fn beyond_range(self) -> Option<(f64, f64)> {
        self.hz
            .filter(|_| self.pitch)
            .filter(|&(low, high)| low < LOWEST_HZ - EPSILON || high > HIGHEST_HZ + EPSILON)
    }
}
