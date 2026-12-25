// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The `SNR-COMP` diagnostic codes. 010–019: engines and the registry (05 §3); 020–029:
//! the compile pipeline and its budget; 030–039: spec v0.2 templates, instruments and
//! corrections (RFC-0004 §8). A released code is never reused (coding-standards §4.2).

use sonarithm_core::codes::{Area, CodeInfo, CodeStatus, CodeTable, validate};
use sonarithm_core::diagnostic::Severity;

macro_rules! code {
    ($(#[$doc:meta])* $name:ident, $code:literal, $summary:literal, $help:literal) => {
        $(#[$doc])*
        pub const $name: CodeInfo = CodeInfo {
            code: $code,
            severity: Severity::Error,
            summary: $summary,
            help: $help,
            rules: &[],
            status: CodeStatus::Active,
        };
    };
}

code!(
    /// The spec needs an engine this build does not include (05 §3 rule 2).
    ENGINE_NOT_AVAILABLE,
    "SNR-COMP-010",
    "Engine not available in this build",
    "Use a SONARITHM build that includes the engine, or remove the spec keys it owns."
);
code!(
    /// An engine was registered twice.
    DUPLICATE_ENGINE,
    "SNR-COMP-011",
    "Engine registered twice",
    "Register each engine once when building the compiler."
);
code!(
    /// Two engines register the same source kind.
    DUPLICATE_SOURCE,
    "SNR-COMP-012",
    "Two engines register the same source kind",
    "Each source kind belongs to one engine; remove one of the registrations."
);
code!(
    /// Two engines register the same analyzer.
    DUPLICATE_ANALYZER,
    "SNR-COMP-013",
    "Two engines register the same analyzer",
    "Each analyzer ID belongs to one engine; remove one of the registrations."
);
code!(
    /// Conflicting encoder registration: a duplicate encoder or two default claims.
    CONFLICTING_ENCODER,
    "SNR-COMP-014",
    "Conflicting encoder registration",
    "Register one encoder per engine and mark, and let only one engine claim each mark's default."
);
code!(
    /// Two engines register the same shaper stage.
    DUPLICATE_SHAPER,
    "SNR-COMP-015",
    "Two engines register the same shaper stage",
    "Each shaper stage (quantize, loudness, spatial, lint) belongs to one engine."
);
code!(
    /// Two engines register the same template ID (RFC-0004 §2).
    DUPLICATE_TEMPLATE,
    "SNR-COMP-016",
    "Two engines register the same template",
    "A template ID belongs to one engine; rename one of them."
);

code!(
    /// The compiled Score breaks an invariant of 05 §4.2: an engine bug.
    INVARIANT_BROKEN,
    "SNR-COMP-020",
    "The compiled Score breaks an invariant",
    "This is a bug in an engine; please report it with the spec that triggered it."
);
code!(
    /// The compile exceeded its event or duration budget.
    BUDGET_EXCEEDED,
    "SNR-COMP-021",
    "Compile budget exceeded",
    "Use less data, a slower pace or a shorter duration, or raise the budget."
);

/// `transform` is not applied because the compiler's data type cannot apply it.
pub const TRANSFORMS_NOT_APPLIED: CodeInfo = CodeInfo {
    severity: Severity::Warning,
    ..code_info(
        "SNR-COMP-022",
        "Transforms are not applied",
        "Compile with the data layer's `DataBundle`, which applies transforms (03 §6); otherwise the data is used as loaded.",
    )
};

/// No context provider (AUDAXIS) is registered.
pub const CONTEXT_UNAVAILABLE: CodeInfo = CodeInfo {
    severity: Severity::Warning,
    ..code_info(
        "SNR-COMP-023",
        "Context cues are not available in this build",
        "Ticks, the reference tone, the spoken legend and earcons come from AUDAXIS (B03).",
    )
};

code!(
    /// A data file cannot be read by the platform data engine.
    DATA_UNREADABLE,
    "SNR-COMP-024",
    "Data file cannot be read",
    "Check the path (relative to the spec) and the format."
);
code!(
    /// A spec transform cannot be handed to the data layer.
    TRANSFORM_UNREADABLE,
    "SNR-COMP-025",
    "Transform cannot run",
    "Check the transform's parameters against RFC-0001 §4."
);

code!(
    /// A `dataset` source names an ID the host did not provide.
    UNKNOWN_DATASET,
    "SNR-COMP-026",
    "Dataset not provided",
    "Provide the data under this ID (in Python, `data={\"main\": df}`), or use a `file` or `inline` source."
);

code!(
    /// A `template` names an ID the registry does not have (RFC-0004 §2).
    UNKNOWN_TEMPLATE,
    "SNR-COMP-030",
    "Unknown template",
    "Use a template the registry lists (NUMISONA's and PLOTSONA's chart-type templates), or write `tracks`."
);

code!(
    /// `template.bind` names an unknown slot or field, or a field of the wrong kind
    /// (RFC-0004 §2).
    INVALID_BINDING,
    "SNR-COMP-031",
    "Invalid template binding",
    "Bind each slot to a field the data has, of the kind the slot takes (numeric or categorical)."
);
code!(
    /// A required template slot has no field (RFC-0004 §2).
    UNBOUND_SLOT,
    "SNR-COMP-032",
    "Template slot has no field",
    "Name a field for the slot in `template.bind`, or use data with a compatible field."
);

/// The template binding used (RFC-0004 §2).
pub const TEMPLATE_BINDING: CodeInfo = CodeInfo {
    severity: Severity::Info,
    ..code_info(
        "SNR-COMP-033",
        "Template binding used",
        "Name slots in `template.bind` to choose other fields.",
    )
};

/// Sections taken from, or replaced in, a template (RFC-0004 §2).
pub const TEMPLATE_SECTIONS: CodeInfo = CodeInfo {
    severity: Severity::Info,
    ..code_info(
        "SNR-COMP-034",
        "Sections taken from a template",
        "A section written in the spec replaces the template's section of the same name; the spec's `transform` runs before the template's.",
    )
};

/// A chart correction was not applied (RFC-0004 §6). **Retired:** PLOTSONA applies chart
/// corrections and reports this as `SNR-ENG-386` (RFC-0005 amendment 3).
pub const CORRECTION_NOT_APPLIED: CodeInfo = CodeInfo {
    severity: Severity::Warning,
    status: CodeStatus::Retired,
    ..code_info(
        "SNR-COMP-036",
        "A chart correction was not applied",
        "An edit applies only to the point it was made on, checked by its `was` value; re-make the edit on the current extraction.",
    )
};

/// An experimental switch is on (RFC-0006 §4).
pub const EXPERIMENT_ON: CodeInfo = CodeInfo {
    severity: Severity::Info,
    ..code_info(
        "SNR-COMP-037",
        "An experimental sound design is on",
        "The spec's `experimental` block turns on a sound design that evidence does not yet back. Remove the switch, or set it to false, to hear the default.",
    )
};

code!(
    /// Two engines register a voice provider for the same `instruments` kind (C04-T04).
    DUPLICATE_VOICE_PROVIDER,
    "SNR-COMP-017",
    "Two engines play the same instrument kind",
    "An `instruments` kind belongs to one engine; register only one of them."
);

/// A defined instrument has the name of a built-in preset, so tracks naming it play the
/// definition (RFC-0004).
pub const INSTRUMENT_HIDES_PRESET: CodeInfo = CodeInfo {
    severity: Severity::Info,
    ..code_info(
        "SNR-COMP-035",
        "A defined instrument hides a built-in preset",
        "Tracks that name this instrument play the definition in `instruments`, not the built-in preset of the same name. Rename the definition to keep both.",
    )
};

/// No registered engine plays an `instruments` kind (C04-T04).
pub const NO_VOICE_PROVIDER: CodeInfo = CodeInfo {
    severity: Severity::Warning,
    ..code_info(
        "SNR-COMP-038",
        "No engine plays this instrument kind",
        "This build has no engine for the instrument's kind, so tracks that name it play the mallet preset (SDR-29). Use a build with AXONOTE, or name a built-in preset.",
    )
};

const fn code_info(code: &'static str, summary: &'static str, help: &'static str) -> CodeInfo {
    CodeInfo {
        code,
        severity: Severity::Error,
        summary,
        help,
        rules: &[],
        status: CodeStatus::Active,
    }
}

/// Every `SNR-COMP` code, in ascending order.
pub const CODES: CodeTable = CodeTable {
    area: Area::Comp,
    owner: "sonarithm-compiler",
    codes: &[
        ENGINE_NOT_AVAILABLE,
        DUPLICATE_ENGINE,
        DUPLICATE_SOURCE,
        DUPLICATE_ANALYZER,
        CONFLICTING_ENCODER,
        DUPLICATE_SHAPER,
        DUPLICATE_TEMPLATE,
        DUPLICATE_VOICE_PROVIDER,
        INVARIANT_BROKEN,
        BUDGET_EXCEEDED,
        TRANSFORMS_NOT_APPLIED,
        CONTEXT_UNAVAILABLE,
        DATA_UNREADABLE,
        TRANSFORM_UNREADABLE,
        UNKNOWN_DATASET,
        UNKNOWN_TEMPLATE,
        INVALID_BINDING,
        UNBOUND_SLOT,
        TEMPLATE_BINDING,
        TEMPLATE_SECTIONS,
        INSTRUMENT_HIDES_PRESET,
        CORRECTION_NOT_APPLIED,
        EXPERIMENT_ON,
        NO_VOICE_PROVIDER,
    ],
};

const _: () = assert!(
    validate(&CODES).is_ok(),
    "the SNR-COMP code table is invalid; run `cargo test -p sonarithm-compiler codes` for details"
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_table_is_valid() {
        assert_eq!(validate(&CODES), Ok(()));
    }
}
