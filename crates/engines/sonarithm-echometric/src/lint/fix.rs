// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Findings that one edit of the spec settles (C05-T11).
//!
//! A fix exists only where the rule itself names the value, and setting or removing one key
//! gives it. Every other finding needs a decision about the data, such as which field to play
//! elsewhere, so it keeps its advice in words.
//!
//! | Finding | Edit |
//! |---|---|
//! | `SNR-LINT-013`, a static reference tone (SDR-17) | the dynamic extreme in its place |
//! | `SNR-LINT-012`, pitches outside the expanded range (SDR-08) | the pitch range removed |
//! | `SNR-LINT-005`, pan repeats pitch (SDR-27) | the pan channel removed |
//! | `SNR-LINT-001`, tones too fast (SDR-19) | the pace removed |
//!
//! **What holds after a key is removed is the host's to say.** The compiler's default does
//! for `sonarithm lint`; in the desktop app a listener's profile may fill the key first
//! (ADR-0020), and this engine knows nothing of profiles. A host therefore compiles the
//! edited spec before it offers the fix, and offers it only if the finding is gone.
//!
//! A patch starts with `test` operations, so a spec that changed there in the meantime
//! refuses it.

use serde_json::{Value, json};
use sonarithm_core::codes::CodeInfo;
use sonarithm_core::diagnostic::{Diagnostic, SpecPointer};

use crate::codes;

/// What a fix changes, with what is lost.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Change {
    /// The static reference tone becomes the dynamic extreme (SDR-17).
    DynamicReference {
        /// The value the static tone was at.
        value: f64,
    },
    /// The pitch range the spec sets for a track goes (SDR-08).
    PitchRange {
        /// The track.
        track: String,
    },
    /// The pan of a track goes (SDR-27).
    Pan {
        /// The track.
        track: String,
    },
    /// The pace the spec sets goes (SDR-19).
    Pace,
}

/// One edit that settles a finding.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Fix {
    /// What it changes.
    pub change: Change,
    /// The key it sets or removes.
    pub at: SpecPointer,
    /// The edit, as a JSON Patch (RFC 6902) on the spec as written.
    pub patch: Value,
}

/// The fix of `finding` in `spec`, the spec as written. `None` for a finding of another
/// rule, and when the spec does not set the key, because there is then nothing to remove.
#[must_use]
pub fn fix(spec: &Value, finding: &Diagnostic) -> Option<Fix> {
    let is = |code: &CodeInfo| finding.code.as_str() == code.code;
    let at = finding.location.as_ref()?;
    if is(&codes::LINT_STATIC_REFERENCE) {
        let kind = spec.pointer(at.as_str())?;
        return Some(Fix {
            change: Change::DynamicReference {
                value: spec.pointer("/context/reference/value")?.as_f64()?,
            },
            at: at.clone(),
            patch: json!([
                { "op": "test", "path": at.as_str(), "value": kind },
                { "op": "replace", "path": at.as_str(), "value": "dynamic-extreme" },
            ]),
        });
    }
    if is(&codes::LINT_PACE) {
        return Some(Fix {
            change: Change::Pace,
            at: at.clone(),
            patch: removal(spec, at, None)?,
        });
    }
    // The finding is at the track, or at a channel of it: `/tracks/0/channels/pan`.
    let index: usize = at.as_str().split('/').nth(2)?.parse().ok()?;
    let track_at = SpecPointer::root().key("tracks").index(index);
    let track = spec
        .pointer(track_at.key("id").as_str())?
        .as_str()?
        .to_owned();
    let channels = track_at.key("channels");
    let (at, change) = if is(&codes::LINT_PITCH_EXTREME) {
        (
            channels.key("pitch").key("range"),
            Change::PitchRange {
                track: track.clone(),
            },
        )
    } else if is(&codes::LINT_PAN_REPEATS_PITCH) {
        (
            channels.key("pan"),
            Change::Pan {
                track: track.clone(),
            },
        )
    } else {
        return None;
    };
    let patch = removal(spec, &at, Some((&track_at.key("id"), &track)))?;
    Some(Fix { change, at, patch })
}

