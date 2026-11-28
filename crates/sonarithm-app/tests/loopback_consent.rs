// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! ADR-0012, AGENTS rule 9 (B06-T06): no socket opens before the user's confirmation.
//!
//! This binary connects to 127.0.0.1 on purpose, so `cargo xtask network-deny` leaves
//! `loopback_*` binaries out of its run (it counts every `AF_INET` connection, loopback
//! included); the ordinary test run still runs it.

use std::net::TcpListener;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, NullSink};

fn ok(app: &mut App, request: &Value) -> Value {
    app.dispatch_json(&request.to_string())
        .unwrap_or_else(|err| panic!("{request} failed: {err}"))
}

/// A local listener stands in for a WebSocket server: describing it for the consent
/// prompt (`stream_offer`) makes no connection; only `stream_connect` with that offer's
/// token does.
#[test]
fn adr_0012_no_socket_opens_before_the_consent() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let dir = TempDir::new("consent-socket");
    let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
    let mut app = App::new(config, Arc::new(NullSink)).unwrap();
    let offer = ok(
        &mut app,
        &json!({ "command": "stream_offer",
            "args": { "transport": "websocket", "url": format!("ws://127.0.0.1:{port}/") } }),
    );
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        matches!(listener.accept(), Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock),
        "the offer opened a connection"
    );
    ok(
        &mut app,
        &json!({ "command": "stream_connect", "args": { "token": offer["token"] } }),
    );
    let start = Instant::now();
    loop {
        match listener.accept() {
            Ok(_) => break,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(
                    start.elapsed() < Duration::from_secs(5),
                    "no connection after the consent"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => panic!("{e}"),
        }
    }
}
