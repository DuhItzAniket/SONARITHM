// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What the perceptual lint found (C05-T07, FR-083), and the edits that settle a finding
//! (C05-T11). `sonarithm lint` and the desktop app's Checks both read a compile's findings
//! here, so the two say the same.
//!
//! ```
//! use sonarithm::{Sonarithm, Spec};
//!
//! let snr = Sonarithm::builder().with_default_engines().with_navigation().build()?;
//! let text = r#"{ "specVersion": "0.4",
//!     "data": { "source": { "kind": "inline", "values": [
//!         { "day": 1, "rain": 3 }, { "day": 2, "rain": 0 }, { "day": 3, "rain": 1.5 } ] } },
//!     "substrate": { "time": { "field": "day" } },
//!     "tracks": [{ "id": "rain", "mark": "tone", "channels": {
//!         "pitch": { "field": "rain" }, "pan": { "field": "rain" } } }] }"#;
//! let compiled = snr.compile(&Spec::from_json_str(text)?)?;
//! let found = sonarithm::lint::findings(compiled.diagnostics());
//! let pan = found.iter().find(|d| d.code.as_str() == "SNR-LINT-005").expect("pan repeats pitch");
//! let fix = sonarithm::lint::fix(&serde_json::from_str(text)?, pan).expect("it can go");
//! assert_eq!(fix.patch[2]["op"], "remove");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use sonarithm_core::ids::RuleId;
use sonarithm_core::{Diagnostic, Diagnostics, Severity};
use sonarithm_echometric::codes::LINT_RULE_QUIET;
pub use sonarithm_echometric::lint::fix::{Change, Fix, fix};

use crate::LINT_RULES;

/// The rule that `lint.rules` and `lint.suppress` name to turn a finding off: of the rules it
/// cites, the one `lint` governs. `None` for what is no finding of the lint pass, and for its
/// note that a rule is off already.
#[must_use]
pub fn governing_rule(finding: &Diagnostic) -> Option<&str> {
    let code = finding.code.as_str();
    if !code.starts_with("SNR-LINT-") || code == LINT_RULE_QUIET.code {
        return None;
    }
    let mut rules = finding.rules.iter().map(RuleId::as_str);
    rules.find(|rule| LINT_RULES.contains(rule))
}

/// The lint findings among a compile's diagnostics: the lint pass's (`SNR-LINT-*`,
/// ADR-0032), every other one that carries a rule `lint` governs (SDR-14's flagged concept
/// from NUMISONA, and the SDR-17 reference tone AUDAXIS left out, under their own codes), and
/// any error, which stops the compile before lint can say anything.
#[must_use]
pub fn findings(all: &Diagnostics) -> Diagnostics {
    let mut kept = Diagnostics::new();
    for diagnostic in all {
        let governed = diagnostic
            .rules
            .iter()
            .any(|rule| LINT_RULES.contains(&rule.as_str()));
        if diagnostic.code.as_str().starts_with("SNR-LINT-")
            || governed
            || diagnostic.severity == Severity::Error
        {
            kept.push(diagnostic.clone());
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use sonarithm_echometric::codes::LINT_CODES;

    use super::*;
    use crate::{Sonarithm, Spec};

    /// RFC-0004 §4: each finding can be turned off, and by one rule only.
    #[test]
    fn every_finding_is_governed_by_exactly_one_rule() {
        for code in LINT_CODES.codes {
            let finding = Diagnostic::new(code, "");
            let governed = finding
                .rules
                .iter()
                .filter(|rule| LINT_RULES.contains(&rule.as_str()))
                .count();
            let quiet = code.code == LINT_RULE_QUIET.code;
            assert_eq!(governed, usize::from(!quiet), "{}", code.code);
            let rule = governing_rule(&finding);
            assert_eq!(rule.is_none(), quiet, "{}", code.code);
            if let Some(rule) = rule {
                assert!(code.rules.contains(&rule), "{} cites {rule}", code.code);
            }
        }
    }

    /// Repeating timbres cite SDR-25 first, but `lint` turns them off by A11Y-14.
    #[test]
    fn a11y_14_suppressing_the_governing_rule_makes_the_finding_go() {
        let rows: Vec<_> = (0..40)
            .map(|i| json!({ "t": i, "y": i, "kind": format!("k{}", i % 9) }))
            .collect();
        let mut spec = json!({
            "specVersion": "0.4",
            "data": { "source": { "kind": "inline", "values": rows } },
            "substrate": { "time": { "field": "t" } },
            "tracks": [{ "id": "a", "mark": "tone", "channels": {
                "pitch": { "field": "y" }, "timbre": { "field": "kind" } } }],
        });
        let timbres = |spec: &serde_json::Value| {
            let compiled = Sonarithm::new().compile(&Spec::from_value(spec)).unwrap();
            findings(compiled.diagnostics())
                .iter()
                .find(|finding| finding.code.as_str() == "SNR-LINT-006")
                .cloned()
        };
        let finding = timbres(&spec).unwrap();
        assert_eq!(finding.rules[0].as_str(), "SDR-25");
        let suppress = |rule: &str| json!({ "suppress": [{ "rule": rule, "track": "a", "reason": "Nine kinds." }] });
        let rule = governing_rule(&finding).unwrap();
        spec["lint"] = suppress(rule);
        assert_eq!(timbres(&spec), None, "suppressing {rule} turns it off");
        spec["lint"] = suppress("SDR-25");
        assert!(timbres(&spec).is_some(), "the first rule it cites does not");
    }
}
