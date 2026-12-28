// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Live output to other programs (C04-T09; ADR-0017 "Live output", ADR-0012): nothing opens
//! without a person's explicit choice. A stand-in takes the place of the MIDI ports and the
//! sockets, so no test touches either.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::net::UdpSocket;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonarithm_app::ipc::{Event, IpcError, LiveOutputEnd, LiveOutputKind, LiveOutputTarget};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink, OutputOpener};
use sonarithm_axonote_live::{LiveError, LiveOutput, OscSink, Sinks};

#[derive(Default)]
struct Record {
    listed: usize,
    opened: Vec<LiveOutputTarget>,
    notes: usize,
}

/// Whether an OSC packet starts a note of the track `t`, whose pitch is the data. The ticks and
/// the reference tone are notes of tracks of their own.
fn is_data_note(packet: &[u8]) -> bool {
    packet.starts_with(b"/sonarithm/v1/t/note")
}

struct Recorder(Arc<Mutex<Record>>);

impl LiveOutput for Recorder {
    fn osc(&mut self, packet: &[u8]) -> Result<(), LiveError> {
        self.0.lock().unwrap().notes += usize::from(is_data_note(packet));
        Ok(())
    }

    fn midi(&mut self, message: &[u8; 3]) -> Result<(), LiveError> {
        self.0.lock().unwrap().notes += usize::from(message[0] & 0xF0 == 0x90);
        Ok(())
    }
}

struct Harness {
    app: App,
    sink: CollectingSink,
    record: Arc<Mutex<Record>>,
    dir: TempDir,
}

const ADDRESS: &str = "192.168.1.20:9000";
const PORT: &str = "My synthesizer";

