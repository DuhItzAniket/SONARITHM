// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! AXONOTE's diagnostic codes, in its block of the shared `SNR-ENG` area:
//! `SNR-ENG-500` to `SNR-ENG-599` (coding-standards §4.2).
//!
//! 500–519 quantization; 520–539 instruments (520–524 `SoundFont` playback, C04-T04);
//! 540–559 MIDI; 560–579 OSC; 580–599 reserved. A released code is never reused.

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

/// A `SoundFont` track has more notes sounding at once than the `SoundFont` voices can play
/// (C04-T04). Each sounding note takes a MIDI channel of its own, so its pitch stays
/// continuous through pitch bend (SDR-10); 15 channels are free (channel 10 is percussion).
/// A note is never dropped or stolen silently, so the compile fails instead.
pub const SOUNDFONT_POLYPHONY: CodeInfo = CodeInfo {
    code: "SNR-ENG-520",
    severity: Severity::Error,
    summary: "Too many notes at once for MIDI-channel playback",
    help: "A SoundFont instrument plays at most 15 notes at once on one track, and live MIDI \
           output at most 15 across the Score, so every pitch keeps a MIDI channel of its own \
           and stays continuous (SDR-10). Shorten the notes, slow the pace, or use a built-in \
           preset for this track.",
    rules: &["SDR-10"],
    status: CodeStatus::Active,
};

/// The bytes of a `SoundFont` file could not be read as SF2 (C04-T04). The file is untrusted
/// input (12 §6), so anything malformed is refused, never played in part.
pub const SOUNDFONT_UNREADABLE: CodeInfo = CodeInfo {
    code: "SNR-ENG-521",
    severity: Severity::Error,
    summary: "The SoundFont file cannot be read",
    help: "The file is not a SoundFont 2 (SF2) file, or it is damaged or truncated. \
           Compressed SoundFont 3 (SF3) files are not supported. Check the instrument's \
           `path`, or export the SoundFont again as SF2.",
    rules: &[],
    status: CodeStatus::Active,
};

/// A `SoundFont` file exceeds one of AXONOTE's loading budgets (C04-T04, 12 §6).
pub const SOUNDFONT_BUDGET: CodeInfo = CodeInfo {
    code: "SNR-ENG-522",
    severity: Severity::Error,
    summary: "The SoundFont file is too large",
    help: "The file is larger, or has more presets, instruments, zones or samples, than \
           SONARITHM loads. The message names the limit. Use a smaller SoundFont, or one \
           with only the presets you need.",
    rules: &[],
    status: CodeStatus::Active,
};

/// Retired (C04-T11): `SoundFont` voices play their glides themselves. Until then a compile
/// warned with this code and a file render was refused with it (ADR-0014 amendments
/// 2026-12-26 and 2026-12-27).
pub const SOUNDFONT_GLIDES: CodeInfo = CodeInfo {
    code: "SNR-ENG-523",
    severity: Severity::Warning,
    summary: "A SoundFont track has glides (no longer reported)",
    help: "Retired: SoundFont instruments play their glides themselves.",
    rules: &["SDR-29"],
    status: CodeStatus::Retired,
};

/// The `SoundFont` file has no preset at the instrument's bank and program (C04-T04).
/// Synthesizers commonly fall back to another preset; AXONOTE refuses instead, so the
/// instrument never sounds different from what the spec names.
pub const SOUNDFONT_NO_PRESET: CodeInfo = CodeInfo {
    code: "SNR-ENG-524",
    severity: Severity::Error,
    summary: "The SoundFont has no preset at this bank and program",
    help: "Set the instrument's `bank` and `program` to a preset the file has; the message \
           lists the first few. Both default to 0.",
    rules: &[],
    status: CodeStatus::Active,
};

/// A track with glides plays a `SoundFont` preset that fades out by itself (C04-T11): it
/// decays to silence like a piano, or its sample has no loop. A glide is one held note, so
/// the rest of a long one is silent, and that part of the data is not heard. Known only once
/// the file is read, so hosts report it when they prepare the instrument, and renders carry it
/// in their diagnostics.
pub const SOUNDFONT_GLIDE_FADES: CodeInfo = CodeInfo {
    code: "SNR-ENG-525",
    severity: Severity::Warning,
    summary: "A glide can fall silent on this SoundFont instrument",
    help: "The instrument fades out while a note is held, as a piano does, and a glide is one \
           held note. Choose a preset that keeps sounding, such as strings or an organ, use \
           notes on this track (`\"mark\": \"tone\"`), or use a built-in preset.",
    rules: &[],
    status: CodeStatus::Active,
};

/// Live MIDI output released a sounding note early to make room for a new one (C04-T06):
/// on a live or monitoring stream, which cannot be checked before it plays, more than 15
/// notes sounded at once. Reported once per track per session, never silently.
pub const LIVE_MIDI_STOLE: CodeInfo = CodeInfo {
    code: "SNR-ENG-540",
    severity: Severity::Warning,
    summary: "Live MIDI output released a note early",
    help: "One MIDI port has 15 channels for notes, one per sounding note so each pitch stays \
           continuous (SDR-10). More notes sounded at once, so the oldest was released. Slow \
           the stream's pace or shorten its notes.",
    rules: &["SDR-10"],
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
        SOUNDFONT_POLYPHONY,
        SOUNDFONT_UNREADABLE,
        SOUNDFONT_BUDGET,
        SOUNDFONT_GLIDES,
        SOUNDFONT_NO_PRESET,
        SOUNDFONT_GLIDE_FADES,
        LIVE_MIDI_STOLE,
    ],
};

const _: () = assert!(validate(&CODES).is_ok(), "invalid AXONOTE code table");
