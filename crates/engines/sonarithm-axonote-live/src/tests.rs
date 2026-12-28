// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

#![allow(clippy::panic, clippy::unwrap_used, reason = "unit tests")]

use sonarithm_core::ids::EngineId;
use sonarithm_core::score::{
    InstrumentRef, Mode, Note, ScoreEvent, ScoreHeader, ScoreTrack, SpecVersion, TrackRole,
};
use sonarithm_core::units::Cents;

use super::*;

/// Records what a [`LivePlayer`] sends.
#[derive(Default)]
struct Recorder {
    osc: Vec<Vec<u8>>,
    midi: Vec<[u8; 3]>,
}

impl LiveOutput for Recorder {
    fn osc(&mut self, packet: &[u8]) -> Result<(), LiveError> {
        self.osc.push(packet.to_vec());
        Ok(())
    }

    fn midi(&mut self, message: &[u8; 3]) -> Result<(), LiveError> {
        self.midi.push(*message);
        Ok(())
    }
}

fn score(notes: &[(f64, f64)]) -> Score {
    let mut header = ScoreHeader::new(SpecVersion::V0_2, Mode::Presentation, 0);
    header.duration = Seconds(10.0);
    let mut score = Score::new(header);
    let mut track = ScoreTrack::new(
        TrackId::new("t"),
        TrackRole::Data,
        EngineId::from_static("numisona"),
        InstrumentRef("mallet".to_owned()),
    );
    track.events = notes
        .iter()
        .map(|&(t, dur)| ScoreEvent::Note(Note::new(Seconds(t), Seconds(dur), Cents(0.0))))
        .collect();
    score.tracks = vec![track];
    score
}

fn contains(packet: &[u8], part: &[u8]) -> bool {
    packet.windows(part.len()).any(|window| window == part)
}

fn note_ons(midi: &[[u8; 3]]) -> usize {
    midi.iter().filter(|m| m[0] & 0xF0 == 0x90).count()
}

/// Messages go out as the position passes their time, never before; pausing sends notes
/// off; a jump is a seek.
#[test]
fn c04_t06_messages_follow_the_transport() {
    let mut player = LivePlayer::for_score(&score(&[(0.0, 0.5), (1.0, 0.5), (2.0, 0.5)])).unwrap();
    let mut out = Recorder::default();
    let step = Seconds(0.5);
    player.advance(Seconds(0.1), true, step, &mut out).unwrap();
    assert_eq!(note_ons(&out.midi), 1, "only the first note is due");
    player.advance(Seconds(0.6), true, step, &mut out).unwrap();
    player.advance(Seconds(1.05), true, step, &mut out).unwrap();
    assert_eq!(note_ons(&out.midi), 2);
    let before = out.midi.len();
    player
        .advance(Seconds(1.05), false, step, &mut out)
        .unwrap();
    assert!(
        out.midi[before..].iter().all(|m| m[1] == 123),
        "pause: all notes off"
    );
    // A jump back to the start replays the first note.
    player.advance(Seconds(0.0), true, step, &mut out).unwrap();
    player.advance(Seconds(0.1), true, step, &mut out).unwrap();
    assert_eq!(note_ons(&out.midi), 3);
    player.stop(&mut out).unwrap();
}

/// A compiled Score with 16 notes at once is refused before anything plays; a stream's
/// Score steals and warns once per track per session (SDR-10, never silently).
#[test]
fn sdr_10_too_many_notes_are_refused_or_warned_once() {
    let crowd: Vec<(f64, f64)> = (0..16).map(|i| (f64::from(i) * 0.01, 1.0)).collect();
    let Err(refused) = LivePlayer::for_score(&score(&crowd)) else {
        panic!("16 notes at once must be refused");
    };
    assert_eq!(refused.code.as_str(), "SNR-ENG-520");
    // OSC has no such limit: every note goes out, and nothing over MIDI.
    let mut out = Recorder::default();
    LivePlayer::for_osc(&score(&crowd))
        .advance(Seconds(0.4), true, Seconds(0.5), &mut out)
        .unwrap();
    let notes = out.osc.iter().filter(|p| contains(p, b"/t/note"));
    assert_eq!(notes.count(), 16);
    assert_eq!(note_ons(&out.midi), 0);
    let mut stream = LivePlayer::for_stream(&score(&crowd));
    let first = stream.warnings();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].code.as_str(), "SNR-ENG-540");
    assert!(stream.warnings().is_empty(), "once per track per session");
}

/// ADR-0012: a destination is an address as typed; a host name is refused, so no name is
/// ever looked up.
#[cfg(feature = "osc")]
#[test]
fn adr_0012_destinations_are_addresses_and_never_looked_up() {
    assert!(parse_destination("127.0.0.1:9000").is_ok());
    assert!(parse_destination("[::1]:9000").is_ok());
    assert_eq!(
        parse_destination("localhost:57120").unwrap(),
        SocketAddr::from((Ipv4Addr::LOCALHOST, 57_120))
    );
    assert!(matches!(
        parse_destination("example.com:9000"),
        Err(LiveError::Destination(_))
    ));
    assert!(matches!(
        parse_destination("9000"),
        Err(LiveError::Destination(_))
    ));
}

