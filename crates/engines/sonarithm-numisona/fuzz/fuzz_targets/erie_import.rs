// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Fuzzes the Erie importer (C05-T10): every document either imports or fails with an
//! `ImportError`. An import has at least one spec, each spec has the shape of a SONARITHM
//! spec, and every report entry has a JSON pointer.

#![no_main]

use libfuzzer_sys::fuzz_target;
use sonarithm_numisona::import::erie;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(import) = erie::import(text) else {
        return;
    };
    assert!(!import.specs.is_empty(), "an import without a spec");
    for spec in &import.specs {
        let json = serde_json::to_string(spec).expect("a spec is JSON");
        if let Err(diagnostics) = sonarithm_spec::parse(&json) {
            panic!("not the shape of a spec: {diagnostics:?}\n{json}");
        }
    }
    for entry in import.report.entries() {
        assert!(entry.pointer.is_empty() || entry.pointer.starts_with('/'));
    }
});
