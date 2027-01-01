// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Scales and tunings (07 AXONOTE `scales`, RFC-0004 §7), and snapping a pitch to the
//! nearest scale degree.
//!
//! A [`Scale`] is a tonic plus its degrees in cents above the tonic, repeating every
//! octave. Named scales take their degrees from the spec crate's mode table
//! ([`sonarithm_spec::v02::MODES`]) and a tuning: `12-TET` (100 cents a semitone, A4 =
//! 440 Hz, as the Score IR's cents) or custom cents for the twelve pitch classes. A custom
//! scale carries its own cents. The tonic sits where 12-TET puts it relative to A4 in every
//! tuning, so a tuning only moves the other degrees.
//!
//! `just` is reserved (RFC-0004 Q13): it ships only with a cited 5-limit ratio table, which
//! C04-T02 did not find (TODO(verify)), so it is refused as the spec crate refuses it.
//!
//! Snapping moves a pitch to the degree nearest in cents; an exact tie goes to the lower
//! degree (RFC-0004 §7), so the result is deterministic. Degrees are numbered by a global
//! index (octave × degrees per octave + degree), and every pitch is computed from its index
//! with the same additions, so equal inputs give bit-equal outputs on every platform
//! (ADR-0013).

use std::fmt;

use serde_json::Value;
use sonarithm_core::score::PitchRange;
use sonarithm_core::units::Cents;
use sonarithm_spec::v02::{parse_scale_name, tonic_class, valid_cents};

/// Cents per octave.
const OCTAVE: f64 = 1200.0;

/// Cents per 12-TET semitone.
const SEMITONE: f64 = 100.0;

/// Pitch class of A, the Score IR's reference (A4 = 0 cents).
const A_CLASS: u8 = 9;

/// Why a `music.quantize` section cannot be read. Validation reports these first, in every
/// spec version (`SNR-SPEC-043`, `SNR-SPEC-044`); the shaper's `SNR-ENG-503` is a backstop.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScaleError {
    /// The scale is not a known `"<tonic> <mode>"` name or a valid custom scale.
    UnknownScale,
    /// The tuning is not `12-TET` or twelve custom cents; `just` is reserved.
    InvalidTuning,
    /// A custom scale carries its own cents and takes no tuning.
    TuningOnCustomScale,
}

impl fmt::Display for ScaleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnknownScale => {
                "the scale is neither a name such as \"D minor pentatonic\" nor a custom scale with a tonic and rising cents below 1200"
            }
            Self::InvalidTuning => {
                "the tuning is neither \"12-TET\" nor twelve rising cents from 0 below 1200 (`just` is reserved, RFC-0004 Q13)"
            }
            Self::TuningOnCustomScale => "a custom scale carries its own cents and takes no tuning",
        })
    }
}

impl std::error::Error for ScaleError {}

/// What snapping to a scale costs inside one pitch range (SDR-10, C04-T09), worked out from
/// the scale and the range alone, so it can be told before the scale is chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ScaleCost {
    /// How many different pitches are left.
    pub pitches: usize,
    /// The largest shift of a pitch in the range. At the range's ends it can be more than
    /// [`Scale::max_shift`], because a pitch never leaves its range.
    pub largest_shift: Cents,
    /// The widest stretch of the range whose pitches all become the same one.
    pub widest: Cents,
}

/// A scale: a tonic and its degrees in cents above it, repeating every octave.
#[derive(Clone, Debug, PartialEq)]
pub struct Scale {
    /// What the spec called it, for messages: `D minor pentatonic`, or `custom scale on D`.
    label: String,
    /// The tonic in the octave above C4 … B4, in cents relative to A4.
    tonic: f64,
    /// Degrees in cents above the tonic: the first 0, strictly increasing, all below 1200.
    degrees: Vec<f64>,
}

