// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! AXONOTE's diagnostic codes, in its block of the shared `SNR-ENG` area:
//! `SNR-ENG-500` to `SNR-ENG-599` (coding-standards §4.2).
//!
//! 500–519 quantization; 520–539 instruments; 540–559 MIDI; 560–579 OSC; 580–599
//! reserved. A released code is never reused.

use sonarithm_core::codes::{Area, CodeInfo, CodeStatus, CodeTable, validate};
use sonarithm_core::diagnostic::Severity;

/// The Quantize shaper was asked to run outside Presentation mode (SDR-10). Validation
/// already refuses `music` there (`SNR-SPEC-040`); this is the engine's own guard.
pub const QUANTIZE_OUTSIDE_PRESENTATION: CodeInfo = CodeInfo {
    code: "SNR-ENG-500",
    severity: Severity::Error,
    summary: "Quantization refused outside Presentation mode",
    help: "Analysis and Monitoring modes keep pitch continuous, so every difference in the \
           data stays audible (SDR-10). Set `\"mode\": \"presentation\"` to quantize, or \
           remove `music.quantize`.",
    rules: &["SDR-10"],
    status: CodeStatus::Active,
};

/// How much pitch resolution quantization cost one track (RFC-0004 §7).
pub const RESOLUTION_LOSS: CodeInfo = CodeInfo {
    code: "SNR-ENG-501",
    severity: Severity::Info,
    summary: "Pitch quantized to a scale",
    help: "Quantizing moves each pitch to the nearest scale degree, so values closer than a \
           scale step can sound the same. The message gives the largest and mean shift in \
           cents; use Analysis mode to hear the data unquantized (SDR-10).",
    rules: &["SDR-10"],
    status: CodeStatus::Active,
};

/// Some pitches stayed unquantized because no scale degree lies in the track's range.
pub const NO_DEGREE_IN_RANGE: CodeInfo = CodeInfo {
    code: "SNR-ENG-502",
    severity: Severity::Warning,
    summary: "No scale degree in the track's pitch range",
    help: "A pitch moves only to a degree inside its track's range, so the pitch stays where \
           the data put it. Widen the track's pitch range, or choose a scale with smaller \
           steps.",
    rules: &["SDR-10"],
    status: CodeStatus::Active,
};

/// `music.quantize` does not fit RFC-0004 §7's vocabulary. Validation refuses such a spec
/// first, in every spec version (`SNR-SPEC-043`, `SNR-SPEC-044`); this is the shaper's
/// backstop for a host that runs it without validation.
pub const UNREADABLE_SCALE: CodeInfo = CodeInfo {
    code: "SNR-ENG-503",
    severity: Severity::Error,
    summary: "The scale or tuning cannot be read",
    help: "Write the scale as a tonic and a mode, such as \"D minor pentatonic\", or as \
           `{ \"tonic\": \"D\", \"cents\": [0, 150, ...] }`; the tuning is \"12-TET\" or \
           twelve cents. Validating the spec points at the exact problem.",
    rules: &[],
    status: CodeStatus::Active,
};

/// Every code AXONOTE emits.
pub const CODES: CodeTable = CodeTable {
    area: Area::Eng,
    owner: "sonarithm-axonote",
    codes: &[
        QUANTIZE_OUTSIDE_PRESENTATION,
        RESOLUTION_LOSS,
        NO_DEGREE_IN_RANGE,
        UNREADABLE_SCALE,
    ],
};

const _: () = assert!(validate(&CODES).is_ok(), "invalid AXONOTE code table");
