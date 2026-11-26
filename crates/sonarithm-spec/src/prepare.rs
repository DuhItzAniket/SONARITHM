// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The full spec pipeline the compiler runs: syntax, migration, shape, semantics, defaults,
//! then the canonical form and the spec hash (04 §7–8, ADR-0013).

use serde_json::Value;
use sonarithm_core::diagnostic::{Diagnostic, Diagnostics};
use sonarithm_core::digest::Sha256Digest;

use crate::canonical::to_canonical;
use crate::codes;
use crate::defaults::apply_defaults;
use crate::migrate::migrate_for_reading;
use crate::parse::{one, parse_value, syntax};
use crate::spec::Spec;
use crate::validate::{FieldCatalog, validate};

/// A validated spec with its defaults, canonical form and hash.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Prepared {
    /// The spec as written (after any in-memory migration).
    pub spec: Spec,
    /// The spec with data-independent defaults applied.
    pub resolved: Spec,
    /// The RFC 8785 canonical form of `resolved`, recorded in render manifests.
    pub canonical: String,
    /// SHA-256 of `canonical`: the spec hash.
    pub hash: Sha256Digest,
    /// Warnings and the `Info` diagnostics of applied defaults, in order.
    pub diagnostics: Diagnostics,
}

/// Runs the whole pipeline on spec text. Without `fields`, the field list comes from the
/// spec itself where it can ([`FieldCatalog::from_spec`]).
///
/// # Errors
///
/// Every diagnostic so far (warnings included) when any of them is an error.
pub fn prepare(text: &str, fields: Option<&FieldCatalog>) -> Result<Prepared, Diagnostics> {
    let value: Value = serde_json::from_str(text).map_err(|err| one(syntax(&err)))?;
    prepare_value(value, fields)
}

/// [`prepare`] for an already-decoded JSON value.
///
/// # Errors
///
/// As for [`prepare`].
pub fn prepare_value(value: Value, fields: Option<&FieldCatalog>) -> Result<Prepared, Diagnostics> {
    let mut diagnostics = Diagnostics::new();
    let migrated = migrate_for_reading(value).map_err(|diagnostic| one(*diagnostic))?;
    if let [first, .., last] = migrated.path.as_slice() {
        diagnostics.push(Diagnostic::new(
            &codes::MIGRATED_VERSION,
            format!(
                "This spec is version \"{first}\" and was migrated to \"{last}\" in memory. Run `sonarithm spec migrate` to update the file."
            ),
        ));
    }
    let spec = parse_value(migrated.value)?;
    let own = if fields.is_none() {
        FieldCatalog::from_spec(&spec)
    } else {
        None
    };
    let fields = fields.or(own.as_ref());
    diagnostics.extend(validate(&spec, fields));
    if diagnostics.has_errors() {
        return Err(diagnostics);
    }
    let (resolved, applied) = apply_defaults(&spec);
    diagnostics.extend(applied);
    let canonical = to_canonical(&resolved).map_err(|err| {
        one(Diagnostic::new(
            &codes::INVALID_VALUE,
            format!("The spec has no canonical form: {err}."),
        ))
    })?;
    let hash = Sha256Digest::of(canonical.as_bytes());
    Ok(Prepared {
        spec,
        resolved,
        canonical,
        hash,
        diagnostics,
    })
}

/// A spec with its data-independent defaults written in, for an inspector (B05-T02).
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Effective {
    /// The canonical form of the spec with every default [`prepare`] would apply.
    pub canonical: String,
    /// One `Info` diagnostic (`SNR-SPEC-080`) per default, with its pointer and rules.
    pub applied: Diagnostics,
    /// Whether the spec was migrated from an older version in memory, so its pointers
    /// differ from the text's.
    pub migrated: bool,
}

