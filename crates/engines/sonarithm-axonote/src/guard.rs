// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The analysis guard (07 AXONOTE `guard`, SDR-10): quantization runs only in Presentation
//! mode.
//!
//! Three layers keep Analysis pitch continuous. Validation refuses `music` outside
//! Presentation (`SNR-SPEC-040`); the compiler skips the Quantize stage outside Presentation
//! (05 §2); and the shaper calls [`check`] before it touches the Score, so a host that
//! calls it directly is refused too (`SNR-ENG-500`). Score invariant 5 (05 §4.2) checks the
//! result.

use sonarithm_core::diagnostic::{Diagnostic, SpecPointer};
use sonarithm_core::score::Mode;

use crate::codes;

/// SDR-10: `Ok` only in Presentation mode; otherwise the `SNR-ENG-500` refusal, pointing at
/// the spec's `mode`.
///
/// # Errors
///
/// The `SNR-ENG-500` diagnostic in Analysis and Monitoring modes.
pub fn check(mode: Mode) -> Result<(), Box<Diagnostic>> {
    if mode == Mode::Presentation {
        return Ok(());
    }
    let name = match mode {
        Mode::Monitoring => "Monitoring",
        _ => "Analysis",
    };
    Err(Box::new(
        Diagnostic::new(
            &codes::QUANTIZE_OUTSIDE_PRESENTATION,
            format!(
                "Quantization refused: the spec is in {name} mode, which keeps pitch continuous."
            ),
        )
        .at(SpecPointer::root().key("mode")),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdr_10_guard_refuses_analysis_and_monitoring() {
        for mode in [Mode::Analysis, Mode::Monitoring] {
            let refusal = check(mode).unwrap_err();
            assert_eq!(refusal.code.as_str(), "SNR-ENG-500");
        }
        assert!(check(Mode::Presentation).is_ok());
    }
}
