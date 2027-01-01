// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

#![allow(clippy::panic, clippy::unwrap_used, reason = "unit tests")]

use std::sync::Mutex;

use sonarithm_core::ids::{EngineId, TrackId};
use sonarithm_core::score::{
    InstrumentRef, Mode, Note, ScoreEvent, ScoreHeader, ScoreTrack, SpecVersion, TrackRole,
};
use sonarithm_core::units::Cents;

use super::*;

/// What a stand-in for the ports and sockets was asked for.
#[derive(Default)]
struct Record {
    opened: Vec<LiveOutputTarget>,
    notes: usize,
    offs: usize,
    packets: Vec<Vec<u8>>,
    broken: bool,
}

type Shared = Arc<Mutex<Record>>;

struct Recorder(Shared);

impl LiveOutput for Recorder {
    fn osc(&mut self, packet: &[u8]) -> Result<(), LiveError> {
        let mut record = self.0.lock().unwrap();
        if record.broken {
            return Err(LiveError::Io("192.168.1.20 is gone".to_owned()));
        }
        record.packets.push(packet.to_vec());
        Ok(())
    }

    fn midi(&mut self, message: &[u8; 3]) -> Result<(), LiveError> {
        let mut record = self.0.lock().unwrap();
        if record.broken {
            return Err(LiveError::NoPort("My synthesizer".to_owned()));
        }
        record.notes += usize::from(message[0] & 0xF0 == 0x90);
        record.offs += usize::from(message[0] & 0xF0 == 0xB0 && message[1] == 123);
        Ok(())
    }
}

/// An opener whose outputs only write down what they get, one record for each kind.
fn recording(midi: &Shared, osc: &Shared) -> Opener {
    let (midi, osc) = (Arc::clone(midi), Arc::clone(osc));
    Opener::new(
        || Ok(vec!["My synthesizer".to_owned()]),
        move |target, _consent| {
            let record = match target.kind() {
                LiveOutputKind::Midi => &midi,
                LiveOutputKind::Osc => &osc,
            };
            record.lock().unwrap().opened.push(target.clone());
            Ok(Box::new(Recorder(Arc::clone(record))))
        },
    )
}

fn midi() -> LiveOutputInfo {
    describe(LiveOutputTarget::Midi {
        port: 0,
        name: "My synthesizer".to_owned(),
    })
    .unwrap()
}

fn osc() -> LiveOutputInfo {
    describe(LiveOutputTarget::Osc {
        address: "127.0.0.1:57120".to_owned(),
    })
    .unwrap()
}

/// `count` notes of one second, `apart` seconds from each other.
fn score(count: u32, apart: f64) -> Score {
    let mut header = ScoreHeader::new(SpecVersion::V0_2, Mode::Analysis, 0);
    header.duration = Seconds(60.0);
    let mut score = Score::new(header);
    let mut track = ScoreTrack::new(
        TrackId::new("t"),
        TrackRole::Data,
        EngineId::from_static("numisona"),
        InstrumentRef("mallet".to_owned()),
    );
    track.events = (0..count)
        .map(|i| {
            let at = Seconds(f64::from(i) * apart);
            ScoreEvent::Note(Note::new(at, Seconds(1.0), Cents(0.0)))
        })
        .collect();
    score.tracks = vec![track];
    score
}

fn playing(position: f64) -> Follow {
    Follow::Playing {
        position,
        speed: 1.0,
    }
}

/// ADR-0012: the question gets the address as it was understood, and whether it is another
/// computer; an address of no computer or of many is refused, and a name is not looked up.
#[test]
fn adr_0012_an_address_is_described_from_its_text_alone() {
    let of = |address: &str| {
        describe(LiveOutputTarget::Osc {
            address: address.to_owned(),
        })
    };
    let here = of(" localhost:57120 ").unwrap();
    assert!(!here.network);
    assert_eq!(
        here.target,
        LiveOutputTarget::Osc {
            address: "127.0.0.1:57120".to_owned()
        }
    );
    assert!(of("192.168.1.20:9000").unwrap().network);
    for wrong in [
        "",
        "9000",
        "127.0.0.1",
        "example.com:9000",
        "127.0.0.1:0",
        "0.0.0.0:9000",
        "224.0.0.1:9000",
        "255.255.255.255:9000",
    ] {
        assert_eq!(of(wrong).unwrap_err().code, "SNR-APP-110", "{wrong}");
    }
}