impl Scale {
    /// Reads `music.quantize`'s `scale` and optional `tuning` (RFC-0004 §7).
    ///
    /// # Errors
    ///
    /// A [`ScaleError`] when either does not fit RFC-0004 §7.
    pub fn from_spec(scale: &Value, tuning: Option<&Value>) -> Result<Self, ScaleError> {
        match scale {
            Value::String(name) => {
                let parsed = parse_scale_name(name).ok_or(ScaleError::UnknownScale)?;
                let classes = tuning_cents(tuning)?;
                let degrees = parsed
                    .degrees
                    .iter()
                    .map(|&semitones| classes[usize::from(semitones)])
                    .collect();
                Ok(Self::new(name.clone(), parsed.tonic, degrees))
            }
            Value::Object(fields) => {
                if tuning.is_some() {
                    return Err(ScaleError::TuningOnCustomScale);
                }
                let tonic_name = fields
                    .get("tonic")
                    .and_then(Value::as_str)
                    .ok_or(ScaleError::UnknownScale)?;
                let tonic = tonic_class(tonic_name).ok_or(ScaleError::UnknownScale)?;
                let cents = fields
                    .get("cents")
                    .and_then(Value::as_array)
                    .ok_or(ScaleError::UnknownScale)?
                    .iter()
                    .map(Value::as_f64)
                    .collect::<Option<Vec<f64>>>()
                    .ok_or(ScaleError::UnknownScale)?;
                if fields.len() != 2 || !valid_cents(&cents) {
                    return Err(ScaleError::UnknownScale);
                }
                Ok(Self::new(
                    format!("custom scale on {tonic_name}"),
                    tonic,
                    cents,
                ))
            }
            _ => Err(ScaleError::UnknownScale),
        }
    }

    /// A scale on the tonic of pitch class `tonic` (0 = C) with `degrees` in cents above
    /// it. The caller checks the degrees (`valid_cents`).
    fn new(label: String, tonic: u8, degrees: Vec<f64>) -> Self {
        Self {
            label,
            tonic: f64::from(i16::from(tonic) - i16::from(A_CLASS)) * SEMITONE,
            degrees,
        }
    }

    /// What the spec called the scale, for messages.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The degrees in cents above the tonic.
    #[must_use]
    pub fn degrees(&self) -> &[f64] {
        &self.degrees
    }

    /// The largest shift snapping can cause: half the widest step, the octave's wrap
    /// included. This is the resolution trade-off the desktop shows in text (SDR-10,
    /// C04-T09).
    #[must_use]
    pub fn max_shift(&self) -> Cents {
        let mut widest = 0.0_f64;
        for (index, degree) in self.degrees.iter().enumerate() {
            let next = self.degrees.get(index + 1).copied().unwrap_or(OCTAVE);
            widest = widest.max(next - degree);
        }
        Cents(widest / 2.0)
    }

    /// The pitch nearest `pitch` on the scale; an exact tie goes to the lower degree.
    #[must_use]
    pub fn snap(&self, pitch: Cents) -> Cents {
        Cents(self.pitch_of(self.nearest_index(pitch.0)))
    }

    /// The scale pitch nearest `pitch` inside `range` (bounds included), or `None` when no
    /// degree lies in the range. A pitch keeps to its track's range (05 §4.2 invariant 3).
    #[must_use]
    pub fn snap_within(&self, pitch: Cents, range: Option<PitchRange>) -> Option<Cents> {
        let Some(range) = range else {
            return Some(self.snap(pitch));
        };
        let mut index = self.nearest_index(pitch.0);
        let snapped = self.pitch_of(index);
        if snapped > range.high.0 {
            index -= 1;
        } else if snapped < range.low.0 {
            index += 1;
        }
        let candidate = Cents(self.pitch_of(index));
        range.contains(candidate).then_some(candidate)
    }

