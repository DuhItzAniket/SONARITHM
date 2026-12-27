// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! CURVASONA's diagnostic codes, in its block of the shared `SNR-ENG` area:
//! `SNR-ENG-400` to `SNR-ENG-499` (coding-standards §4.2).
//!
//! 400–419 expressions and sampling; 420–439 critical points; 440–459 function cues;
//! 460–479 audification; 480–499 reserved. A released code is never reused.

use sonarithm_core::codes::{Area, CodeInfo, CodeStatus, CodeTable, validate};
use sonarithm_core::diagnostic::Severity;

/// The expression is not well formed.
pub const EXPR_SYNTAX: CodeInfo = CodeInfo {
    code: "SNR-ENG-400",
    severity: Severity::Error,
    summary: "The expression cannot be read",
    help: "Write the function in `x` with numbers, `+ - * / ^`, parentheses and functions \
           such as `sin(x)`. Write every product with `*` (`2*x`, not `2x`); the message \
           names the characters where reading stopped.",
    rules: &[],
    status: CodeStatus::Active,
};

/// The expression names something that is not `x`, a constant, a declared variable or a
/// known function.
pub const EXPR_UNKNOWN_NAME: CodeInfo = CodeInfo {
    code: "SNR-ENG-401",
    severity: Severity::Error,
    summary: "The expression uses an unknown name",
    help: "An expression may use `x`, the constants pi, e and tau, the source's `variables` \
           and the functions listed in 07 CURVASONA. Declare other names in `variables`. \
           `log` is refused because it means ln in some books and log10 in others: write \
           ln(x) or log10(x).",
    rules: &[],
    status: CodeStatus::Active,
};

/// The expression is longer, deeper or larger than its budget.
pub const EXPR_TOO_LARGE: CodeInfo = CodeInfo {
    code: "SNR-ENG-402",
    severity: Severity::Error,
    summary: "The expression exceeds a size limit",
    help: "Expressions are untrusted input with budgets for length, nesting depth and size \
           (12 §6). Simplify the expression, or split it with `variables`.",
    rules: &[],
    status: CodeStatus::Active,
};

/// A name in `variables` cannot be used.
pub const VARIABLE_INVALID: CodeInfo = CodeInfo {
    code: "SNR-ENG-403",
    severity: Severity::Error,
    summary: "A variable cannot be used",
    help: "Variable names start with a letter, use letters, digits and `_`, are at most 32 \
           characters long and are not `x`, a constant or a function name. A source declares \
           at most 16 variables.",
    rules: &[],
    status: CodeStatus::Active,
};

/// The domain and `samples` or `step` ask for more samples than the budget allows.
pub const TOO_MANY_SAMPLES: CodeInfo = CodeInfo {
    code: "SNR-ENG-404",
    severity: Severity::Error,
    summary: "The function needs more samples or computing than the limit",
    help: "Lower `samples`, raise `step` or narrow the `domain`, or use a shorter expression. \
           The limits keep a function source from exhausting memory or time.",
    rules: &[],
    status: CodeStatus::Active,
};

/// `dy` is a numerical derivative, because the symbolic one is not available.
pub const NUMERIC_DERIVATIVE: CodeInfo = CodeInfo {
    code: "SNR-ENG-405",
    severity: Severity::Info,
    summary: "The derivative is computed numerically",
    help: "The expression uses `min` or `max`, which have no symbolic derivative, or its \
           derivative is larger than the size limit or takes too much computing, so `dy` \
           comes from central differences. It is accurate where the function is \
           smooth and x is not large; so are the places of extrema and inflections, which are \
           found with it.",
    rules: &["A11Y-28"],
    status: CodeStatus::Active,
};

/// The function is undefined at some samples, whose `y` is missing.
pub const UNDEFINED_SAMPLES: CodeInfo = CodeInfo {
    code: "SNR-ENG-406",
    severity: Severity::Warning,
    summary: "The function is undefined at some samples",
    help: "Division by zero, roots and logarithms of negative numbers and overflows give no \
           value; those rows have no `y` and follow `data.missing`. Narrow the domain to \
           leave them out.",
    rules: &["A11Y-28"],
    status: CodeStatus::Active,
};

/// The search for critical points stopped before the end of the domain, because the expression
/// takes too much computing.
pub const SCAN_TRUNCATED: CodeInfo = CodeInfo {
    code: "SNR-ENG-407",
    severity: Severity::Warning,
    summary: "The search for critical points stopped early",
    help: "The expression takes too much computing to search the whole domain. Up to the x in \
           the message the list and the cues are complete; after it, zeros, extrema, poles and \
           the others were not looked for. Narrow the domain, lower `samples` or simplify the \
           expression.",
    rules: &["A11Y-28"],
    status: CodeStatus::Active,
};

/// The list of critical points is full, so the last ones are not in it.
pub const LIST_FULL: CodeInfo = CodeInfo {
    code: "SNR-ENG-408",
    severity: Severity::Warning,
    summary: "The list of critical points is full",
    help: "The function has more zeros, extrema, poles and other critical points than the list \
           holds (1000). Up to the x in the message it is complete; those after it have no cue \
           and are not listed. Narrow the domain to reach them.",
    rules: &["A11Y-28"],
    status: CodeStatus::Active,
};

