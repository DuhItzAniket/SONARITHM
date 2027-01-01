// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

#![allow(clippy::panic, reason = "unit tests panic on the wrong variant")]

use proptest::prelude::*;
use sonarithm_core::ids::EngineId;
use sonarithm_core::score::{
    Breakpoint, Earcon, EarconKind, Glide, InstrumentRef, Mode, Note, ScoreEvent, ScoreHeader,
    ScoreTrack, SpecVersion, TrackRole,
};
use sonarithm_core::units::Cents;

use super::*;

fn track(id: &str, events: Vec<ScoreEvent>) -> ScoreTrack {
    let mut track = ScoreTrack::new(
        TrackId::new(id),
        TrackRole::Data,
        EngineId::from_static("numisona"),
        InstrumentRef("mallet".to_owned()),
    );
    track.events = events;
    track
}

fn note(t: f64, dur: f64, cents: f64) -> ScoreEvent {
    ScoreEvent::Note(Note::new(Seconds(t), Seconds(dur), Cents(cents)))
}

fn score(tracks: Vec<ScoreTrack>) -> Score {
    let mut header = ScoreHeader::new(SpecVersion::V0_2, Mode::Presentation, 0);
    header.duration = Seconds(4.0);
    let mut score = Score::new(header);
    score.tracks = tracks;
    score
}

/// A small Score with two notes, a glide that passes the bend range, and an earcon.
fn phrase() -> Score {
    let glide = ScoreEvent::Glide(Glide::new(
        Seconds(1.0),
        Seconds(2.0),
        vec![
            Breakpoint::new(Seconds(1.0), Cents(0.0)),
            Breakpoint::new(Seconds(1.5), Cents(150.0)),
            Breakpoint::new(Seconds(2.0), Cents(700.0)),
        ],
    ));
    let earcon = ScoreEvent::Earcon(Earcon::new(Seconds(3.0), EarconKind::Boundary));
    score(vec![
        track("price $", vec![note(0.0, 0.5, 0.0), note(0.25, 0.5, 37.0)]),
        track("trend", vec![glide, earcon]),
    ])
}

/// The OSC schedule decoded to text: time, address and arguments.
fn osc_text(schedule: &[Timed<Vec<u8>>]) -> String {
    let mut text = String::new();
    for timed in schedule {
        let Ok((_, OscPacket::Message(message))) = rosc::decoder::decode_udp(&timed.message) else {
            panic!("every packet decodes as one message");
        };
        let _ = writeln!(
            text,
            "{:.3} {} {:?}",
            timed.at.0, message.addr, message.args
        );
    }
    text
}

/// C04-T06 Done: an OSC message snapshot of interface version 1.
#[test]
fn c04_t06_osc_v1_snapshot() {
    insta::assert_snapshot!(osc_text(&osc_schedule(&phrase())));
}

/// C04-T06: the MIDI messages of the same Score, one channel per note (SDR-10).
#[test]
fn c04_t06_midi_snapshot() {
    let schedule = midi_schedule(&phrase(), Overflow::Refuse).unwrap_or_default();
    let mut text = String::new();
    for timed in &schedule.events {
        let [a, b, c] = timed.message;
        let _ = writeln!(text, "{:.3} {a:02X} {b:02X} {c:02X}", timed.at.0);
    }
    insta::assert_snapshot!(text);
}

#[test]
fn osc_addresses_are_versioned_and_escaped() {
    assert_eq!(
        osc_address(&TrackId::new("price $"), "note"),
        "/sonarithm/v1/price%20%24/note"
    );
    assert_eq!(
        osc_address(&TrackId::new("a-b_c.d"), "off"),
        "/sonarithm/v1/a-b_c.d/off"
    );
    let Ok((_, OscPacket::Message(message))) =
        rosc::decoder::decode_udp(&osc_transport(Transport::Seek(Seconds(2.5))))
    else {
        panic!("a transport packet");
    };
    assert_eq!(message.addr, "/sonarithm/v1/transport");
    assert_eq!(
        message.args,
        vec![OscType::String("seek".to_owned()), OscType::Float(2.5)]
    );
}

