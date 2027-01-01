// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

#![allow(clippy::panic, clippy::unwrap_used, reason = "unit tests")]

use sonarithm_core::ids::EngineId;
use sonarithm_core::score::{
    Breakpoint, Glide, InstrumentRef, Mode, Note, ScoreEvent, ScoreHeader, ScoreTrack, SpecVersion,
    TrackRole,
};
use sonarithm_core::units::{Cents, Db, Pan};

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

/// What one MIDI channel was told last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Channel {
    key: Option<u8>,
    /// 14 bits each.
    bend: u16,
    volume: u16,
    pan: u16,
}

/// What a MIDI synthesizer with a bend range of 2 semitones makes of the messages, and what an
/// OSC receiver that keeps to the how-to makes of the packets: the slots that sound.
#[derive(Debug, Default)]
struct Receiver {
    channels: [Channel; 16],
    slots: BTreeSet<i32>,
}

impl Receiver {
    /// The channels that sound.
    fn sounding(&self) -> Vec<Channel> {
        let sounds = |channel: &&Channel| channel.key.is_some();
        self.channels.iter().filter(sounds).copied().collect()
    }

    /// The pitch of the only note that sounds, in cents from A4.
    fn cents(&self) -> f64 {
        let [channel] = self.sounding()[..] else {
            panic!("one note sounds: {self:?}");
        };
        let key = f64::from(channel.key.unwrap()) - 69.0;
        100.0 * (key + 2.0 * (f64::from(channel.bend) - 8_192.0) / 8_192.0)
    }
}

impl LiveOutput for Receiver {
    fn osc(&mut self, packet: &[u8]) -> Result<(), LiveError> {
        let (_, packet) = rosc::decoder::decode_udp(packet).unwrap();
        let rosc::OscPacket::Message(message) = packet else {
            panic!("one message");
        };
        let what = message.addr.rsplit('/').next().unwrap();
        match (what, &message.args[0]) {
            ("note" | "glide", rosc::OscType::Int(slot)) => {
                self.slots.insert(*slot);
            }
            ("off", rosc::OscType::Int(slot)) => {
                self.slots.remove(slot);
            }
            ("transport", _) => self.slots.clear(),
            _ => {}
        }
        Ok(())
    }

    fn midi(&mut self, &[status, a, b]: &[u8; 3]) -> Result<(), LiveError> {
        let channel = &mut self.channels[usize::from(status & 0x0F)];
        let set = |value: &mut u16, high: bool| {
            let seven = u16::from(b);
            *value = if high {
                (seven << 7) | (*value & 0x7F)
            } else {
                (*value & !0x7F) | seven
            };
        };
        match (status & 0xF0, a) {
            (0x90, _) => {
                assert_eq!(channel.key.replace(a), None, "no note is cut off");
            }
            (0x80, _) => assert_eq!(channel.key.take(), Some(a), "it sounds"),
            (0xE0, _) => channel.bend = (u16::from(b) << 7) | u16::from(a),
            (0xB0, 123) => channel.key = None,
            (0xB0, 7) => set(&mut channel.volume, true),
            (0xB0, 39) => set(&mut channel.volume, false),
            (0xB0, 10) => set(&mut channel.pan, true),
            (0xB0, 42) => set(&mut channel.pan, false),
            _ => {}
        }
        Ok(())
    }
}

/// A Score with one glide through `(time, cents, gain in dB, pan)`.
fn glide(points: &[(f64, f64, f64, f64)]) -> Score {
    let curve: Vec<Breakpoint> = points
        .iter()
        .map(|&(t, cents, gain, pan)| {
            let mut point = Breakpoint::new(Seconds(t), Cents(cents));
            point.gain = Db(gain);
            point.pan = Pan::clamped(pan);
            point
        })
        .collect();
    let mut score = score(&[]);
    let (start, end) = (curve[0].t, curve[curve.len() - 1].t);
    score.tracks[0].events = vec![ScoreEvent::Glide(Glide::new(start, end, curve))];
    score
}

/// Plays on from `from` to `to` in steps of 10 ms, as a host does.
fn play(player: &mut LivePlayer, from: f64, to: f64, out: &mut dyn LiveOutput) {
    let mut position = from;
    while position < to {
        player
            .advance(Seconds(position), true, Seconds(0.5), out)
            .unwrap();
        position += 0.01;
    }
}