/// The notes go out while it plays and at no other time, and pause and stop end those that
/// sound.
#[test]
fn c04_t09_notes_go_out_only_while_it_plays() {
    let (synth, other) = (Shared::default(), Shared::default());
    let opener = recording(&synth, &other);
    let mut outputs = LiveOutputs::default();
    let score = score(4, 2.0);
    outputs.open(&opener, midi(), Some(&score)).unwrap();
    for now in [Follow::Stopped, Follow::Paused { position: 0.0 }] {
        assert_eq!(outputs.follow(now), []);
    }
    assert_eq!(synth.lock().unwrap().notes, 0, "nothing plays");
    outputs.follow(playing(0.0));
    outputs.follow(playing(0.3));
    assert_eq!(synth.lock().unwrap().notes, 1);
    let offs = synth.lock().unwrap().offs;
    outputs.follow(Follow::Paused { position: 0.3 });
    let paused = synth.lock().unwrap().offs;
    assert!(paused > offs, "a pause ends the note that sounds");
    outputs.follow(playing(0.3));
    outputs.follow(Follow::Stopped);
    let stopped = synth.lock().unwrap().offs;
    assert!(stopped > paused);
    // Told once, not every 10 ms.
    outputs.follow(Follow::Stopped);
    assert_eq!(synth.lock().unwrap().offs, stopped);
    outputs.follow(playing(0.0));
    assert_eq!(synth.lock().unwrap().notes, 2);
}

/// A note that sounds in the other program is ended whatever ends the sending: its Stop, other
/// data, another Score, or one that MIDI cannot play. Otherwise it would sound on for ever.
#[test]
fn c04_t09_nothing_leaves_a_note_sounding_in_the_other_program() {
    type Way = fn(&mut LiveOutputs);
    let ways: [(&str, Way); 5] = [
        ("stop", |outputs| outputs.close(Some(LiveOutputKind::Midi))),
        ("stop all", |outputs| outputs.close(None)),
        ("other data", |outputs| {
            outputs.end_other_data(true);
        }),
        ("another Score", |outputs| {
            outputs.load(Some(&score(4, 2.0)));
        }),
        ("too many notes", |outputs| {
            outputs.load(Some(&score(16, 0.01)));
        }),
    ];
    for (name, way) in ways {
        let (synth, other) = (Shared::default(), Shared::default());
        let opener = recording(&synth, &other);
        let mut outputs = LiveOutputs::default();
        outputs.open(&opener, midi(), Some(&score(4, 2.0))).unwrap();
        outputs.follow(playing(0.0));
        outputs.follow(playing(0.3));
        assert_eq!(synth.lock().unwrap().notes, 1, "{name}: it sounds");
        // Read just before, since a start and a jump end notes too.
        let before = synth.lock().unwrap().offs;
        way(&mut outputs);
        assert!(synth.lock().unwrap().offs > before, "{name}");
    }
}

/// Two outputs at once, one of each kind; a second one of a kind is refused and opens nothing.
#[test]
fn c04_t09_there_is_one_output_of_each_kind() {
    let (synth, other) = (Shared::default(), Shared::default());
    let opener = recording(&synth, &other);
    let mut outputs = LiveOutputs::default();
    outputs.open(&opener, osc(), None).unwrap();
    outputs.open(&opener, midi(), None).unwrap();
    assert_eq!(outputs.list(), [midi(), osc()]);
    for again in [midi(), osc()] {
        let refused = outputs.open(&opener, again, None).unwrap_err();
        assert_eq!(refused.code, "SNR-APP-111");
    }
    assert_eq!(synth.lock().unwrap().opened.len(), 1);
    assert_eq!(other.lock().unwrap().opened.len(), 1);
    outputs.close(Some(LiveOutputKind::Midi));
    assert_eq!(outputs.list(), [osc()]);
    outputs.close(None);
    assert_eq!(outputs.list(), []);
}

