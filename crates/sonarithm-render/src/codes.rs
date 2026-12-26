// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The `SNR-RENDER` diagnostic codes. 001–009: plan building (05 §5). A released code is
//! never reused (coding-standards §4.2).

use sonarithm_core::codes::{Area, CodeInfo, CodeStatus, CodeTable, validate};
use sonarithm_core::diagnostic::Severity;

/// A track or note names an instrument preset the renderer does not have.
pub const UNKNOWN_INSTRUMENT: CodeInfo = CodeInfo {
    code: "SNR-RENDER-001",
    severity: Severity::Warning,
    summary: "Unknown instrument preset",
    help: "Use one of the presets mallet, sine, square, triangle, saw, clarinet-like or \
           soft-pad, or a name the spec defines in `instruments`. A render refuses an unknown \
           name and writes nothing; live playback in the app plays the mallet, the default \
           timbre, and says so.",
    rules: &["SDR-29"],
    status: CodeStatus::Active,
};

/// An instrument's path is relative and the host has no folder to read it from (C04-T04): a
/// spec built from text or a dict. The render refuses, so it never plays another instrument
/// than the spec names.
pub const INSTRUMENT_NO_FOLDER: CodeInfo = CodeInfo {
    code: "SNR-RENDER-002",
    severity: Severity::Error,
    summary: "An instrument file has no folder to be read from",
    help: "Give the folder the instrument's `path` is relative to: `base_dir` in Python's \
           `Spec.from_dict` and `Spec.from_json`, `Spec::with_base_dir` in Rust, or load the \
           spec from its file. In the app, save the project. Nothing is read from the \
           program's working folder, and no other instrument is played instead.",
    rules: &[],
    status: CodeStatus::Active,
};

/// Every `SNR-RENDER` code, in ascending order.
pub const CODES: CodeTable = CodeTable {
    area: Area::Render,
    owner: "sonarithm-render",
    codes: &[UNKNOWN_INSTRUMENT, INSTRUMENT_NO_FOLDER],
};

const _: () = assert!(validate(&CODES).is_ok(), "invalid SNR-RENDER code table");
