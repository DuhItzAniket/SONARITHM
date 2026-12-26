// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Mode changes (B05-T06; SDR-36, A11Y-08; sound-design §2; ADR-0017 "Mode changes").
//!
//! The mode is a plain spec field, so changing it is an undoable spec edit. Whatever edit
//! changes it (`spec_apply`, `spec_set`, `spec_quick`, undo or redo), the app core says the new mode with
//! `E-MODE`, as a status announcement that is logged like the modality toggles. Terse: the
//! mode alone. Verbose: the mode and what it does to the sound, claiming only what the
//! spec asks for: presentation mode says pitch is quantized only when the spec sets
//! `music.quantize`.

use sonarithm_audaxis::announce::Announcement;
use sonarithm_audaxis::earcons::EarconId;
use sonarithm_i18n::{Args, Localizer};

use super::App;
use crate::settings::Verbosity;

/// The mode a spec text records, and whether it asks for quantized pitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SpecMode {
    /// `analysis`, `presentation` or `monitoring`; `analysis` when the key is absent (the
    /// default, SDR-36).
    mode: &'static str,
    /// Whether `music.quantize` is set (C04-T02 quantizes only then, and only in presentation).
    quantized: bool,
}

/// The mode of `text`, or `None` when it is not a JSON object (nothing to say then).
pub(super) fn spec_mode(text: Option<&str>) -> Option<SpecMode> {
    let value: serde_json::Value = serde_json::from_str(text?).ok()?;
    let object = value.as_object()?;
    let mode = match object.get("mode").and_then(serde_json::Value::as_str) {
        Some("presentation") => "presentation",
        Some("monitoring") => "monitoring",
        // Absent, analysis, or a value the validator reports: the compiler's default.
        _ => "analysis",
    };
    let quantized = value
        .pointer("/music/quantize")
        .is_some_and(|q| !q.is_null() && q != &serde_json::Value::Bool(false));
    Some(SpecMode { mode, quantized })
}

/// The announcement for a change from `before` to `after`, or `None` when the mode stayed
/// (or there was no spec before: setting the first spec says nothing). Terse speech is the
/// mode alone; the display, which the log keeps, is always the verbose form.
pub(super) fn mode_announcement(
    localizer: &Localizer,
    verbosity: Verbosity,
    before: Option<SpecMode>,
    after: Option<SpecMode>,
) -> Option<Announcement> {
    let (Some(before), Some(after)) = (before, after) else {
        return None;
    };
    if before.mode == after.mode {
        return None;
    }
    let args = Args::new()
        .text("mode", after.mode)
        .text("quantized", if after.quantized { "yes" } else { "no" });
    let terse = localizer.format("announce-mode-changed", &args).ok()?;
    let verbose = localizer
        .format("announce-mode-changed-verbose", &args)
        .ok()?;
    let speech = if verbosity == Verbosity::Verbose {
        verbose.clone()
    } else {
        terse
    };
    let mut announcement = Announcement::status(speech, verbose);
    announcement.earcon = Some(EarconId::Mode);
    Some(announcement)
}

impl App {
    /// The mode of the session's spec now.
    pub(super) fn current_mode(&self) -> Option<SpecMode> {
        spec_mode(self.spec.as_deref())
    }

    /// Says the mode when an edit changed it, with `E-MODE` (SDR-36).
    pub(super) fn announce_mode_change(&self, before: Option<SpecMode>, after: Option<SpecMode>) {
        let Some(localizer) = self.localizer.as_ref() else {
            return;
        };
        let verbosity = self.interaction().verbosity;
        if let Some(announcement) = mode_announcement(localizer, verbosity, before, after) {
            self.transport.announce(announcement);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdr_36_an_absent_mode_is_analysis() {
        let mode = spec_mode(Some(r#"{"specVersion":"0.4","tracks":[]}"#)).unwrap();
        assert_eq!(mode.mode, "analysis");
        assert!(!mode.quantized);
        assert_eq!(spec_mode(Some("not json")), None);
        assert_eq!(spec_mode(None), None);
    }

    fn mode(text: &str) -> Option<SpecMode> {
        spec_mode(Some(text))
    }

    #[test]
    fn sdr_36_a_mode_change_is_said_with_e_mode_and_claims_quantization_only_when_set() {
        let localizer = Localizer::new("en-US").unwrap();
        let analysis = mode(r#"{"tracks":[]}"#);
        let plain = mode(r#"{"mode":"presentation"}"#);
        let quantized =
            mode(r#"{"mode":"presentation","music":{"quantize":{"scale":"C major pentatonic"}}}"#);

        let said = mode_announcement(&localizer, Verbosity::Terse, analysis, plain).unwrap();
        assert_eq!(said.earcon, Some(EarconId::Mode));
        assert_eq!(said.speech, "Presentation mode.");
        assert_eq!(
            said.display,
            "Presentation mode. Musical settings may change how values sound."
        );

        let said = mode_announcement(&localizer, Verbosity::Verbose, analysis, quantized).unwrap();
        assert_eq!(
            said.speech,
            "Presentation mode. Pitch is quantized to a scale; values are approximate."
        );
        assert_eq!(said.speech, said.display);

        let back = mode_announcement(&localizer, Verbosity::Verbose, plain, analysis).unwrap();
        assert_eq!(
            back.speech,
            "Analysis mode. Pitch is continuous, for reading exact values."
        );
        let monitoring = mode(r#"{"mode":"monitoring"}"#);
        let said = mode_announcement(&localizer, Verbosity::Terse, analysis, monitoring).unwrap();
        assert_eq!(said.speech, "Monitoring mode.");
        assert_eq!(
            said.display,
            "Monitoring mode. For background awareness of live data."
        );

        // No change, or no spec before: nothing is said.
        assert!(mode_announcement(&localizer, Verbosity::Terse, plain, quantized).is_none());
        assert!(mode_announcement(&localizer, Verbosity::Terse, None, plain).is_none());
    }

    #[test]
    fn sdr_36_quantize_counts_only_when_set() {
        let set = spec_mode(Some(
            r#"{"mode":"presentation","music":{"quantize":{"scale":"C major pentatonic"}}}"#,
        ))
        .unwrap();
        assert_eq!(set.mode, "presentation");
        assert!(set.quantized);
        for unset in [
            r#"{"mode":"presentation"}"#,
            r#"{"mode":"presentation","music":{}}"#,
            r#"{"mode":"presentation","music":{"quantize":null}}"#,
            r#"{"mode":"presentation","music":{"quantize":false}}"#,
        ] {
            assert!(!spec_mode(Some(unset)).unwrap().quantized, "{unset}");
        }
    }
}