/// The `critical-points` detector was asked for on data that is not a function.
pub const NOT_A_FUNCTION: CodeInfo = CodeInfo {
    code: "SNR-ENG-420",
    severity: Severity::Warning,
    summary: "Critical points need a function source",
    help: "The `critical-points` detector works on the table of a `function` source, whose \
           expression it differentiates. For a data file, use the `extrema` detector \
           instead.",
    rules: &["A11Y-28"],
    status: CodeStatus::Active,
};

/// The SDR-31 report of an audification: k, the duration T/k and the audible band.
pub const AUDIFY_SPEEDUP: CodeInfo = CodeInfo {
    code: "SNR-ENG-460",
    severity: Severity::Info,
    summary: "The audification's speed-up, duration and band",
    help: "Audification plays the series k times faster by resampling it. The message gives k, the output length T/k and the part of the band you can hear. Set `tracks[].audify.k`, or `audify.band` to choose where the band lands.",
    rules: &["SDR-31"],
    status: CodeStatus::Active,
};

/// Part of the audified band falls outside 20 Hz to 20 kHz.
pub const AUDIFY_PART_INAUDIBLE: CodeInfo = CodeInfo {
    code: "SNR-ENG-461",
    severity: Severity::Warning,
    summary: "Part of the audified band is inaudible",
    help: "At this k some of the series sounds below 20 Hz or above 20 kHz and cannot be heard. Raise k to lift slow changes into hearing, or lower it to bring fast ones down.",
    rules: &["SDR-31"],
    status: CodeStatus::Active,
};

/// The whole audified band falls outside 20 Hz to 20 kHz.
pub const AUDIFY_INAUDIBLE: CodeInfo = CodeInfo {
    code: "SNR-ENG-462",
    severity: Severity::Error,
    summary: "The audified band is wholly inaudible",
    help: "At this k the whole series sounds below 20 Hz or above 20 kHz, so nothing would be heard. Choose a k that brings the band into 20 Hz to 20 kHz, or give `audify.band`.",
    rules: &["SDR-31"],
    status: CodeStatus::Active,
};

/// k is outside its bounds.
pub const AUDIFY_K_OUT_OF_RANGE: CodeInfo = CodeInfo {
    code: "SNR-ENG-463",
    severity: Severity::Error,
    summary: "The audification speed-up is out of range",
    help: "k must be a finite number from 0.001 to 10 billion (RFC-0007 amendment 4). When no k is given, one is chosen from how far apart the rows are; rows too far apart, or too close together, cannot be audified. Play them as notes or as a continuous sound instead.",
    rules: &["SDR-31"],
    status: CodeStatus::Active,
};

/// The series is longer than an audification can hold.
pub const AUDIFY_TOO_MANY_SAMPLES: CodeInfo = CodeInfo {
    code: "SNR-ENG-464",
    severity: Severity::Error,
    summary: "The series is too long to audify",
    help: "An audification holds at most 4 194 304 samples (RFC-0007). Filter or resample the data first, or audify a shorter stretch.",
    rules: &[],
    status: CodeStatus::Active,
};

/// There is no numeric series to audify.
pub const AUDIFY_NO_SERIES: CodeInfo = CodeInfo {
    code: "SNR-ENG-465",
    severity: Severity::Error,
    summary: "There is no series to audify",
    help: "The `audify` mark plays the field with the y role, else the first numeric field that is not the time field. Give the data a numeric field.",
    rules: &[],
    status: CodeStatus::Active,
};

/// The audification is very short.
pub const AUDIFY_SHORT: CodeInfo = CodeInfo {
    code: "SNR-ENG-467",
    severity: Severity::Info,
    summary: "The audification is very short",
    help: "An audification shorter than 0.2 s may be heard as a click and not as a sound that changes (RFC-0007 amendment 4; the 0.2 s is an estimate, INFER, with no study behind it). Use more rows, a smaller k, or play the data as notes.",
    rules: &["SDR-31"],
    status: CodeStatus::Active,
};

/// An `audify` track's `filter` cannot be applied.
pub const AUDIFY_FILTER_FAILED: CodeInfo = CodeInfo {
    code: "SNR-ENG-466",
    severity: Severity::Error,
    summary: "The audify track's filter cannot be applied",
    help: "An `audify` track plays the rows its `filter` keeps, as every encoder does. Check the filter's expression against the data's fields.",
    rules: &[],
    status: CodeStatus::Active,
};

/// Every code CURVASONA emits.
pub const CODES: CodeTable = CodeTable {
    area: Area::Eng,
    owner: "sonarithm-curvasona",
    codes: &[
        EXPR_SYNTAX,
        EXPR_UNKNOWN_NAME,
        EXPR_TOO_LARGE,
        VARIABLE_INVALID,
        TOO_MANY_SAMPLES,
        NUMERIC_DERIVATIVE,
        UNDEFINED_SAMPLES,
        SCAN_TRUNCATED,
        LIST_FULL,
        NOT_A_FUNCTION,
        AUDIFY_SPEEDUP,
        AUDIFY_PART_INAUDIBLE,
        AUDIFY_INAUDIBLE,
        AUDIFY_K_OUT_OF_RANGE,
        AUDIFY_TOO_MANY_SAMPLES,
        AUDIFY_NO_SERIES,
        AUDIFY_FILTER_FAILED,
        AUDIFY_SHORT,
    ],
};

const _: () = assert!(validate(&CODES).is_ok(), "invalid CURVASONA code table");