/// F-334: a glide that never leaves ±2 semitones sounds on after Pause and Play, and after a
/// seek into it, at the pitch of its last point. It ends when it should.
#[test]
fn f_334_a_glide_sounds_on_after_a_pause_and_a_seek() {
    let score = glide(&[
        (0.0, 0.0, 0.0, 0.0),
        (1.0, 50.0, 0.0, 0.0),
        (2.0, 100.0, 0.0, 0.0),
        (4.0, 100.0, 0.0, 0.0),
    ]);
    let mut player = LivePlayer::for_score(&score).unwrap();
    let mut out = Receiver::default();
    let step = Seconds(0.5);
    play(&mut player, 0.0, 1.2, &mut out);
    assert!((out.cents() - 50.0).abs() < 0.02);

    player.advance(Seconds(1.2), false, step, &mut out).unwrap();
    assert!(out.sounding().is_empty() && out.slots.is_empty(), "paused");
    player.advance(Seconds(1.2), true, step, &mut out).unwrap();
    assert!((out.cents() - 50.0).abs() < 0.02, "{out:?}");
    assert_eq!(out.slots.len(), 1, "OSC too, at once");

    // Back to before its second point, and on past its third, both as seeks.
    player.advance(Seconds(0.5), true, step, &mut out).unwrap();
    assert!(out.cents().abs() < 0.02, "{out:?}");
    player.advance(Seconds(3.0), true, step, &mut out).unwrap();
    assert!((out.cents() - 100.0).abs() < 0.02, "{out:?}");
    assert_eq!(out.slots.len(), 1);

    play(&mut player, 3.0, 4.1, &mut out);
    assert!(out.sounding().is_empty() && out.slots.is_empty(), "ended");
    player.advance(Seconds(4.1), false, step, &mut out).unwrap();
    player.advance(Seconds(4.1), true, step, &mut out).unwrap();
    assert!(out.sounding().is_empty(), "and not started again");
}

/// F-334: a note that began before the pause is not started again, as with a `SoundFont`, and a
/// host that opens the output in the middle of a glide hears it at once.
#[test]
fn f_334_only_glides_are_started_again() {
    let step = Seconds(0.5);
    let mut player = LivePlayer::for_score(&score(&[(0.0, 2.0)])).unwrap();
    let mut out = Receiver::default();
    play(&mut player, 0.0, 1.0, &mut out);
    assert_eq!(out.sounding().len(), 1);
    player.advance(Seconds(1.0), false, step, &mut out).unwrap();
    play(&mut player, 1.0, 2.5, &mut out);
    assert!(out.sounding().is_empty() && out.slots.is_empty());

    let late = glide(&[(0.0, 0.0, 0.0, 0.0), (9.0, 100.0, 0.0, 0.0)]);
    let mut player = LivePlayer::for_score(&late).unwrap();
    player.advance(Seconds(5.0), true, step, &mut out).unwrap();
    assert_eq!((out.sounding().len(), out.slots.len()), (1, 1));
}

/// F-331: the loudness and the position of a glide follow its points, also where its pitch
/// stands still, and a glide whose levels stand still sends the bend alone.
#[test]
fn f_331_loudness_and_position_follow_a_glide() {
    let points = [
        (0.0, 0.0, 0.0, -1.0),
        (1.0, 0.0, -12.0, -1.0),
        (2.0, 50.0, -12.0, 0.5),
        // Past the bend range: a new onset.
        (3.0, 900.0, -6.0, 1.0),
        (4.0, 950.0, -6.0, 1.0),
        (5.0, 950.0, -6.0, 1.0),
    ];
    let mut player = LivePlayer::for_score(&glide(&points)).unwrap();
    let mut out = Receiver::default();
    for &(at, cents, gain, pan) in &points[..5] {
        play(&mut player, at, at + 0.95, &mut out);
        assert!((out.cents() - cents).abs() < 0.02, "{at} s: {out:?}");
        let channel = out.sounding()[0];
        // General MIDI squares the channel volume.
        let heard = 40.0 * (f64::from(channel.volume) / 16_383.0).log10();
        assert!((heard - gain).abs() < 0.01, "{at} s: {heard} dB");
        let heard = f64::from(channel.pan) / 8_192.0 - 1.0;
        assert!((heard - pan).abs() < 0.001, "{at} s: {heard}");
    }

    let steady = glide(&[
        (0.0, 0.0, -3.0, 0.2),
        (1.0, 50.0, -3.0, 0.2),
        (2.0, 60.0, -3.0, 0.2),
    ]);
    let mut player = LivePlayer::for_score(&steady).unwrap();
    let mut out = Recorder::default();
    play(&mut player, 0.0, 0.5, &mut out);
    let before = out.midi.len();
    play(&mut player, 0.5, 1.5, &mut out);
    assert_eq!(out.midi.len(), before + 1, "one pitch bend");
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
    assert!(stream.warnings().is_empty(), "none was released yet");
    stream
        .advance(Seconds(0.4), true, Seconds(0.5), &mut out)
        .unwrap();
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
