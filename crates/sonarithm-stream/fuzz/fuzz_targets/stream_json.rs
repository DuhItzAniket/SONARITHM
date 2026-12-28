// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Fuzzes the JSON message decoder (WebSocket and MQTT payloads): decoding, schema
//! inference and row building must never panic (B06-T02).

#![no_main]

use libfuzzer_sys::fuzz_target;
use sonarithm_stream::{MessageSchema, RowBuffer, decode};

fuzz_target!(|data: &[u8]| {
    let Ok(message) = decode::json_message(data) else {
        return;
    };
    // Every name once, in the order sent; the fields are the same as in name order.
    assert_eq!(message.names.len(), message.object.len());
    let inferred = MessageSchema::infer(&message.object);
    let Ok(schema) = MessageSchema::from_message(&message) else {
        assert!(inferred.is_err());
        return;
    };
    let mut fields = schema.fields().to_vec();
    let mut by_name = inferred.unwrap().fields().to_vec();
    fields.sort();
    by_name.sort();
    assert_eq!(fields, by_name);
    let mut buffer = RowBuffer::new(schema.clone());
    if let Ok(row) = decode::row(&message.object, &schema) {
        let _ = buffer.push(row);
        let _ = buffer.take();
    }
});