/// Sixteen overlapping notes across two tracks: refused for a compiled Score with
/// `SNR-ENG-520`; with stealing, the oldest note is released and its track listed.
#[test]
fn sdr_10_more_than_15_notes_are_refused_or_stolen_never_dropped_silently() {
    let crowd = |offset: u32| -> Vec<ScoreEvent> {
        (0..8_u32)
            .map(|i| note(f64::from(i + offset) * 0.01, 1.0, f64::from(i) * 100.0))
            .collect()
    };
    let busy = score(vec![track("a", crowd(0)), track("b", crowd(8))]);
    let Err(refused) = midi_schedule(&busy, Overflow::Refuse) else {
        panic!("16 notes at once must be refused");
    };
    assert_eq!(refused.code.as_str(), "SNR-ENG-520");
    let stolen = midi_schedule(&busy, Overflow::Steal).unwrap_or_default();
    assert_eq!(stolen.stolen, BTreeSet::from([TrackId::new("a")]));
    assert_eq!(
        stolen_warning(&TrackId::new("a")).code.as_str(),
        "SNR-ENG-540"
    );
    let fifteen = score(vec![
        track("a", crowd(0)),
        track("b", crowd(8)[..7].to_vec()),
    ]);
    assert!(midi_schedule(&fifteen, Overflow::Refuse).is_ok());
}

/// Back-to-back notes share no instant: the first ends before the second starts, and the
/// second takes a channel other than the one still releasing.
#[test]
fn back_to_back_notes_rotate_channels() {
    let schedule = midi_schedule(
        &score(vec![track(
            "a",
            vec![note(0.0, 0.5, 0.0), note(0.5, 0.5, 200.0)],
        )]),
        Overflow::Refuse,
    )
    .unwrap_or_default();
    let ons: Vec<(f64, u8)> = schedule
        .events
        .iter()
        .filter(|t| t.message[0] & 0xF0 == 0x90)
        .map(|t| (t.at.0, t.message[0] & 0x0F))
        .collect();
    assert_eq!(ons, [(0.0, 0), (0.5, 1)]);
    let off = schedule
        .events
        .iter()
        .position(|t| t.message[0] & 0xF0 == 0x80)
        .unwrap_or(usize::MAX);
    let second_on = schedule
        .events
        .iter()
        .rposition(|t| t.message[0] & 0xF0 == 0x90)
        .unwrap_or(0);
    assert!(off < second_on, "the note off comes first at 0.5 s");
}

#[test]
fn setup_and_all_notes_off_skip_the_percussion_channel() {
    assert_eq!(midi_setup().len(), 6 * POLYPHONY);
    let off = midi_all_notes_off();
    assert_eq!(off.len(), POLYPHONY);
    assert!(off.iter().all(|m| m[0] & 0x0F != 9 && m[1] == 123));
}

/// A note, or a glide through points 0.1 s apart, on one of three tracks.
fn event() -> impl Strategy<Value = (usize, ScoreEvent)> {
    let cents = -2_400.0..2_400.0_f64;
    let start = (0_u32..40).prop_map(|n| f64::from(n) * 0.05);
    let note = (start.clone(), 1_u32..20, cents.clone())
        .prop_map(|(t, length, cents)| note(t, f64::from(length) * 0.05, cents));
    let glide = (start, proptest::collection::vec(cents, 2..6)).prop_map(|(t, points)| {
        let curve: Vec<Breakpoint> = points
            .iter()
            .zip(0_u32..)
            .map(|(cents, n)| Breakpoint::new(Seconds(t + f64::from(n) * 0.1), Cents(*cents)))
            .collect();
        let end = curve.last().map_or(t, |point| point.t.0);
        ScoreEvent::Glide(Glide::new(Seconds(t), Seconds(end), curve))
    });
    (0_usize..3, prop_oneof![note, glide])
}

fn any_score() -> impl Strategy<Value = Score> {
    proptest::collection::vec(event(), 1..30).prop_map(|events| {
        let mut tracks = vec![track("a", vec![]), track("b", vec![]), track("c", vec![])];
        for (index, event) in events {
            tracks[index].events.push(event);
        }
        for track in &mut tracks {
            track
                .events
                .sort_by(|a, b| a.start().0.total_cmp(&b.start().0));
        }
        score(tracks)
    })
}

proptest! {
    /// C04-T12: taken in steps of any length, the messages are those of the whole Score at once.
    #[test]
    fn c04_t12_steps_give_the_messages_of_the_whole_score(
        score in any_score(),
        steps in proptest::collection::vec(0.0..0.3_f64, 0..40),
    ) {
        let mut midi = MidiVoices::for_stream(&score);
        let mut osc = OscVoices::new(&score);
        let (mut all_midi, mut all_osc) = (Vec::new(), Vec::new());
        let mut position = 0.0;
        for step in steps.into_iter().chain([100.0]) {
            position += step;
            all_midi.extend(midi.due(Seconds(position)));
            all_osc.extend(osc.due(Seconds(position)));
        }
        let whole = midi_schedule(&score, Overflow::Steal).unwrap_or_default();
        prop_assert_eq!(all_midi, whole.events);
        prop_assert_eq!(midi.stolen(), &whole.stolen);
        prop_assert_eq!(all_osc, osc_schedule(&score));
    }
}
