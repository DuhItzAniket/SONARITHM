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

use sonarithm_core::{Diagnostics, Severity};
pub use sonarithm_echometric::lint::fix::{Change, Fix, fix};

use crate::LINT_RULES;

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
