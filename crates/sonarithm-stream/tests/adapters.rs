// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Adapter tests against local loopback servers (B06-T02): every connection stays on
//! 127.0.0.1 or a temporary file.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::io::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use arrow_array::{Array, Float64Array};
use sonarithm_stream::{
    Capacity, Connection, ConnectionState, ConnectionStatus, Consent, Endpoint, Options, connect,
};

/// Waits until the connection has received `rows` rows, at most 60 s, and returns how many it
/// has. A debug build on a busy machine needs over 10 s for the largest file.
fn wait_rows(connection: &Connection, rows: u64) -> u64 {
    let start = Instant::now();
    loop {
        let held = connection
            .read(sonarithm_stream::StreamTable::next_seq)
            .unwrap_or(0);
        if held >= rows || start.elapsed() > Duration::from_secs(60) {
            return held;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// CSV lines that start with the numbers of `range` and all end in `rest`.
fn numbered(range: std::ops::Range<u32>, rest: &str) -> String {
    use std::fmt::Write as _;
    let mut lines = String::new();
    for number in range {
        let _ = writeln!(lines, "{number},{rest}");
    }
    lines
}

fn values(connection: &Connection, field: &str) -> Vec<f64> {
    connection
        .read(|table| {
            let snapshot = table.snapshot();
            let index = snapshot.schema().index_of(field).unwrap();
            snapshot
                .batches()
                .iter()
                .flat_map(|b| {
                    let column = b
                        .column(index)
                        .as_any()
                        .downcast_ref::<Float64Array>()
                        .unwrap();
                    (0..column.len())
                        .map(|i| column.value(i))
                        .collect::<Vec<_>>()
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(feature = "websocket")]
mod websocket {
    use std::net::{TcpListener, TcpStream};

    use serde_json::json;
    use sonarithm_stream::MessageSchema;

    use tungstenite::Message;

    use super::*;

    /// Serves `rounds` connections; each sends `messages` and closes.
    fn server(rounds: usize, messages: Vec<String>) -> (u16, std::thread::JoinHandle<usize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let thread = std::thread::spawn(move || {
            let mut served = 0;
            for _ in 0..rounds {
                let Ok((stream, _)) = listener.accept() else {
                    break;
                };
                let mut socket = tungstenite::accept(stream).unwrap();
                for message in &messages {
                    socket.send(Message::text(message.clone())).unwrap();
                }
                std::thread::sleep(Duration::from_millis(100));
                let _ = socket.close(None);
                let _ = socket.flush();
                served += 1;
            }
            served
        });
        (port, thread)
    }

    #[test]
    fn a_websocket_stream_fills_its_table_and_reconnects() {
        let messages: Vec<String> = (0..5)
            .map(|i| json!({ "t": i, "cpu": i * 10, "note": "x" }).to_string())
            .collect();
        let (port, server) = server(2, messages);
        let endpoint = Endpoint::from_parts(
            "websocket",
            Some(&format!("ws://127.0.0.1:{port}/cpu")),
            None,
            None,
            None,
        )
        .unwrap();
        let mut options = Options::new(Capacity::rows(100));
        options.backoff = Duration::from_millis(50);
        let mut connection = connect(Consent::user_approved(endpoint), options).unwrap();
        // Two rounds of five: the second arrives after the reconnect.
        assert_eq!(wait_rows(&connection, 10), 10);
        assert_eq!(
            &values(&connection, "cpu")[..5],
            [0.0, 10.0, 20.0, 30.0, 40.0]
        );
        connection.stop();
        assert_eq!(connection.status().state, ConnectionState::Stopped);
        assert_eq!(server.join().unwrap(), 2);
    }

    /// C05-T15: the columns are those of the first message, in the order it was sent.
    #[test]
    fn the_columns_come_in_the_order_the_sender_chose() {
        let messages = [
            r#"{"time": 1, "temp": 21.5, "hum": 40}"#,
            r#"{"hum": 41, "temp": 21.6, "time": 2}"#,
        ];
        let (port, server) = server(1, messages.map(str::to_owned).to_vec());
        let endpoint = Endpoint::WebSocket {
            url: format!("ws://127.0.0.1:{port}/"),
        };
        let options = Options::new(Capacity::rows(10));
        let mut connection = connect(Consent::user_approved(endpoint), options).unwrap();
        assert_eq!(wait_rows(&connection, 2), 2);
        connection.stop();
        let names: Vec<String> = connection
            .read(|table| {
                let schema = table.snapshot().schema().clone();
                let fields = schema.fields().iter();
                fields.map(|field| field.name().clone()).collect()
            })
            .unwrap();
        assert_eq!(names, ["time", "temp", "hum"]);
        // A later message in another order fits the same columns.
        assert_eq!(values(&connection, "temp"), [21.5, 21.6]);
        assert_eq!(values(&connection, "hum"), [40.0, 41.0]);
        server.join().unwrap();
    }

    #[test]
    fn a16_no_connection_opens_without_the_users_consent() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let url = format!("ws://127.0.0.1:{port}/");
        // Describing the stream, and asking the user, open nothing.
        let endpoint = Endpoint::from_parts("websocket", Some(&url), None, None, None).unwrap();
        assert!(endpoint.describe().contains(&format!("127.0.0.1:{port}")));
        std::thread::sleep(Duration::from_millis(300));
        assert!(matches!(
            listener.accept(),
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock
        ));
        // Only the consent opens it.
        let _connection = connect(
            Consent::user_approved(endpoint),
            Options::new(Capacity::rows(10)),
        )
        .unwrap();
        let start = Instant::now();
        let accepted = loop {
            match listener.accept() {
                Ok((stream, _)) => break Some(stream),
                Err(_) if start.elapsed() < Duration::from_secs(5) => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break None,
            }
        };
        let _: Option<TcpStream> = accepted;
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the approved connection arrived"
        );
    }

    #[test]
    fn invalid_messages_are_counted_and_the_window_stays_bounded() {
        let mut messages: Vec<String> = (0..20).map(|i| json!({ "v": i }).to_string()).collect();
        messages.insert(3, "not json".to_owned());
        messages.insert(5, json!({ "v": "high" }).to_string());
        let (port, server) = server(1, messages);
        let schema = MessageSchema::from_json_schema(&json!({
            "type": "object", "properties": { "v": { "type": "number" } }, "required": ["v"]
        }))
        .unwrap();
        let endpoint = Endpoint::WebSocket {
            url: format!("ws://127.0.0.1:{port}/"),
        };
        let options = Options::new(Capacity::rows(4)).with_schema(schema);
        let mut connection = connect(Consent::user_approved(endpoint), options).unwrap();
        assert_eq!(wait_rows(&connection, 20), 20);
        connection.stop();
        let status = connection.status();
        // "not json" never becomes a message; the text value fails the schema.
        assert_eq!(status.invalid, 1);
        assert_eq!(connection.read(sonarithm_stream::StreamTable::len), Some(4));
        assert_eq!(values(&connection, "v"), [16.0, 17.0, 18.0, 19.0]);
        server.join().unwrap();
    }
}

#[cfg(feature = "osc")]
#[test]
fn an_osc_stream_reads_packets_sent_to_its_port() {
    use std::net::UdpSocket;

    use rosc::{OscMessage, OscPacket, OscType};

    let probe = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = probe.local_addr().unwrap().port();
    drop(probe);
    let endpoint = Endpoint::Osc { port };
    let mut connection = connect(
        Consent::user_approved(endpoint),
        Options::new(Capacity::rows(100)),
    )
    .unwrap();
    let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
    let start = Instant::now();
    // Send until the listener is up and the rows arrive.
    while connection
        .read(sonarithm_stream::StreamTable::next_seq)
        .unwrap_or(0)
        < 3
        && start.elapsed() < Duration::from_secs(10)
    {
        for value in [1.0_f32, 2.0, 3.0] {
            let packet = OscPacket::Message(OscMessage {
                addr: "/sensor/temp".into(),
                args: vec![OscType::Float(value)],
            });
            sender
                .send_to(
                    &rosc::encoder::encode(&packet).unwrap(),
                    ("127.0.0.1", port),
                )
                .unwrap();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    connection.stop();
    let v0 = values(&connection, "v0");
    assert!(v0.len() >= 3, "{v0:?}");
    assert!(v0.iter().all(|v| [1.0, 2.0, 3.0].contains(v)));
}

/// A file in the system temporary folder, removed on drop.
struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Follows `path` until the reader has reached its end.
fn follow(path: &std::path::Path) -> Connection {
    let endpoint = Endpoint::Tail {
        path: path.to_owned(),
    };
    let connection = connect(
        Consent::user_approved(endpoint),
        Options::new(Capacity::rows(100)),
    )
    .unwrap();
    let start = Instant::now();
    while connection.status().state != ConnectionState::Connected
        && start.elapsed() < Duration::from_secs(5)
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    connection
}

/// A temporary file named after the test, holding `text`.
fn temp_file(name: &str, text: impl AsRef<[u8]>) -> TempFile {
    let file = TempFile(
        std::env::temp_dir().join(format!("sonarithm-stream-{name}-{}", std::process::id())),
    );
    std::fs::write(&file.0, text).unwrap();
    file
}

fn append(path: &std::path::Path, text: impl AsRef<[u8]>) {
    let mut writer = std::fs::OpenOptions::new().append(true).open(path).unwrap();
    writer.write_all(text.as_ref()).unwrap();
    writer.flush().unwrap();
}

/// F-253: a line half written when following starts is read from its beginning once it is
/// finished, never from its middle ("40" from "4,40").
#[test]
fn f_253_a_line_half_written_at_the_start_is_read_whole() {
    let file = temp_file("half-line", "1,10\n4,4");
    let mut connection = follow(&file.0);
    append(&file.0, "0\n5,50\n");
    assert_eq!(wait_rows(&connection, 2), 2);
    connection.stop();
    assert_eq!(values(&connection, "v0"), [4.0, 5.0]);
    assert_eq!(values(&connection, "v1"), [40.0, 50.0]);
}

/// F-253: an empty cell is a missing value of its own column, so the values after it do
/// not move into another one.
#[test]
fn f_253_an_empty_cell_moves_no_other_value() {
    let file = temp_file("empty-cell", "1,10,100\n");
    let mut connection = follow(&file.0);
    append(&file.0, "2,,200\n");
    assert_eq!(wait_rows(&connection, 1), 1);
    connection.stop();
    assert_eq!(values(&connection, "v2"), [200.0]);
    let missing = connection.read(|table| {
        let snapshot = table.snapshot();
        let index = snapshot.schema().index_of("v1").unwrap();
        snapshot.batches()[0].column(index).is_null(0)
    });
    assert_eq!(missing, Some(true));
}

/// The field names of the connection's table, in order.
fn fields(connection: &Connection) -> Vec<String> {
    connection
        .read(|table| {
            let schema = table.schema();
            schema.fields().iter().map(|f| f.name().clone()).collect()
        })
        .unwrap_or_default()
}

/// Waits until the connection's status says what is expected, at most 10 s.
fn wait_status(connection: &Connection, done: impl Fn(&ConnectionStatus) -> bool) -> bool {
    let start = Instant::now();
    while !done(&connection.status()) {
        if start.elapsed() > Duration::from_secs(10) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

/// The rows read to learn the columns reach nothing but the layout: not the stream table,
/// and not the counts either.
#[test]
fn a_followed_csv_has_its_columns_and_none_of_its_old_rows() {
    let old = numbered(0..500, "north,20");
    let file = temp_file("old-rows", format!("t,station,temp\n{old}"));
    let mut connection = follow(&file.0);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        connection.read(sonarithm_stream::StreamTable::next_seq),
        None
    );
    assert_eq!(connection.status().received, 0);
    append(&file.0, "500,south,-3.5\n");
    assert_eq!(wait_rows(&connection, 1), 1);
    connection.stop();
    assert_eq!(fields(&connection), ["t", "station", "temp"]);
    assert_eq!(values(&connection, "t"), [500.0]);
    assert_eq!(values(&connection, "temp"), [-3.5]);
    let status = connection.status();
    assert_eq!(
        (status.received, status.invalid, status.repaired),
        (1, 0, 0)
    );
}

/// A saved spec finds its field again: the header is looked for on every connection.
#[test]
fn a_second_connection_finds_the_same_names() {
    let file = temp_file("twice", "t,temp\n1,20\n");
    for t in 2..4 {
        let mut connection = follow(&file.0);
        append(&file.0, format!("{t},21\n"));
        assert_eq!(wait_rows(&connection, 1), 1);
        connection.stop();
        assert_eq!(fields(&connection), ["t", "temp"]);
        assert_eq!(values(&connection, "t"), [f64::from(t)]);
    }
}

#[test]
fn unreadable_and_changed_lines_are_counted_apart() {
    let file = temp_file("counts", "t,place,temp\n1,a,20\n");
    let mut connection = follow(&file.0);
    append(&file.0, b"2,Caf\xe9,21\n3,b,broken\n4,c,22\n");
    assert_eq!(wait_rows(&connection, 2), 2);
    connection.stop();
    assert_eq!(values(&connection, "t"), [3.0, 4.0]);
    let status = connection.status();
    assert_eq!(
        (status.received, status.invalid, status.repaired),
        (3, 1, 1)
    );
    assert_eq!(status.state, ConnectionState::Stopped);
}

/// F-254: a comma that may be a decimal one gives no number, and the status names the
/// columns, before any row has come and after.
#[test]
fn f_254_columns_with_unsettled_commas_are_named_in_the_status() {
    let file = temp_file("commas", "t;temp;flow\n1;1,234;5\n");
    let mut connection = follow(&file.0);
    assert!(wait_status(&connection, |status| status.unsettled_numbers == ["temp"]));
    append(&file.0, "2;1,235;6,125\n");
    assert_eq!(wait_rows(&connection, 1), 1);
    connection.stop();
    let status = connection.status();
    assert_eq!(status.unsettled_numbers, ["temp", "flow"]);
    assert_eq!((status.invalid, status.repaired), (0, 1));
}

/// Truncated and written again, shorter and longer than what was read before.
#[test]
fn a_truncated_file_is_read_from_its_start() {
    let file = temp_file("truncated", "t,temp\n1,20\n2,21\n3,22\n");
    let mut connection = follow(&file.0);
    append(&file.0, "4,23\n");
    assert_eq!(wait_rows(&connection, 1), 1);
    std::fs::write(&file.0, "t,temp\n5,24\n").unwrap();
    assert_eq!(wait_rows(&connection, 2), 2);
    let longer = numbered(6..40, "25");
    std::fs::write(&file.0, format!("t,temp\n{longer}")).unwrap();
    assert_eq!(wait_rows(&connection, 36), 36);
    connection.stop();
    let expected: Vec<f64> = (4..40).map(f64::from).collect();
    assert_eq!(values(&connection, "t"), expected);
    assert_eq!(connection.status().invalid, 0);
    assert!(!connection.status().columns_changed);
}

/// A log that is renamed and started anew, longer than the old one and with other columns.
/// The old file is read to its end first.
#[test]
fn a_replaced_file_is_followed_and_its_new_columns_are_told() {
    let file = temp_file("replaced", "t,temp\n1,20\n");
    let old = TempFile(file.0.with_extension("old"));
    let mut connection = follow(&file.0);
    append(&file.0, "2,21\n3,2");
    assert_eq!(wait_rows(&connection, 1), 1);
    std::fs::rename(&file.0, &old.0).unwrap();
    append(&old.0, "2\n4,2");
    std::fs::write(&file.0, "humidity,temp,t\n55,24,5\n56,25,6\n57,26,7\n").unwrap();
    assert_eq!(wait_rows(&connection, 5), 5);
    assert!(wait_status(&connection, |status| status.columns_changed));
    connection.stop();
    assert_eq!(fields(&connection), ["t", "temp"]);
    assert_eq!(values(&connection, "t"), [2.0, 3.0, 5.0, 6.0, 7.0]);
    assert_eq!(values(&connection, "temp"), [21.0, 22.0, 24.0, 25.0, 26.0]);
    // The half line the old file ended in.
    assert_eq!(connection.status().invalid, 1);
}

/// More than one read takes (1 MiB), so the rows come in several.
#[test]
fn a_large_new_file_stays_within_the_capacity() {
    let file = temp_file("large", "");
    let mut connection = follow(&file.0);
    let rows = numbered(0..60_000, "1.00000000000000000000");
    assert!(rows.len() > sonarithm_stream::decode::MAX_MESSAGE);
    std::fs::write(&file.0, rows).unwrap();
    assert_eq!(wait_rows(&connection, 60_000), 60_000);
    connection.stop();
    assert_eq!(
        connection.read(sonarithm_stream::StreamTable::len),
        Some(100)
    );
    assert_eq!(connection.status().invalid, 0);
}

#[test]
fn utf_16_text_is_refused_in_words() {
    let file = temp_file("utf-16", b"\xff\xfet\0,\0v\0\n\0");
    let mut connection = connect(
        Consent::user_approved(Endpoint::Tail {
            path: file.0.clone(),
        }),
        Options::new(Capacity::rows(10)),
    )
    .unwrap();
    assert!(wait_status(&connection, |status| status
        .last_error
        .as_ref()
        .is_some_and(|error| error.contains("UTF-16"))));
    connection.stop();
}

#[test]
fn a_followed_file_streams_lines_appended_after_it_started() {
    let file = TempFile(
        std::env::temp_dir().join(format!("sonarithm-stream-tail-{}.log", std::process::id())),
    );
    std::fs::write(&file.0, "100,1000\n").unwrap();
    let mut connection = connect(
        Consent::user_approved(Endpoint::Tail {
            path: file.0.clone(),
        }),
        Options::new(Capacity::rows(100)),
    )
    .unwrap();
    // Let the reader reach the end before appending.
    let start = Instant::now();
    while connection.status().state != ConnectionState::Connected
        && start.elapsed() < Duration::from_secs(5)
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut writer = std::fs::OpenOptions::new()
        .append(true)
        .open(&file.0)
        .unwrap();
    writer
        .write_all(b"1,10\n2,20\n{\"v0\": 3, \"v1\": 30}\n4,4")
        .unwrap();
    writer.flush().unwrap();
    assert_eq!(wait_rows(&connection, 3), 3);
    // The partial last line waits for its newline.
    writer.write_all(b"0\n").unwrap();
    writer.flush().unwrap();
    assert_eq!(wait_rows(&connection, 4), 4);
    connection.stop();
    assert_eq!(values(&connection, "v1"), [10.0, 20.0, 30.0, 40.0]);
}

#[test]
fn pausing_discards_messages_until_resumed() {
    let file = TempFile(
        std::env::temp_dir().join(format!("sonarithm-stream-pause-{}.log", std::process::id())),
    );
    std::fs::write(&file.0, "").unwrap();
    let mut connection = connect(
        Consent::user_approved(Endpoint::Tail {
            path: file.0.clone(),
        }),
        Options::new(Capacity::rows(100)),
    )
    .unwrap();
    let start = Instant::now();
    while connection.status().state != ConnectionState::Connected
        && start.elapsed() < Duration::from_secs(5)
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    connection.pause();
    assert_eq!(connection.status().state, ConnectionState::Paused);
    let mut writer = std::fs::OpenOptions::new()
        .append(true)
        .open(&file.0)
        .unwrap();
    writer.write_all(b"1\n2\n").unwrap();
    writer.flush().unwrap();
    let start = Instant::now();
    while connection.status().discarded < 2 && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    connection.resume();
    writer.write_all(b"3\n").unwrap();
    writer.flush().unwrap();
    assert_eq!(wait_rows(&connection, 1), 1);
    connection.stop();
    assert_eq!(connection.status().discarded, 2);
    assert_eq!(values(&connection, "v0"), [3.0]);
}

#[test]
fn unsupported_and_incomplete_sources_are_refused() {
    let err = Endpoint::from_parts(
        "websocket",
        Some("wss://example.org/feed"),
        None,
        None,
        None,
    )
    .unwrap_err();
    assert!(err.to_string().contains("ws://"));
    assert!(Endpoint::from_parts("osc", None, None, None, None).is_err());
    assert!(Endpoint::from_parts("carrier-pigeon", None, None, None, None).is_err());
    let serial = Endpoint::from_parts("serial", None, Some("COM3@115200"), None, None).unwrap();
    assert_eq!(
        serial,
        Endpoint::Serial {
            port: "COM3".into(),
            baud: 115_200
        }
    );
    #[cfg(not(feature = "serial"))]
    assert!(
        connect(
            Consent::user_approved(serial),
            Options::new(Capacity::rows(1))
        )
        .is_err()
    );
}