impl Harness {
    fn new(label: &str) -> Self {
        let dir = TempDir::new(label);
        let sink = CollectingSink::new();
        let record = Arc::new(Mutex::new(Record::default()));
        let (listed, sending) = (Arc::clone(&record), Arc::clone(&record));
        let opener = OutputOpener::new(
            move || {
                listed.lock().unwrap().listed += 1;
                Ok(vec![PORT.to_owned()])
            },
            move |target, _consent| {
                sending.lock().unwrap().opened.push(target.clone());
                Ok(Box::new(Recorder(Arc::clone(&sending))))
            },
        );
        let config = AppConfig::new(dir.path().join("config"))
            .with_audio(AudioOutput::null())
            .with_output_opener(opener);
        let app = App::new(config, Arc::new(sink.clone())).unwrap();
        Self {
            app,
            sink,
            record,
            dir,
        }
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    fn compile(&mut self) {
        self.sound(&spec(&json!({ "kind": "inline", "values": [
            { "x": 0, "y": 1.0 }, { "x": 1, "y": 2.0 }, { "x": 2, "y": 1.5 }
        ] })));
    }

    /// Sets `spec` and compiles it, as Apply does.
    fn sound(&mut self, spec: &Value) {
        self.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
        self.make();
    }

    fn make(&mut self) {
        let report = self.ok(&json!({ "command": "compile" }));
        assert_eq!(report["ok"], true, "{report}");
    }

    fn offer(&mut self, target: &Value) -> Value {
        self.ok(&json!({ "command": "live_output_offer", "args": { "target": target } }))
    }

    fn open(&mut self, token: &Value) -> Result<Value, IpcError> {
        self.send(&json!({ "command": "live_output_open", "args": { "token": token } }))
    }

    fn start(&mut self, target: &Value) {
        let token = self.offer(target)["token"].clone();
        self.open(&token).unwrap();
    }

    /// The kinds of the outputs that are open.
    fn sending(&mut self) -> Vec<String> {
        let reply = self.ok(&json!({ "command": "live_outputs", "args": { "ports": false } }));
        let outputs = reply["outputs"].as_array().unwrap();
        let kind = |output: &Value| output["target"]["kind"].as_str().unwrap().to_owned();
        outputs.iter().map(kind).collect()
    }

    /// Opens a CSV file of `rows` and gives its dataset's ID.
    fn data(&mut self, name: &str, rows: &str) -> String {
        let path = self.dir.path().join(name);
        std::fs::write(&path, format!("x,y\n{rows}")).unwrap();
        let reply = self.ok(&json!({ "command": "dataset_open", "args": { "path": path } }));
        reply["id"].as_str().unwrap().to_owned()
    }

    fn opened(&self) -> usize {
        self.record.lock().unwrap().opened.len()
    }

    fn notes(&self) -> usize {
        self.record.lock().unwrap().notes
    }

    fn wait(&self, what: &str, done: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < Duration::from_secs(10), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn spec(source: &Value) -> Value {
    json!({
        "specVersion": "0.4",
        "data": { "source": source },
        "substrate": { "time": { "field": "x" } },
        "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "y" } } }]
    })
}

fn osc() -> Value {
    json!({ "kind": "osc", "address": ADDRESS })
}

fn midi() -> Value {
    json!({ "kind": "midi", "port": 0, "name": PORT })
}

/// ADR-0012, AGENTS rule 9: describing, compiling and playing open nothing; the token of the
/// newest offer opens one output, once.
#[test]
fn adr_0012_only_the_token_of_the_newest_offer_opens_an_output_and_once() {
    let mut h = Harness::new("output-consent");
    h.compile();
    h.ok(&json!({ "command": "transport_play" }));
    h.ok(&json!({ "command": "transport_stop" }));
    let first = h.offer(&osc());
    assert_eq!(first["network"], true);
    assert_eq!(first["target"], osc());
    let second = h.offer(&midi());
    assert_eq!(second["network"], false);
    assert_eq!(h.opened(), 0, "an offer opens nothing");
    let void = h.open(&first["token"]).unwrap_err();
    assert_eq!(void.code, "SNR-APP-111");
    assert_eq!(h.opened(), 0, "an older offer is void");
    let open = h.open(&second["token"]).unwrap();
    assert_eq!(
        open["outputs"],
        json!([{ "target": midi(), "network": false }])
    );
    assert_eq!(h.opened(), 1);
    h.ok(&json!({ "command": "live_output_close", "args": { "kind": null } }));
    assert_eq!(h.open(&second["token"]).unwrap_err().code, "SNR-APP-111");
    assert_eq!(h.opened(), 1, "a token works once");
    let wrong = h.send(&json!({ "command": "live_output_offer",
        "args": { "target": { "kind": "osc", "address": "example.com:9000" } } }));
    assert_eq!(wrong.unwrap_err().code, "SNR-APP-110");
}

/// The MIDI service is asked only when somebody wants the list.
#[test]
fn adr_0012_the_ports_are_listed_only_when_they_are_asked_for() {
    let mut h = Harness::new("output-ports");
    let open = h.ok(&json!({ "command": "live_outputs", "args": { "ports": false } }));
    assert_eq!(
        (&open["outputs"], &open["ports"]),
        (&json!([]), &Value::Null)
    );
    assert_eq!(h.record.lock().unwrap().listed, 0);
    let ports = h.ok(&json!({ "command": "live_outputs", "args": { "ports": true } }));
    assert_eq!(ports["ports"], json!([PORT]));
    assert_eq!(h.opened(), 0);
}

/// ADR-0012: not one note of the other data arrives. A real receiver on loopback stands for the
/// computer on the network.
#[test]
fn adr_0012_no_note_of_other_data_arrives_at_the_receiver() {
    let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
    receiver
        .set_read_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    let to = receiver.local_addr().unwrap().to_string();
    let dir = TempDir::new("output-receiver");
    let opener = OutputOpener::new(
        || Ok(Vec::new()),
        move |_, consent| {
            let mut sinks = Sinks::default();
            sinks.osc = Some(OscSink::open(&to, consent)?);
            Ok(Box::new(sinks))
        },
    );
    let config = AppConfig::new(dir.path().join("config"))
        .with_audio(AudioOutput::null())
        .with_output_opener(opener);
    let sink = CollectingSink::new();
    let app = App::new(config, Arc::new(sink.clone())).unwrap();
    let record = Arc::new(Mutex::new(Record::default()));
    let mut h = Harness {
        app,
        sink,
        record,
        dir,
    };
    // The packets that arrived, and how many of them are notes of the data.
    let arrived = || {
        let (mut packets, mut notes, mut buffer) = (0, 0, [0_u8; 1024]);
        while let Ok((n, _)) = receiver.recv_from(&mut buffer) {
            packets += 1;
            notes += usize::from(is_data_note(&buffer[..n]));
        }
        (packets, notes)
    };
    let play_to_the_end = |h: &mut Harness| {
        let ends = |h: &Harness| {
            let events = h.sink.events();
            let end = |e: &&Event| matches!(e, Event::PlaybackFinished { .. });
            events.iter().filter(end).count()
        };
        let before = ends(h);
        h.ok(&json!({ "command": "transport_play" }));
        h.wait("the end", |h| ends(h) > before);
    };
    let first = h.data("a.csv", "1,1\n2,2\n3,3\n");
    let second = h.data("b.csv", "1,9\n2,8\n3,7\n");
    h.sound(&spec(&dataset(&first)));
    h.start(&osc());
    play_to_the_end(&mut h);
    assert_eq!(arrived().1, 3, "the agreed data");
    h.sound(&spec(&dataset(&second)));
    play_to_the_end(&mut h);
    assert_eq!(arrived(), (0, 0), "the other data");
}

/// The notes of a Score go out while it plays, also with sonification off, and not before.
#[test]
fn c04_t09_the_notes_go_out_while_the_sound_plays() {
    let mut h = Harness::new("output-notes");
    h.compile();
    h.start(&osc());
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(h.notes(), 0, "nothing plays yet");
    h.ok(&json!({ "command": "modality_toggle", "args": { "modality": "sonification" } }));
    h.ok(&json!({ "command": "transport_play" }));
    h.wait("the three notes", |h| h.notes() == 3);
    h.wait("the end", |h| {
        let events = h.sink.events();
        events
            .iter()
            .any(|e| matches!(e, Event::PlaybackFinished { .. }))
    });
    assert_eq!(h.notes(), 3, "each once");
}

fn dataset(id: &str) -> Value {
    json!({ "kind": "dataset", "id": id })
}

/// ADR-0012: what goes over the network was agreed for the data that sounded then. A Score of
/// other data ends it, however that data came: by a spec edited by hand, or by Undo.
#[test]
fn adr_0012_a_score_of_other_data_ends_sending_over_the_network() {
    let mut h = Harness::new("output-other-data");
    let first = h.data("a.csv", "1,1\n2,2\n3,3\n");
    h.sound(&spec(&dataset(&first)));
    h.start(&osc());
    h.start(&midi());
    // Another file is only opened: what is sent is still the first one's.
    let second = h.data("b.csv", "1,9\n2,8\n3,7\n");
    assert_eq!(h.sending(), ["midi", "osc"]);

    // The same data with another mapping, and with another filter.
    let mut same = spec(&dataset(&first));
    same["tracks"][0]["channels"]["pitch"]["polarity"] = json!("negative");
    h.sound(&same);
    same["transform"] = json!([{ "op": "filter", "expr": "x > 1" }]);
    h.sound(&same);
    assert_eq!(h.sending(), ["midi", "osc"]);

    // By a spec that was edited by hand. MIDI stays on this computer, so it goes on.
    let before = h.notes();
    h.sound(&spec(&dataset(&second)));
    assert_eq!(h.sending(), ["midi"]);
    assert_eq!(h.notes(), before);

    // By Undo: agreed for the second file, and the edit of the first one comes back.
    h.start(&osc());
    h.ok(&json!({ "command": "history_undo" }));
    assert_eq!(h.sending(), ["midi", "osc"], "nothing is made of it yet");
    h.make();
    assert_eq!(h.sending(), ["midi"]);
}

/// Closing the data that sounds ends it too, and closing other data does not.
#[test]
fn adr_0012_closing_the_data_that_sounds_ends_sending_over_the_network() {
    let mut h = Harness::new("output-close-data");
    let first = h.data("a.csv", "1,1\n2,2\n3,3\n");
    let second = h.data("b.csv", "1,9\n2,8\n3,7\n");
    h.sound(&spec(&dataset(&first)));
    h.start(&osc());
    h.ok(&json!({ "command": "dataset_close", "args": { "id": second } }));
    assert_eq!(h.sending(), ["osc"]);
    h.ok(&json!({ "command": "dataset_close", "args": { "id": first } }));
    assert_eq!(h.sending(), [""; 0]);
}

/// Agreed before anything was compiled: the first Score is what is sent, and the next of other
/// data is not.
#[test]
fn adr_0012_the_first_score_after_the_choice_counts_as_agreed() {
    let mut h = Harness::new("output-first");
    let first = h.data("a.csv", "1,1\n2,2\n3,3\n");
    let second = h.data("b.csv", "1,9\n2,8\n3,7\n");
    h.start(&osc());
    h.sound(&spec(&dataset(&first)));
    assert_eq!(h.sending(), ["osc"]);
    h.sound(&spec(&dataset(&second)));
    assert_eq!(h.sending(), [""; 0]);
}

/// Another project closes the outputs and says so; where they sent to is in no event, no
/// setting and no project.
#[test]
fn adr_0012_another_project_ends_the_outputs_and_nothing_keeps_the_address() {
    let mut h = Harness::new("output-project");
    h.compile();
    h.start(&osc());
    h.start(&midi());
    let project = h.dir.path().join("a.sonarithm");
    h.ok(&json!({ "command": "project_save_as",
        "args": { "path": project, "embedData": true } }));
    let waiting = h.offer(&osc())["token"].clone();
    h.ok(&json!({ "command": "project_new" }));
    let left = h.ok(&json!({ "command": "live_outputs", "args": { "ports": false } }));
    assert_eq!(left["outputs"], json!([]));
    assert_eq!(h.open(&waiting).unwrap_err().code, "SNR-APP-111");
    let ended: Vec<_> = h
        .sink
        .events()
        .into_iter()
        .filter_map(|event| match event {
            Event::LiveOutputClosed { kind, reason, .. } => Some((kind, reason)),
            _ => None,
        })
        .collect();
    assert_eq!(
        ended,
        [
            (LiveOutputKind::Midi, LiveOutputEnd::OtherData),
            (LiveOutputKind::Osc, LiveOutputEnd::OtherData)
        ]
    );
    h.wait("it is said", |h| {
        let said = |text: &str| {
            h.sink.events().iter().any(
                |event| matches!(event, Event::Announcement(info) if info.speech.contains(text)),
            )
        };
        said("MIDI output stopped") && said("OSC output stopped")
    });
    // Opening the project again opens nothing.
    let opened = h.opened();
    h.ok(&json!({ "command": "project_open", "args": { "path": project } }));
    assert_eq!(h.opened(), opened);
    let events = format!("{:?}", h.sink.events());
    let settings = h.ok(&json!({ "command": "settings_get" })).to_string();
    let spec = h.ok(&json!({ "command": "spec_get" })).to_string();
    for (what, text) in [("events", events), ("settings", settings), ("spec", spec)] {
        assert!(!text.contains("192.168.1.20"), "{what}");
        assert!(!text.contains(PORT), "{what}");
    }
}