/// The removal of the key at `at`, if the spec has it. `track` is where a track's ID is and
/// what it is: another track may have come to stand at that place since.
fn removal(spec: &Value, at: &SpecPointer, track: Option<(&SpecPointer, &str)>) -> Option<Value> {
    let value = spec.pointer(at.as_str())?;
    let mut patch = Vec::new();
    if let Some((id_at, id)) = track {
        patch.push(json!({ "op": "test", "path": id_at.as_str(), "value": id }));
    }
    patch.push(json!({ "op": "test", "path": at.as_str(), "value": value }));
    patch.push(json!({ "op": "remove", "path": at.as_str() }));
    Some(Value::Array(patch))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> Value {
        json!({
            "substrate": { "time": { "field": "t", "pace": { "pointsPerSecond": 12 } } },
            "context": { "reference": { "kind": "static-value", "value": 5.5 } },
            "tracks": [
                { "id": "plain", "channels": { "pitch": { "field": "y" } } },
                { "id": "wide", "channels": {
                    "pitch": { "field": "y", "range": { "hz": [40, 3000] } },
                    "pan": { "field": "y" }
                } }
            ]
        })
    }

    fn at(code: &CodeInfo, pointer: SpecPointer) -> Diagnostic {
        Diagnostic::new(code, "").at(pointer)
    }

    fn track(index: usize) -> SpecPointer {
        SpecPointer::root().key("tracks").index(index)
    }

    #[test]
    fn sdr_17_the_dynamic_extreme_takes_the_place_of_a_static_reference() {
        let kind = SpecPointer::root()
            .key("context")
            .key("reference")
            .key("kind");
        let fix = fix(&spec(), &at(&codes::LINT_STATIC_REFERENCE, kind)).unwrap();
        assert_eq!(fix.change, Change::DynamicReference { value: 5.5 });
        assert_eq!(
            fix.patch,
            json!([
                { "op": "test", "path": "/context/reference/kind", "value": "static-value" },
                { "op": "replace", "path": "/context/reference/kind", "value": "dynamic-extreme" },
            ])
        );
    }

    #[test]
    fn sdr_08_a_track_loses_its_own_range_and_no_other() {
        let fixed = fix(&spec(), &at(&codes::LINT_PITCH_EXTREME, track(1))).unwrap();
        assert_eq!(
            fixed.change,
            Change::PitchRange {
                track: "wide".to_owned()
            }
        );
        assert_eq!(
            fixed.patch,
            json!([
                { "op": "test", "path": "/tracks/1/id", "value": "wide" },
                { "op": "test", "path": "/tracks/1/channels/pitch/range",
                  "value": { "hz": [40, 3000] } },
                { "op": "remove", "path": "/tracks/1/channels/pitch/range" },
            ])
        );
        // The first track sets no range, so there is nothing to remove from it.
        assert_eq!(
            fix(&spec(), &at(&codes::LINT_PITCH_EXTREME, track(0))),
            None
        );
    }

    #[test]
    fn sdr_27_the_pan_that_repeats_the_pitch_goes() {
        let pan = track(1).key("channels").key("pan");
        let fix = fix(&spec(), &at(&codes::LINT_PAN_REPEATS_PITCH, pan)).unwrap();
        assert_eq!(fix.at.as_str(), "/tracks/1/channels/pan");
        assert_eq!(fix.patch[2]["op"], "remove");
        assert_eq!(fix.patch[2]["path"], "/tracks/1/channels/pan");
    }

    #[test]
    fn sdr_19_a_pace_the_spec_does_not_set_has_no_fix() {
        let pace = || {
            at(
                &codes::LINT_PACE,
                SpecPointer::root().key("substrate").key("time").key("pace"),
            )
        };
        assert_eq!(fix(&spec(), &pace()).unwrap().change, Change::Pace);
        let mut without = spec();
        without["substrate"]["time"] = json!({ "field": "t" });
        assert_eq!(fix(&without, &pace()), None);
    }

    /// The other findings need a decision about the data.
    #[test]
    fn only_four_findings_have_a_fix() {
        let with_fix: Vec<&str> = codes::LINT_CODES
            .codes
            .iter()
            .filter(|code| {
                [
                    "/substrate/time/pace",
                    "/context/reference/kind",
                    "/tracks/1/channels/pan",
                ]
                .into_iter()
                .any(|pointer| {
                    let pointer = pointer
                        .split('/')
                        .skip(1)
                        .fold(SpecPointer::root(), |at, key| at.key(key));
                    fix(&spec(), &at(code, pointer)).is_some()
                })
            })
            .map(|code| code.code)
            .collect();
        assert_eq!(
            with_fix,
            [
                "SNR-LINT-001",
                "SNR-LINT-005",
                "SNR-LINT-012",
                "SNR-LINT-013"
            ]
        );
    }
}