/// The spec as the compiler will read it: migrated, parsed and with the same defaults
/// [`prepare`] applies, by the same functions, so an inspector shows what will sound. It
/// does not validate, so a spec that is still being edited has effective values too.
/// Compiling the returned canonical text gives the same Score as compiling `text`.
///
/// # Errors
///
/// The syntax, version or shape diagnostic when `text` is not a spec.
pub fn effective(text: &str) -> Result<Effective, Diagnostics> {
    let value: Value = serde_json::from_str(text).map_err(|err| one(syntax(&err)))?;
    let migrated = migrate_for_reading(value).map_err(|diagnostic| one(*diagnostic))?;
    let was_migrated = migrated.path.len() > 1;
    let spec = parse_value(migrated.value)?;
    let (resolved, applied) = apply_defaults(&spec);
    let canonical = to_canonical(&resolved).map_err(|err| {
        one(Diagnostic::new(
            &codes::INVALID_VALUE,
            format!("The spec has no canonical form: {err}."),
        ))
    })?;
    Ok(Effective {
        canonical,
        applied,
        migrated: was_migrated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B05-T02: the effective text is a fixed point of the compiler's own pipeline. It
    /// prepares to the same canonical form and hash as the original, and has no defaults
    /// left to apply.
    #[test]
    fn b05_t02_the_effective_spec_prepares_like_the_original() {
        let original = prepare(MINIMAL, None).unwrap();
        let resolved = effective(MINIMAL).unwrap();
        assert_eq!(resolved.canonical, original.canonical);
        let again = prepare(&resolved.canonical, None).unwrap();
        assert_eq!(again.hash, original.hash);
        assert!(effective(&resolved.canonical).unwrap().applied.is_empty());
        assert!(!resolved.applied.is_empty());
        assert!(
            resolved
                .applied
                .iter()
                .all(|d| d.code.as_str() == "SNR-SPEC-080" && d.location.is_some())
        );
        // Every readable version is read as written, so its pointers are the text's.
        assert!(!resolved.migrated);
    }

    /// B05-T02: a spec that does not validate yet still has effective values.
    #[test]
    fn b05_t02_an_invalid_spec_still_has_effective_values() {
        let reversed = MINIMAL.replace(
            r#""field": "anomaly""#,
            r#""field": "anomaly", "range": { "hz": [1400, 400] }"#,
        );
        assert!(prepare(&reversed, None).is_err());
        assert!(effective(&reversed).is_ok());
        assert_eq!(
            effective("{").unwrap_err().into_vec()[0].code.as_str(),
            "SNR-SPEC-001"
        );
    }

    const MINIMAL: &str = r#"{ "specVersion": "0.1", "data": { "source": { "kind": "file", "path": "temps.csv" } },
  "tracks": [{ "id": "y", "mark": "tone", "channels": { "pitch": { "field": "anomaly" } } }] }"#;

    /// The same spec with keys in another order, other whitespace and an explicit default.
    const PERMUTED: &str = r#"{"tracks":[{"channels":{"pitch":{"field":"anomaly"}},"mark":"tone","id":"y"}],
      "data":{"source":{"path":"temps.csv","kind":"file"}},"mode":"analysis","specVersion":"0.1"}"#;

    /// A03-T08 acceptance: the spec hash is stable across OSes (this test runs on all three
    /// CI OSes) and key-order permutations hash equal.
    #[test]
    fn spec_hash_is_pinned_and_ignores_key_order() {
        let prepared = prepare(MINIMAL, None).unwrap();
        assert_eq!(
            prepared.hash.to_string(),
            "8bc07b9c93786089301abf3af26f583ca6606add0e6fe4e028bb1738d45a9002"
        );
        assert_eq!(prepare(PERMUTED, None).unwrap().hash, prepared.hash);
        assert!(
            prepared
                .canonical
                .starts_with(r#"{"analysis":{"cue":"earcon""#)
        );
    }

    #[test]
    fn errors_stop_before_defaults() {
        let reversed = MINIMAL.replace(
            r#""field": "anomaly""#,
            r#""field": "anomaly", "range": { "hz": [1400, 400] }"#,
        );
        let diagnostics = prepare(&reversed, None).unwrap_err();
        assert!(diagnostics.has_errors());
        assert_eq!(
            prepare("{", None).unwrap_err().into_vec()[0].code.as_str(),
            "SNR-SPEC-001"
        );
    }

    #[test]
    fn applied_defaults_are_reported_as_info() {
        let prepared = prepare(MINIMAL, None).unwrap();
        assert!(!prepared.diagnostics.is_empty());
        assert!(
            prepared
                .diagnostics
                .iter()
                .all(|d| d.code.as_str() == "SNR-SPEC-080")
        );
    }

    /// RFC-0006 §2: `{}`, all-`false` and no `experimental` block share one spec hash; a
    /// switch that is on changes it.
    #[test]
    fn switches_that_are_off_leave_the_spec_hash_alone() {
        let v04 = MINIMAL.replacen("\"0.1\"", "\"0.4\"", 1);
        let with = |block: &str| {
            v04.replacen(
                "\"data\"",
                &format!("\"experimental\": {block}, \"data\""),
                1,
            )
        };
        let none = prepare(&v04, None).unwrap();
        for off in ["{}", r#"{ "lowConfidenceTimbre": false }"#] {
            let prepared = prepare(&with(off), None).unwrap();
            assert_eq!(prepared.hash, none.hash, "{off}");
            assert!(!prepared.canonical.contains("experimental"));
        }
        let on = prepare(&with(r#"{ "lowConfidenceTimbre": true }"#), None).unwrap();
        assert_ne!(on.hash, none.hash);
        assert!(
            on.canonical
                .contains(r#""experimental":{"lowConfidenceTimbre":true}"#)
        );
    }
}