/// One that breaks off is closed and reported once, without where it sent to; the other one
/// goes on.
#[test]
fn c04_t09_one_that_breaks_off_leaves_the_other_alone() {
    let (synth, other) = (Shared::default(), Shared::default());
    let opener = recording(&synth, &other);
    let mut outputs = LiveOutputs::default();
    let score = score(4, 2.0);
    outputs.open(&opener, midi(), Some(&score)).unwrap();
    outputs.open(&opener, osc(), Some(&score)).unwrap();
    outputs.follow(playing(0.0));
    synth.lock().unwrap().broken = true;
    let before = other.lock().unwrap().packets.len();
    let ended = outputs.follow(playing(2.1));
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].kind, LiveOutputKind::Midi);
    assert_eq!(ended[0].reason, LiveOutputEnd::Failed);
    assert_eq!(ended[0].error.code, "SNR-APP-111");
    let text = format!("{:?}", ended[0]);
    assert!(!text.contains("synthesizer"), "{text}");
    assert_eq!(outputs.follow(playing(2.2)), [], "reported once");
    assert_eq!(outputs.list(), [osc()]);
    assert!(other.lock().unwrap().packets.len() > before);
}

/// SDR-10: MIDI has a channel for each of 15 notes. A Score with more opens no port, and one
/// that is loaded later ends the MIDI output with the reason. OSC has no such limit.
#[test]
fn sdr_10_a_score_with_too_many_notes_ends_midi_alone() {
    let (synth, other) = (Shared::default(), Shared::default());
    let opener = recording(&synth, &other);
    let mut outputs = LiveOutputs::default();
    let crowd = score(16, 0.01);
    let refused = outputs.open(&opener, midi(), Some(&crowd)).unwrap_err();
    assert_eq!(refused.code, "SNR-ENG-520");
    assert!(
        synth.lock().unwrap().opened.is_empty(),
        "no port was opened"
    );
    outputs.open(&opener, midi(), None).unwrap();
    outputs.open(&opener, osc(), None).unwrap();
    let ended = outputs.load(Some(&crowd));
    assert_eq!(ended.len(), 1);
    assert_eq!(
        (ended[0].kind, ended[0].reason),
        (LiveOutputKind::Midi, LiveOutputEnd::TooManyNotes)
    );
    assert_eq!(ended[0].error.code, "SNR-ENG-520");
    assert_eq!(outputs.list(), [osc()]);
    outputs.follow(playing(0.0));
    assert_ne!(other.lock().unwrap().packets.len(), 0);
}

/// Without a Score, as while a live stream is heard, nothing is sent.
#[test]
fn c04_t09_nothing_is_sent_without_a_compiled_score() {
    let (synth, other) = (Shared::default(), Shared::default());
    let opener = recording(&synth, &other);
    let mut outputs = LiveOutputs::default();
    outputs.open(&opener, osc(), Some(&score(4, 0.1))).unwrap();
    outputs.load(None);
    outputs.follow(playing(0.0));
    outputs.follow(playing(0.3));
    assert_eq!(other.lock().unwrap().packets.len(), 0);
}

/// Another project closes them all; other data in the same one only what goes over the network.
#[test]
fn adr_0012_other_data_ends_the_outputs_that_were_agreed_for_the_old() {
    let (synth, other) = (Shared::default(), Shared::default());
    let opener = recording(&synth, &other);
    let away = describe(LiveOutputTarget::Osc {
        address: "192.168.1.20:9000".to_owned(),
    })
    .unwrap();
    for (receiver, stay) in [(away.clone(), vec![midi()]), (osc(), vec![midi(), osc()])] {
        let mut outputs = LiveOutputs::default();
        outputs.open(&opener, midi(), None).unwrap();
        outputs.open(&opener, receiver, None).unwrap();
        let ended = outputs.end_other_data(false);
        assert_eq!(ended.len(), 2 - stay.len());
        assert!(ended.iter().all(|e| e.reason == LiveOutputEnd::OtherData));
        assert_eq!(outputs.list(), stay);
        let rest = outputs.end_other_data(true);
        assert_eq!(rest.len(), stay.len());
        assert_eq!(outputs.list(), []);
    }
}
