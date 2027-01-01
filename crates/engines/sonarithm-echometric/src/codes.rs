// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! ECHOMETRIC's diagnostic codes, in its block of the shared `SNR-ENG` area:
//! `SNR-ENG-600` to `SNR-ENG-699` (coding-standards §4.2).
//!
//! 600–619 study protocols, 620–639 study logs. The perceptual lint (C05) uses its own
//! area, `SNR-LINT`. A released code is never reused (coding-standards §4.2).

use sonarithm_core::codes::{Area, CodeInfo, CodeStatus, CodeTable, validate};
use sonarithm_core::diagnostic::Severity;

macro_rules! code {
    (
        $(#[$doc:meta])* $name:ident, $code:literal, $severity:ident,
        $summary:literal, $help:literal, [$($rule:literal),*]
    ) => {
        $(#[$doc])*
        pub const $name: CodeInfo = CodeInfo {
            code: $code,
            severity: Severity::$severity,
            summary: $summary,
            help: $help,
            rules: &[$($rule),*],
            status: CodeStatus::Active,
        };
    };
}

code!(
    /// The protocol file is not TOML, or its tables do not have the protocol's shape.
    PROTOCOL_PARSE, "SNR-ENG-600", Error,
    "The study protocol cannot be read",
    "Check the TOML syntax and the field names against the `sonarithm-study/0` format; the message names the line.",
    []
);

code!(
    /// The protocol declares another format.
    PROTOCOL_FORMAT, "SNR-ENG-601", Error,
    "Unknown study protocol format",
    "Set `format = \"sonarithm-study/0\"`.",
    []
);

code!(
    /// An experiment, condition or block ID is malformed or repeated.
    PROTOCOL_ID, "SNR-ENG-602", Error,
    "Invalid or repeated ID in the study protocol",
    "Use 1 to 32 letters, digits and hyphens, unique within their kind.",
    []
);

code!(
    /// A condition's spec path is absolute or leaves the protocol's folder.
    PROTOCOL_PATH, "SNR-ENG-603", Error,
    "Spec path outside the protocol folder",
    "Give spec paths relative to the protocol file, without `..`, so logs never record user paths (ADR-0012).",
    []
);

code!(
    /// The protocol has no conditions, no blocks, an empty block or too many trials.
    PROTOCOL_EMPTY, "SNR-ENG-604", Error,
    "The study protocol has no runnable trials, or too many",
    "Add conditions and blocks with `repeats` of at least 1, and keep a protocol at or under 2000 trials.",
    []
);

code!(
    /// A block names a condition that is not defined.
    PROTOCOL_REFERENCE, "SNR-ENG-605", Error,
    "Unknown condition in a block",
    "Define the condition in a `[[conditions]]` table or remove it from the block.",
    []
);

code!(
    /// A block's stimulus parameters are invalid, or its ground truth cannot score the task.
    PROTOCOL_STIMULUS, "SNR-ENG-606", Error,
    "The block's stimulus cannot be generated or scored",
    "Fix the generator parameters, or pick a generator whose ground truth answers the task (point estimation: GEN-001 or GEN-002; trend: GEN-001; count: GEN-003; choice: GEN-004).",
    ["SDR-40"]
);

code!(
    /// The response format does not fit the task.
    PROTOCOL_RESPONSE, "SNR-ENG-607", Error,
    "The response does not fit the task",
    "Point estimation and counting take a number range; trend identification takes three choices (increased, decreased, stayed the same); choice tasks take one option per answer.",
    ["SDR-40"]
);

code!(
    /// The log cannot be read as a `sonarithm-study-log/0` log.
    LOG_UNREADABLE, "SNR-ENG-620", Error,
    "The study log cannot be read",
    "Resume from the log file the session wrote; the message names the first bad line.",
    []
);

code!(
    /// The log belongs to another session or to another version of the protocol.
    LOG_MISMATCH, "SNR-ENG-621", Error,
    "The study log does not match the protocol or the session",
    "Resume with the protocol file and session ID the log was started with; start a new session for a changed protocol.",
    []
);

code!(
    /// A field the spec's tracks play is not in the data, or holds no numbers, so a detector
    /// did not analyze it (C05-T01).
    FIELD_NOT_ANALYZED, "SNR-ENG-640", Info,
    "A played field was not analyzed",
    "Detectors read numeric fields; map a numeric field to the track's pitch, or leave the detector out of `analysis.detect`.",
    ["A11Y-23"]
);

/// Every code ECHOMETRIC emits, in ascending order.
pub const CODES: CodeTable = CodeTable {
    area: Area::Eng,
    owner: "sonarithm-echometric",
    codes: &[
        PROTOCOL_PARSE,
        PROTOCOL_FORMAT,
        PROTOCOL_ID,
        PROTOCOL_PATH,
        PROTOCOL_EMPTY,
        PROTOCOL_REFERENCE,
        PROTOCOL_STIMULUS,
        PROTOCOL_RESPONSE,
        LOG_UNREADABLE,
        LOG_MISMATCH,
        FIELD_NOT_ANALYZED,
    ],
};

const _: () = assert!(validate(&CODES).is_ok());

// The perceptual lint's codes (C05-T07, ADR-0032): ECHOMETRIC's own area, `SNR-LINT`.

code!(
    /// Discrete tones come faster than about 8 per second (was `SNR-ENG-049`).
    LINT_PACE, "SNR-LINT-001", Warning,
    "Tones faster than 8 per second",
    "Slow the pace to 2-4 points per second for overviews, or use a glide.",
    ["SDR-19", "SDR-20"]
);

code!(
    /// The pitch field reverses direction more often than the studied stimuli did (was
    /// `SNR-ENG-012`).
    LINT_VOLATILE, "SNR-LINT-002", Info,
    "Volatile series",
    "Smooth the field with a `smooth` transform, or slow the pace, if the listener needs the trend.",
    ["SDR-21"]
);

code!(
    /// Loudness carries data (was `SNR-ENG-051`).
    LINT_LOUDNESS, "SNR-LINT-003", Warning,
    "Loudness carries data",
    "Map the field to pitch, duration or taps instead; keep loudness constant.",
    ["SDR-23"]
);

code!(
    /// Pan is the only carrier of a field (was `SNR-ENG-052`), or the only thing that varies
    /// along a track (was `SNR-ENG-100`).
    LINT_PAN_ONLY, "SNR-LINT-004", Warning,
    "Pan is the only carrier",
    "Map the field to another channel as well.",
    ["A11Y-14"]
);

code!(
    /// Pan repeats the pitch field in Analysis mode (was `SNR-ENG-053`).
    LINT_PAN_REPEATS_PITCH, "SNR-LINT-005", Warning,
    "Pan repeats the pitch field",
    "Map pan to another field or to a constant in Analysis mode.",
    ["SDR-27"]
);

code!(
    /// More categories than timbres (was `SNR-ENG-054`).
    LINT_TIMBRES_REPEAT, "SNR-LINT-006", Warning,
    "Timbres repeat",
    "Split the track by category, or announce the categories.",
    ["SDR-25", "A11Y-14"]
);

code!(
    /// A lint rule is off, or suppressed for the spec or a track (RFC-0004 §4).
    LINT_RULE_QUIET, "SNR-LINT-007", Info,
    "A lint rule is off or suppressed",
    "This is a record of the spec's `lint` settings; remove the level or the suppression to hear the rule again.",
    []
);

code!(
    /// More data series play at once than a listener is expected to follow (SDR-26, INFER).
    LINT_STREAMS, "SNR-LINT-008", Info,
    "Many series at once (experimental)",
    "Play the tracks one after the other, or take some out. The rule is an inference (INFER) and runs only when the spec asks for it.",
    ["SDR-26"]
);

code!(
    /// Two data tracks sound within about one critical band of each other (SDR-28, INFER).
    LINT_SPACING, "SNR-LINT-009", Info,
    "Tones close together (experimental)",
    "Give the tracks separate pitch ranges, or play them one after the other. The rule is an inference (INFER) and runs only when the spec asks for it.",
    ["SDR-28"]
);

code!(
    /// The Score plays longer than 45 minutes (SDR-39, INFER).
    LINT_SESSION, "SNR-LINT-010", Info,
    "Long session (experimental)",
    "Consider playing the Score in parts. The 45 minutes are the project's own proposal, not a measured limit; the rule is an inference (INFER) and runs only when the spec asks for it.",
    ["SDR-39"]
);

code!(
    /// Only the timbre varies along a data track (was `SNR-ENG-101`).
    LINT_TIMBRE_ONLY, "SNR-LINT-011", Warning,
    "Only timbre varies",
    "Map the field to pitch, duration or taps as well, or announce the categories.",
    ["A11Y-14", "SDR-25"]
);

code!(
    /// A data track plays pitches outside the expanded SDR-08 range (was `SNR-ENG-102`).
    LINT_PITCH_EXTREME, "SNR-LINT-012", Warning,
    "Pitches outside the expanded range",
    "Keep data pitches within 65 to 1480 Hz (SDR-08), so they survive high-frequency hearing loss and small speakers.",
    ["A11Y-14", "SDR-08"]
);

code!(
    /// The spec asks for a static reference tone (was `SNR-ENG-104`).
    LINT_STATIC_REFERENCE, "SNR-LINT-013", Warning,
    "Static reference tone",
    "Use the default dynamic-extreme reference (`context.reference.kind: dynamic-extreme`); a static reference did not help listeners (SDR-17).",
    ["SDR-17"]
);

/// The perceptual lint's codes, in ascending order.
pub const LINT_CODES: CodeTable = CodeTable {
    area: Area::Lint,
    owner: "sonarithm-echometric",
    codes: &[
        LINT_PACE,
        LINT_VOLATILE,
        LINT_LOUDNESS,
        LINT_PAN_ONLY,
        LINT_PAN_REPEATS_PITCH,
        LINT_TIMBRES_REPEAT,
        LINT_RULE_QUIET,
        LINT_STREAMS,
        LINT_SPACING,
        LINT_SESSION,
        LINT_TIMBRE_ONLY,
        LINT_PITCH_EXTREME,
        LINT_STATIC_REFERENCE,
    ],
};

const _: () = assert!(validate(&LINT_CODES).is_ok());
