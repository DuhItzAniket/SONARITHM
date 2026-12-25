// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The instrument library's catalogue (07 AXONOTE `instruments`, C04-T03, FR-071): the
//! built-in presets a track's `instrument` or a note's preset may name, with the design
//! rules behind each and whether evidence backs it or it is a sound-design proposal.
//!
//! The presets' DSP lives in the render engine (`sonarithm_render::Instrument`), because
//! engines never depend on the renderer (02 §3); this catalogue is the engine-side list
//! that the UI (C04-T09) and the docs read. A facade test keeps the two in step.
//!
//! The mallet stays the default (SDR-29). No `SoundFont` or sample set is bundled: which, if
//! any, is the owner's licensing decision (OD-22). Instruments defined in the spec's
//! `instruments` section (`SoundFonts`) play from C04-T04.

/// How well a preset's design is backed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Evidence {
    /// A research rule names it (the rule IDs say which).
    Rule,
    /// A sound-design proposal (INFER): its parameters stay TODO(verify) until the
    /// listening check (HP-21).
    Proposal,
}

/// One built-in preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Preset {
    /// The name a Score's `InstrumentRef` uses.
    pub name: &'static str,
    /// What it sounds like, for the instrument picker (C04-T09) and the docs.
    pub description: &'static str,
    /// The design rules it carries.
    pub rules: &'static [&'static str],
    /// Whether evidence backs it.
    pub evidence: Evidence,
    /// Whether it is in the instrument library offered for data tracks. The triangle,
    /// saw and click stay render presets for other uses (ticks, legacy Scores).
    pub library: bool,
}

/// The default preset's name (SDR-29).
pub const DEFAULT: &str = "mallet";

/// Every built-in preset, library presets first in the order C04-T03 lists them.
pub const PRESETS: &[Preset] = &[
    Preset {
        name: "mallet",
        description: "Harmonic partials with a percussive decay within the note; the default.",
        rules: &["SDR-29"],
        evidence: Evidence::Rule,
        library: true,
    },
    Preset {
        name: "clarinet-like",
        description: "Odd partials through a darker low-pass; sustained.",
        rules: &["SDR-22", "SDR-38"],
        evidence: Evidence::Proposal,
        library: true,
    },
    Preset {
        name: "sine",
        description: "A pure sine with the same ramps.",
        rules: &["SDR-29"],
        evidence: Evidence::Rule,
        library: true,
    },
    Preset {
        name: "square",
        description: "The band-limited discrete square for blind and low-vision chart reading, with a comfort low-pass.",
        rules: &["SDR-29"],
        evidence: Evidence::Rule,
        library: true,
    },
    Preset {
        name: "soft-pad",
        description: "A dark triangle with slower onset and release.",
        rules: &["SDR-22", "SDR-38"],
        evidence: Evidence::Proposal,
        library: true,
    },
    Preset {
        name: "triangle",
        description: "A triangle wave.",
        rules: &[],
        evidence: Evidence::Proposal,
        library: false,
    },
    Preset {
        name: "saw",
        description: "A band-limited sawtooth.",
        rules: &[],
        evidence: Evidence::Proposal,
        library: false,
    },
    Preset {
        name: "click",
        description: "Broadband noise low-passed near 8 kHz, for ticks.",
        rules: &["SDR-16"],
        evidence: Evidence::Rule,
        library: false,
    },
];

/// The preset named `name`, if it is built in.
#[must_use]
pub fn preset(name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.name == name)
}

/// The presets of the instrument library, in order.
pub fn library() -> impl Iterator<Item = &'static Preset> {
    PRESETS.iter().filter(|preset| preset.library)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdr_29_the_default_is_the_mallet_and_leads_the_library() {
        assert_eq!(DEFAULT, "mallet");
        assert_eq!(library().next().map(|p| p.name), Some(DEFAULT));
        assert_eq!(preset(DEFAULT).map(|p| p.evidence), Some(Evidence::Rule));
    }

    /// C04-T03 lists five library presets; the new ones are proposals until HP-21.
    #[test]
    fn the_library_has_c04_t03_s_five_presets() {
        let names: Vec<_> = library().map(|p| p.name).collect();
        assert_eq!(
            names,
            ["mallet", "clarinet-like", "sine", "square", "soft-pad"]
        );
        for name in ["clarinet-like", "soft-pad"] {
            assert_eq!(preset(name).map(|p| p.evidence), Some(Evidence::Proposal));
        }
    }

    #[test]
    fn names_are_unique() {
        let mut names: Vec<_> = PRESETS.iter().map(|p| p.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), PRESETS.len());
    }
}