/// C04-T06 Done: OSC reaches a socket the test bound on loopback, after consent.
#[cfg(feature = "osc")]
#[test]
fn c04_t06_osc_reaches_a_loopback_receiver_after_consent() {
    let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
    receiver
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    let destination = receiver.local_addr().unwrap().to_string();
    let sink = OscSink::open(&destination, Consent::from_user_action()).unwrap();
    assert!(sink.is_loopback());
    let mut sinks = Sinks {
        osc: Some(sink),
        ..Sinks::default()
    };
    let mut player = LivePlayer::for_score(&score(&[(0.0, 0.5)])).unwrap();
    player
        .advance(Seconds(0.0), true, Seconds(0.5), &mut sinks)
        .unwrap();
    let mut buffer = [0_u8; 1024];
    let mut addresses = Vec::new();
    for _ in 0..2 {
        let (n, _) = receiver.recv_from(&mut buffer).unwrap();
        let (_, packet) = rosc::decoder::decode_udp(&buffer[..n]).unwrap();
        if let rosc::OscPacket::Message(message) = packet {
            addresses.push(message.addr);
        }
    }
    assert_eq!(
        addresses,
        ["/sonarithm/v1/transport", "/sonarithm/v1/t/note"]
    );
}

/// ADR-0012 (C04-T09): what a host needs for its question is read from the text alone: whether
/// it is this computer, and whether it is one computer at all.
#[cfg(feature = "osc")]
#[test]
fn adr_0012_a_destination_says_whom_it_reaches_before_anything_opens() {
    for (text, here, one) in [
        ("127.0.0.1:57120", true, true),
        ("127.9.9.9:57120", true, true),
        ("localhost:57120", true, true),
        ("[::1]:57120", true, true),
        ("[::ffff:127.0.0.1]:57120", true, true),
        ("[::ffff:127.1.2.3]:57120", true, true),
        // Not this computer, however alike they look.
        ("128.0.0.1:57120", false, true),
        ("10.127.0.1:57120", false, true),
        ("[::2]:57120", false, true),
        ("[::ffff:192.168.1.20]:57120", false, true),
        ("192.168.1.20:9000", false, true),
        ("[fe80::1]:9000", false, true),
        // Port 0, no address, and many computers.
        ("127.0.0.1:0", true, false),
        ("0.0.0.0:9000", false, false),
        ("[::]:9000", false, false),
        ("224.0.0.1:9000", false, false),
        ("[ff02::1]:9000", false, false),
        ("[::ffff:224.0.0.1]:9000", false, false),
        ("[::ffff:0.0.0.0]:9000", false, false),
        ("255.255.255.255:9000", false, false),
        ("[::ffff:255.255.255.255]:9000", false, false),
    ] {
        let destination = Destination::parse(text).unwrap();
        assert_eq!(destination.is_loopback(), here, "{text}");
        assert_eq!(destination.is_one_receiver(), one, "{text}");
    }
    let shown = Destination::parse("localhost:57120").unwrap();
    assert_eq!(shown.to_string(), "127.0.0.1:57120");
}

/// C04-T09: the sound here can start before the other program does. Packets to a port where
/// nobody listens are no error, and a program that comes later gets the next ones.
#[cfg(feature = "osc")]
#[test]
fn c04_t09_osc_goes_on_while_nobody_listens_yet() {
    let taken = UdpSocket::bind("127.0.0.1:0").unwrap();
    let destination = taken.local_addr().unwrap();
    drop(taken);
    let sink = OscSink::open(&destination.to_string(), Consent::from_user_action()).unwrap();
    for _ in 0..5 {
        sink.send(b"/nobody\0").unwrap();
        // The system's answer to a packet needs a moment.
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let receiver = UdpSocket::bind(destination).unwrap();
    receiver
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    sink.send(b"/late\0\0\0").unwrap();
    let mut buffer = [0_u8; 64];
    let (n, _) = receiver.recv_from(&mut buffer).unwrap();
    assert!(contains(&buffer[..n], b"/late"));
}

/// ADR-0012 (C04-T09): an address that stands for a whole network cannot always be told from
/// its text. The option to send there is never set, so the system refuses it. Loopback's own
/// broadcast address shows it on Linux; Windows takes that one like any other of loopback.
#[cfg(all(feature = "osc", target_os = "linux"))]
#[test]
fn adr_0012_the_system_refuses_the_broadcast_address_of_a_network() {
    let refused = OscSink::open("127.255.255.255:9000", Consent::from_user_action());
    assert!(matches!(refused, Err(LiveError::NotAllowed)));
}
