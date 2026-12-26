// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Fuzzes the line decoder (serial ports) and the reader of followed files: JSON lines,
//! separated numbers and CSV by the importer's rules (B06-T02).
//!
//! The input is one line for the decoder. For followed files its first byte picks the
//! options and what happens between the pieces, its second one cuts the rest into the lines
//! the file had before and the bytes that are added, in two pieces.

#![no_main]

use libfuzzer_sys::fuzz_target;
use sonarithm_stream::decode::{self, Received};
use sonarithm_stream::tail::Lines;
use sonarithm_stream::{CsvOptions, MessageSchema};

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data)
        && let Ok(message) = decode::line(text)
    {
        for value in message.values() {
            if let Some(number) = value.as_f64() {
                assert!(number.is_finite());
            }
        }
        if let Ok(schema) = MessageSchema::infer(&message) {
            let _ = decode::row(&message, &schema);
        }
    }
    follow(data);
});

fn follow(data: &[u8]) {
    let [switches, cut, file @ ..] = data else {
        return;
    };
    let mut options = CsvOptions::new();
    if switches & 1 != 0 {
        options = options.with_decimal_comma();
    }
    if switches & 2 != 0 {
        options = options.with_header(switches & 4 != 0);
    }
    if switches & 8 != 0 {
        options = options.with_encoding("windows-1252");
    }
    if switches & 33 == 32 {
        options = options.with_thousands_comma();
    }
    let (old, new) = file.split_at(file.len() * usize::from(*cut) / 256);
    let (first, second) = new.split_at(new.len() / 2);
    let mut lines = Lines::new(options, None);
    lines.seed(old);
    let mut fields = None;
    // What was in the file before is never a row.
    let start = lines.take();
    assert!(start.messages.is_empty());
    check(&start, &mut fields);
    lines.push(first);
    check(&lines.take(), &mut fields);
    if switches & 16 != 0 {
        lines.restart();
    }
    lines.push(second);
    check(&lines.take(), &mut fields);
    lines.restart();
    check(&lines.take(), &mut fields);
}

/// Every message fits the fields the stream was given, whatever file it came from.
fn check(received: &Received, fields: &mut Option<Vec<String>>) {
    if fields.is_none() {
        *fields = received
            .fields
            .as_ref()
            .map(|fields| fields.iter().map(|(name, _)| name.clone()).collect());
    }
    for message in &received.messages {
        for value in message.object.values() {
            if let Some(number) = value.as_f64() {
                assert!(number.is_finite());
            }
        }
        // Only rows of a CSV file are repaired, and only JSON lines tell no fields.
        if message.repaired
            && let Some(fields) = fields
        {
            assert!(message.object.keys().all(|name| fields.contains(name)));
        }
    }
}