    /// What snapping within `range` costs, or `None` when no degree lies in it: every pitch
    /// then stays where it was (`SNR-ENG-502`).
    #[must_use]
    pub fn cost_within(&self, range: PitchRange) -> Option<ScaleCost> {
        let (low, high) = (range.low.0, range.high.0);
        if !(low.is_finite() && high.is_finite() && low <= high) {
            return None;
        }
        let mut index = self.nearest_index(low);
        let mut degree = self.pitch_of(index);
        if degree < low {
            index += 1;
            degree = self.pitch_of(index);
        }
        if degree > high {
            return None;
        }
        let mut cost = ScaleCost {
            pitches: 1,
            largest_shift: Cents(degree - low),
            widest: Cents(0.0),
        };
        // Where the pitches that become `degree` begin.
        let mut from = low;
        loop {
            index += 1;
            let next = self.pitch_of(index);
            if next > high {
                break;
            }
            let half = (next - degree) / 2.0;
            cost.pitches += 1;
            cost.largest_shift = Cents(cost.largest_shift.0.max(half));
            cost.widest = Cents(cost.widest.0.max(degree + half - from));
            from = degree + half;
            degree = next;
        }
        cost.largest_shift = Cents(cost.largest_shift.0.max(high - degree));
        cost.widest = Cents(cost.widest.0.max(high - from));
        Some(cost)
    }

    /// The index of the degree nearest `pitch`. Candidates are the degrees of the octave
    /// `pitch` lies in, plus the last degree below it and the tonic above it, in rising
    /// order; a later candidate wins only when strictly nearer, so a tie keeps the lower.
    fn nearest_index(&self, pitch: f64) -> i64 {
        let count = self.count();
        let octave = octave_of(pitch - self.tonic);
        let first = octave.saturating_mul(count).saturating_sub(1);
        let last = octave.saturating_mul(count).saturating_add(count);
        let mut best = first;
        let mut best_distance = (self.pitch_of(first) - pitch).abs();
        let mut index = first;
        while index < last {
            index += 1;
            let distance = (self.pitch_of(index) - pitch).abs();
            if distance < best_distance {
                best = index;
                best_distance = distance;
            }
        }
        best
    }

    /// The pitch of the degree with global index `index`, in cents relative to A4.
    fn pitch_of(&self, index: i64) -> f64 {
        let count = self.count();
        let octave = index.div_euclid(count);
        let degree = usize::try_from(index.rem_euclid(count)).unwrap_or(0);
        #[expect(
            clippy::cast_precision_loss,
            reason = "an octave number from a finite pitch is far below 2^53 (coding-standards §2.2)"
        )]
        let octave = octave as f64;
        self.tonic + octave * OCTAVE + self.degrees.get(degree).copied().unwrap_or(0.0)
    }

    /// Degrees per octave; at least 1 (`valid_cents` requires a 0).
    fn count(&self) -> i64 {
        i64::try_from(self.degrees.len()).unwrap_or(1).max(1)
    }
}

/// The octave number of `cents` above the tonic: `floor(cents / 1200)`, saturating for
/// pitches no data produces.
fn octave_of(cents: f64) -> i64 {
    let octave = (cents / OCTAVE).floor();
    if octave.is_nan() {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a float-to-int cast saturates; an octave beyond i64 is no pitch any data makes"
    )]
    let octave = octave as i64;
    octave
}

/// The cents of the twelve pitch classes above the tonic under `tuning`.
fn tuning_cents(tuning: Option<&Value>) -> Result<[f64; 12], ScaleError> {
    match tuning {
        None => Ok(equal_temperament()),
        Some(Value::String(name)) if name == "12-TET" => Ok(equal_temperament()),
        Some(Value::Object(fields)) if fields.len() == 1 => {
            let cents = fields
                .get("cents")
                .and_then(Value::as_array)
                .ok_or(ScaleError::InvalidTuning)?
                .iter()
                .map(Value::as_f64)
                .collect::<Option<Vec<f64>>>()
                .ok_or(ScaleError::InvalidTuning)?;
            if !valid_cents(&cents) {
                return Err(ScaleError::InvalidTuning);
            }
            <[f64; 12]>::try_from(cents).map_err(|_| ScaleError::InvalidTuning)
        }
        Some(_) => Err(ScaleError::InvalidTuning),
    }
}

/// 12-TET: pitch class `k` is `100 k` cents above the tonic.
fn equal_temperament() -> [f64; 12] {
    let mut cents = [0.0; 12];
    for (class, slot) in (0_u8..).zip(cents.iter_mut()) {
        *slot = f64::from(class) * SEMITONE;
    }
    cents
}

#[cfg(test)]
mod tests;
