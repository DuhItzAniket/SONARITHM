// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Live streams through the app core (B06-T05; A11Y-16, ADR-0012): a stream opens only
//! with an approved offer, its notices are spoken, rate-limited, paused, hidden and
//! stopped on request, and errors are spoken whatever the stream's state. The streams
//! follow local files, so nothing touches the network (B01-T06's harness checks).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonarithm_app::ipc::{AnnouncementClass, AnnouncementInfo, Event, IpcError};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

struct Harness {
    app: App,
    sink: CollectingSink,
    dir: TempDir,
}

impl Harness {
    fn new(label: &str) -> Self {
        let dir = TempDir::new(label);
        let sink = CollectingSink::new();
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let app = App::new(config, Arc::new(sink.clone())).unwrap();
        Self { app, sink, dir }
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    /// Offers a stream that follows `path` and connects it; the stream list after.
    fn follow(&mut self, path: &Path) -> Value {
        let offer = self.ok(&json!({ "command": "stream_offer",
            "args": { "transport": "tail", "path": path } }));
        self.ok(&json!({ "command": "stream_connect", "args": { "token": offer["token"] } }))
    }

    /// Waits up to 3 s for an announcement that `matches`.
    fn announcement(
        &self,
        matches: impl Fn(&AnnouncementInfo) -> bool,
    ) -> Option<AnnouncementInfo> {
        let start = Instant::now();
        loop {
            let found = self
                .sink
                .events()
                .into_iter()
                .find_map(|event| match event {
                    Event::Announcement(info) if matches(&info) => Some(info),
                    _ => None,
                });
            if found.is_some() || start.elapsed() > Duration::from_secs(3) {
                return found;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn a11y_16_a_stream_opens_only_with_an_approved_offer() {
    let mut h = Harness::new("offer");
    let none = h.send(&json!({ "command": "stream_connect", "args": { "token": 1 } }));
    assert_eq!(none.unwrap_err().code, "SNR-APP-072");
    let file = h.dir.path().join("sensor.csv");
    std::fs::write(&file, "").unwrap();
    let offer = h.ok(&json!({ "command": "stream_offer",
        "args": { "transport": "tail", "path": file } }));
    assert_eq!(offer["reply"], "stream_offer");
    assert_eq!(offer["transport"], "tail");
    assert_eq!(
        offer["target"], "sensor.csv",
        "the file alone (ADR-0017 §7)"
    );
    let listed = h.ok(&json!({ "command": "stream_list" }));
    assert_eq!(listed["streams"], json!([]), "an offer opens nothing");
    let token = offer["token"].clone();
    let opened = h.ok(&json!({ "command": "stream_connect", "args": { "token": token } }));
    assert_eq!(opened["streams"][0]["id"], "s1");
    assert_eq!(opened["streams"][0]["target"], "sensor.csv");
    let again = h.send(&json!({ "command": "stream_connect", "args": { "token": token } }));
    assert_eq!(
        again.unwrap_err().code,
        "SNR-APP-072",
        "one approval, one connection"
    );
    let bad = h.send(&json!({ "command": "stream_offer",
        "args": { "transport": "tail", "path": "relative.csv" } }));
    assert_eq!(bad.unwrap_err().code, "SNR-APP-071");
}

#[test]
fn a11y_16_stream_notices_can_be_hidden_paused_resumed_and_stopped() {
    let mut h = Harness::new("controls");
    let file = h.dir.path().join("sensor.csv");
    std::fs::write(&file, "").unwrap();
    h.follow(&file);
    let connected = h
        .announcement(|info| info.class == AnnouncementClass::Stream)
        .unwrap();
    assert_eq!(connected.speech, "sensor.csv connected");
    assert!(!connected.assertive);

    let hidden = h.ok(&json!({ "command": "stream_hide", "args": { "id": "s1" } }));
    assert_eq!(hidden["streams"][0]["notices"], "hidden");
    let paused = h.ok(&json!({ "command": "stream_pause", "args": { "id": "s1" } }));
    assert_eq!(paused["streams"][0]["notices"], "paused");
    let resumed = h.ok(&json!({ "command": "stream_resume", "args": { "id": "s1" } }));
    assert_eq!(resumed["streams"][0]["notices"], "active");
    let stopped = h.ok(&json!({ "command": "stream_stop", "args": { "id": "s1" } }));
    assert_eq!(stopped["streams"], json!([]));
    let gone = h.send(&json!({ "command": "stream_pause", "args": { "id": "s1" } }));
    assert_eq!(gone.unwrap_err().code, "SNR-APP-070");
}

#[test]
fn a11y_16_errors_are_spoken_even_from_a_hidden_stream() {
    let mut h = Harness::new("errors");
    let missing = h.dir.path().join("not-yet.csv");
    h.follow(&missing);
    h.ok(&json!({ "command": "stream_hide", "args": { "id": "s1" } }));
    let error = h
        .announcement(|info| info.assertive)
        .unwrap_or_else(|| panic!("no error announced: {:?}", h.sink.events()));
    assert!(error.speech.starts_with("not-yet.csv error: "), "{error:?}");
    assert!(
        !error.speech.contains(&*h.dir.path().to_string_lossy()),
        "no folder in the text: {error:?}"
    );
}

/// Keyboard §9.1, 07 SONOTRACE: a hidden stream's notices are in the log and are not spoken.
/// The stream connects while it is hidden, because its file only appears then.
#[test]
fn a11y_24_a_hidden_streams_notices_are_logged_and_not_spoken() {
    let mut h = Harness::new("hidden");
    let file = h.dir.path().join("later.csv");
    h.follow(&file);
    h.ok(&json!({ "command": "stream_hide", "args": { "id": "s1" } }));
    let error = h.announcement(|info| info.assertive).unwrap();
    assert!(!error.muted, "errors are always spoken: {error:?}");
    std::fs::write(&file, "").unwrap();
    let connected = h
        .announcement(|info| info.speech == "later.csv connected")
        .unwrap_or_else(|| panic!("not in the log: {:?}", h.sink.events()));
    assert!(connected.muted, "{connected:?}");
}

/// ADR-0012, AGENTS rule 9 (B06-T06): no connection is attempted before the user's
/// confirmation. A recording connector stands in for the network: describing sources for
/// the consent prompt (`stream_offer`) never calls it, and `stream_connect` calls it
/// exactly once per approved offer. It opens nothing, so no network is touched.
#[test]
fn adr_0012_no_connection_is_attempted_before_the_consent() {
    use std::sync::Mutex;

    use sonarithm_app::StreamConnector;

    let calls: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = Arc::clone(&calls);
    let connector = StreamConnector::new(move |consent, _options| {
        seen.lock().unwrap().push(consent.endpoint().describe());
        Err(sonarithm_stream::StreamError::Source(
            "recorded, never opened".to_owned(),
        ))
    });
    let dir = TempDir::new("consent-record");
    let config = AppConfig::new(dir.path().join("config"))
        .with_audio(AudioOutput::null())
        .with_stream_connector(connector);
    let mut app = App::new(config, Arc::new(CollectingSink::new())).unwrap();
    let mut send = |request: Value| app.dispatch_json(&request.to_string());
    let file = dir.path().join("sensor.csv");
    std::fs::write(&file, "").unwrap();
    let mut tokens = Vec::new();
    for args in [
        json!({ "transport": "websocket", "url": "ws://192.0.2.1:9/" }),
        json!({ "transport": "osc", "port": "9000" }),
        json!({ "transport": "tail", "path": file }),
    ] {
        let offer = send(json!({ "command": "stream_offer", "args": args })).unwrap();
        tokens.push(offer["token"].clone());
    }
    assert!(
        calls.lock().unwrap().is_empty(),
        "an offer attempted a connection: {:?}",
        calls.lock().unwrap()
    );
    // The user approves the first one: one call, for that endpoint only.
    let failed = send(json!({ "command": "stream_connect", "args": { "token": tokens[0] } }));
    assert_eq!(failed.unwrap_err().code, "SNR-APP-072");
    assert_eq!(calls.lock().unwrap().len(), 1);
    assert!(calls.lock().unwrap()[0].contains("192.0.2.1"));
    // A used token is refused before any connection is attempted.
    let again = send(json!({ "command": "stream_connect", "args": { "token": tokens[0] } }));
    assert_eq!(again.unwrap_err().code, "SNR-APP-072");
    assert_eq!(calls.lock().unwrap().len(), 1, "one approval, one attempt");
}

/// ADR-0012, AGENTS rule 9 (B06-T06 review): resolving a network path such as
/// `\\203.0.113.5\share\log.csv` opens a session with that host, so `stream_offer` reads the
/// path's text only. A recording resolver stands in for the filesystem: the offer never
/// calls it, and names the host for the prompt; only `stream_connect` resolves, once,
/// before any connection.
#[test]
fn adr_0012_an_offer_touches_no_filesystem_and_names_a_network_host() {
    use std::path::PathBuf;
    use std::sync::Mutex;

    use sonarithm_app::StreamConnector;

    let resolved: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
    let connected: Arc<Mutex<u32>> = Arc::default();
    let (seen, opened) = (Arc::clone(&resolved), Arc::clone(&connected));
    let connector = StreamConnector::new(move |_consent, _options| {
        *opened.lock().unwrap() += 1;
        Err(sonarithm_stream::StreamError::Source(
            "recorded, never opened".to_owned(),
        ))
    })
    .with_resolver(move |path| {
        seen.lock().unwrap().push(path.to_path_buf());
        Err(std::io::Error::from(std::io::ErrorKind::NotFound))
    });
    let dir = TempDir::new("consent-resolve");
    let config = AppConfig::new(dir.path().join("config"))
        .with_audio(AudioOutput::null())
        .with_stream_connector(connector);
    let mut app = App::new(config, Arc::new(CollectingSink::new())).unwrap();
    let mut send = |request: Value| app.dispatch_json(&request.to_string());
    // A network path where `\\` starts one (Windows); elsewhere an absolute path whose
    // folder does not exist, which an offer that looked at the disk would refuse.
    let (path, host) = if cfg!(windows) {
        (r"\\203.0.113.5\share\log.csv", json!("203.0.113.5"))
    } else {
        ("/nonexistent-sonarithm-folder/log.csv", Value::Null)
    };
    let offer =
        send(json!({ "command": "stream_offer", "args": { "transport": "tail", "path": path } }))
            .unwrap();
    assert_eq!(
        offer["target"], "log.csv",
        "the file alone, never its folders"
    );
    assert_eq!(offer["host"], host);
    assert!(
        resolved.lock().unwrap().is_empty(),
        "the offer resolved the path"
    );
    // Confirmed: resolved once, and the unresolvable path connects to nothing.
    let refused = send(json!({ "command": "stream_connect", "args": { "token": offer["token"] } }));
    assert_eq!(refused.unwrap_err().code, "SNR-APP-071");
    assert_eq!(resolved.lock().unwrap().len(), 1);
    assert_eq!(*connected.lock().unwrap(), 0);
    // A local file names no host.
    let local = dir.path().join("sensor.csv");
    let offer =
        send(json!({ "command": "stream_offer", "args": { "transport": "tail", "path": local } }))
            .unwrap();
    assert_eq!(offer["host"], Value::Null);
}

/// B06-T06 review: `stream_set` sets pause and hide in one call, so resuming a hidden
/// stream keeps it hidden throughout, and both off resumes it.
#[test]
fn a11y_16_pause_and_hide_are_set_together() {
    let mut h = Harness::new("stream-set");
    let file = h.dir.path().join("sensor.csv");
    std::fs::write(&file, "").unwrap();
    let id = h.follow(&file)["streams"][0]["id"].clone();
    let state = |reply: Value| {
        let stream = reply["streams"][0].clone();
        (stream["connection"].clone(), stream["notices"].clone())
    };
    let set = |h: &mut Harness, paused: bool, hidden: bool| {
        h.send(&json!({ "command": "stream_set", "args": { "id": id, "paused": paused, "hidden": hidden } }))
            .unwrap()
    };
    let (_, notices) = state(set(&mut h, true, true));
    assert_eq!(notices, "hidden");
    let (connection, notices) = state(set(&mut h, false, true));
    assert_ne!(connection, "paused");
    assert_eq!(notices, "hidden", "resuming kept the hide");
    let (_, notices) = state(set(&mut h, true, false));
    assert_eq!(notices, "paused");
    let (connection, notices) = state(set(&mut h, false, false));
    assert_ne!(connection, "paused");
    assert_eq!(notices, "active");
}

/// F-254: numbers in a followed file that could be read two ways are told once, by column.
#[test]
fn f_254_a_followed_files_unsettled_numbers_are_said_once() {
    let mut h = Harness::new("stream-numbers");
    let file = h.dir.path().join("sensor.csv");
    std::fs::write(&file, "t;temp;flow\n1;1,234;5\n").unwrap();
    h.follow(&file);
    let said = |info: &AnnouncementInfo| info.speech.contains("could mean 1234 or 1.234");
    let info = h.announcement(said).expect("the numbers are named");
    assert!(info.speech.starts_with("sensor.csv"), "{}", info.speech);
    assert!(
        info.speech.contains("numbers in temp such as"),
        "{}",
        info.speech
    );
    let more = "t;temp;flow\n1;1,234;5\n2;1,235;6,125\n";
    std::fs::write(&file, more).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    let events = h.sink.events();
    let times = events
        .iter()
        .filter(|event| matches!(event, Event::Announcement(info) if said(info)))
        .count();
    assert_eq!(times, 1);
}

/// A followed file that starts anew with other columns is told once, as an error, so it is
/// never dropped. What the file held before following started reaches no event at all.
#[test]
fn a_followed_files_new_columns_are_said_once_and_its_old_rows_never() {
    let mut h = Harness::new("stream-columns");
    let file = h.dir.path().join("sensor.csv");
    std::fs::write(&file, "t,station,temp\n1,oldstation,20\n").unwrap();
    h.follow(&file);
    let start = Instant::now();
    while h.ok(&json!({ "command": "stream_list" }))["streams"][0]["connection"] != "connected"
        && start.elapsed() < Duration::from_secs(5)
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    let said = |info: &AnnouncementInfo| info.speech.contains("columns have changed");
    std::fs::write(&file, "t,humidity\n2,55\n").unwrap();
    let info = h.announcement(said).expect("the change is said");
    assert!(info.speech.starts_with("sensor.csv"), "{}", info.speech);
    std::fs::write(&file, "t,pressure\n3,1013\n4,1014\n").unwrap();
    std::thread::sleep(Duration::from_secs(1));
    let events = h.sink.events();
    let times = events
        .iter()
        .filter(|event| matches!(event, Event::Announcement(info) if said(info)))
        .count();
    assert_eq!(times, 1);
    assert!(!format!("{events:?}").contains("oldstation"));
}
