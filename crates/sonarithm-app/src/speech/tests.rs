// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Conformance tests for speech and sonification sequencing (A11Y-09, A11Y-20; keyboard
//! §9.2).

use sonarithm_audaxis::announce::{Announcement, Class};
use sonarithm_core::Seconds;
use sonarithm_speech::WordsPerMinute;

use super::{Output, Sequencer, SequencerConfig, SpeechRoute};
use crate::ipc::TextKind;

/// 60 words per minute: one word takes exactly one second.
fn config() -> SequencerConfig {
    SequencerConfig {
        rate: WordsPerMinute(60.0),
        ..SequencerConfig::default()
    }
}

fn of(class: Class, text: &str) -> Announcement {
    let mut announcement = Announcement::status(text, text);
    announcement.class = class;
    announcement
}

/// The texts delivered, in order.
fn spoken(outputs: &[Output]) -> Vec<String> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::Deliver(delivery) => Some(delivery.announcement.speech.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a11y_20_the_announcement_follows_the_cue() {
    let mut sequencer = Sequencer::new(config());
    sequencer.cue(1_000, Seconds(0.15));
    sequencer.push(of(Class::Navigation, "12.5"), 1_000);
    assert_eq!(
        sequencer.poll(1_100, false, None),
        Vec::<Output>::new(),
        "the cue is still playing"
    );
    assert_eq!(spoken(&sequencer.poll(1_150, false, None)), ["12.5"]);
}

#[test]
fn a11y_20_errors_do_not_wait_for_the_cue() {
    let mut sequencer = Sequencer::new(config());
    sequencer.cue(0, Seconds(0.15));
    sequencer.push(of(Class::Navigation, "12.5"), 0);
    sequencer.push(Announcement::error("Device lost", "Device lost"), 0);
    assert_eq!(spoken(&sequencer.poll(10, false, None)), ["Device lost"]);
    assert_eq!(spoken(&sequencer.poll(150, false, None)), ["12.5"]);
}

#[test]
fn a11y_20_only_cues_play_while_a_key_repeats() {
    let mut sequencer = Sequencer::new(config());
    sequencer.key_repeat(true);
    for (at, value) in [(0, "1"), (50, "2"), (100, "3")] {
        sequencer.cue(at, Seconds(0.03));
        sequencer.push(of(Class::Navigation, value), at);
        assert_eq!(sequencer.poll(at + 40, false, None), Vec::<Output>::new());
    }
    sequencer.key_repeat(false);
    assert_eq!(
        spoken(&sequencer.poll(200, false, None)),
        ["3"],
        "the position on release"
    );
    let superseded = sequencer.history().filter(|entry| entry.superseded).count();
    assert_eq!(
        superseded, 2,
        "the steps in between are logged as superseded"
    );
}

#[test]
fn a11y_20_speech_waits_for_the_pause_except_errors_and_alarms() {
    let mut sequencer = Sequencer::new(config());
    sequencer.push(of(Class::Status, "Compiled"), 0);
    sequencer.push(of(Class::Navigation, "Landmark crossed"), 0);
    sequencer.push(of(Class::EarconText, "Boundary"), 0);
    sequencer.push(Announcement::error("Device lost", "Device lost"), 0);
    let outputs = sequencer.poll(10, true, None);
    assert_eq!(spoken(&outputs), ["Device lost"]);
    assert_eq!(
        outputs[0],
        Output::Duck(true),
        "spoken over playback: ducked"
    );
    assert_eq!(
        spoken(&sequencer.poll(20, true, None)),
        Vec::<String>::new()
    );
    assert_eq!(
        spoken(&sequencer.poll(30, false, None)),
        ["Compiled"],
        "status after the pause; the cursor followed the playhead silently"
    );
}

#[test]
fn a11y_20_a_response_during_playback_pauses_it_first() {
    let mut sequencer = Sequencer::new(config());
    sequencer.push(of(Class::Response, "Point 3 of 12"), 0);
    let outputs = sequencer.poll(10, true, None);
    assert_eq!(outputs.first(), Some(&Output::Pause));
    assert_eq!(spoken(&outputs), ["Point 3 of 12"]);
    assert!(
        !outputs.contains(&Output::Duck(true)),
        "paused, so nothing to duck"
    );
}

#[test]
fn a11y_20_duck_instead_of_pause_keeps_sonification_down_while_speaking() {
    let mut sequencer = Sequencer::new(SequencerConfig {
        duck_instead_of_pause: true,
        ..config()
    });
    // Four words at one word per second.
    sequencer.push(of(Class::Response, "Point 3 of 12"), 0);
    let outputs = sequencer.poll(0, true, None);
    assert_eq!(outputs.first(), Some(&Output::Duck(true)));
    assert!(!outputs.contains(&Output::Pause));
    assert!(sequencer.ducked());
    assert_eq!(
        sequencer.poll(3_999, true, None),
        Vec::<Output>::new(),
        "still speaking"
    );
    assert_eq!(sequencer.poll(4_000, true, None), [Output::Duck(false)]);
}

#[test]
fn a11y_20_self_voicing_holds_the_duck_while_the_engine_speaks() {
    let mut sequencer = Sequencer::new(SequencerConfig {
        route: SpeechRoute::SelfVoicing,
        ..config()
    });
    sequencer.push(Announcement::error("Alarm", "Alarm"), 0);
    assert_eq!(sequencer.poll(0, true, Some(true))[0], Output::Duck(true));
    assert_eq!(
        sequencer.poll(5_000, true, Some(true)),
        Vec::<Output>::new(),
        "the engine still speaks past the estimate"
    );
    assert_eq!(
        sequencer.poll(5_010, true, Some(false)),
        [Output::Duck(false)]
    );
}

#[test]
fn queued_speech_is_estimated_back_to_back() {
    let mut sequencer = Sequencer::new(SequencerConfig {
        duck_instead_of_pause: true,
        ..config()
    });
    sequencer.push(Announcement::error("One two", "One two"), 0);
    sequencer.push(Announcement::error("Three", "Three"), 0);
    let outputs = sequencer.poll(0, true, None);
    assert_eq!(spoken(&outputs), ["One two", "Three"]);
    assert_eq!(sequencer.poll(2_999, true, None), Vec::<Output>::new());
    assert_eq!(sequencer.poll(3_000, true, None), [Output::Duck(false)]);
}

#[test]
fn stale_stream_notices_are_dropped_after_playback() {
    let mut sequencer = Sequencer::new(config());
    sequencer.push(of(Class::Stream, "3 threshold events"), 0);
    assert_eq!(spoken(&sequencer.poll(0, true, None)), Vec::<String>::new());
    assert_eq!(
        spoken(&sequencer.poll(10_001, false, None)),
        Vec::<String>::new(),
        "older than 10 s"
    );
}

#[test]
fn repeat_speaks_the_last_announcement_again_as_a_response() {
    let mut sequencer = Sequencer::new(config());
    assert!(!sequencer.repeat(0));
    sequencer.push(of(Class::Navigation, "12.5"), 0);
    assert_eq!(spoken(&sequencer.poll(0, false, None)), ["12.5"]);
    assert!(sequencer.repeat(100));
    let outputs = sequencer.poll(100, true, None);
    assert_eq!(outputs.first(), Some(&Output::Pause));
    assert_eq!(spoken(&outputs), ["12.5"]);
}

#[test]
fn stop_all_silences_everything_and_releases_the_duck() {
    let mut sequencer = Sequencer::new(config());
    sequencer.push(Announcement::error("Alarm", "Alarm"), 0);
    sequencer.push(of(Class::Status, "Compiled"), 0);
    let _ = sequencer.poll(0, true, None);
    assert_eq!(sequencer.silence(), [Output::Duck(false)]);
    assert_eq!(
        spoken(&sequencer.poll(10, false, None)),
        Vec::<String>::new()
    );
}

/// What the sequencer gives out, as (text, logged only), for one fixed input: a key
/// repeat that supersedes, a history-only announcement, a cue, playback with a response,
/// navigation and a status notice, an error, and a repeat.
fn run(speech_off: bool) -> Vec<(String, bool)> {
    let mut sequencer = Sequencer::new(config());
    sequencer.set_speech_off(speech_off);
    let mut out = Vec::new();
    let mut collect = |outputs: Vec<Output>| {
        out.extend(outputs.into_iter().filter_map(|output| match output {
            Output::Deliver(delivery) => Some((delivery.announcement.display, false)),
            Output::Log(delivery) => Some((delivery.announcement.display, true)),
            _ => None,
        }));
    };
    sequencer.key_repeat(true);
    for (at, value) in [(0, "1"), (50, "2"), (100, "3")] {
        sequencer.cue(at, Seconds(0.03));
        sequencer.push(of(Class::Navigation, value), at);
        collect(sequencer.poll(at + 40, false, None));
    }
    sequencer.key_repeat(false);
    collect(sequencer.poll(200, false, None));
    let mut quiet = of(Class::EarconText, "Last");
    quiet.speak = false;
    sequencer.push(quiet, 300);
    sequencer.cue(400, Seconds(0.15));
    sequencer.push(of(Class::Navigation, "12.5"), 400);
    collect(sequencer.poll(450, false, None));
    collect(sequencer.poll(600, false, None));
    sequencer.push(of(Class::Navigation, "follows the playhead"), 700);
    sequencer.push(of(Class::Status, "Export finished"), 700);
    sequencer.push(of(Class::Response, "Paused. 9.25"), 700);
    collect(sequencer.poll(710, true, None));
    collect(sequencer.poll(5_000, false, None));
    sequencer.push(Announcement::error("Device lost", "Device lost"), 6_000);
    sequencer.repeat(6_000);
    collect(sequencer.poll(6_010, false, None));
    out
}

/// B03-T09: with speech off the log holds exactly what would have been spoken, in the same
/// order, through the same queue policy; errors are still spoken (INFER, OD-30).
#[test]
fn b03_t09_speech_off_logs_exactly_what_would_be_spoken() {
    let on = run(false);
    let off = run(true);
    let texts =
        |run: &[(String, bool)]| run.iter().map(|(text, _)| text.clone()).collect::<Vec<_>>();
    assert_eq!(texts(&off), texts(&on));
    assert!(
        !on.is_empty() && on.iter().all(|(_, logged)| !logged),
        "{on:?}"
    );
    for (text, logged) in &off {
        assert_eq!(*logged, text != "Device lost", "{off:?}");
    }
    assert!(
        !texts(&on).contains(&"Last".to_owned()),
        "history only: {on:?}"
    );
}

/// B03-T09: a muted response does not pause playback, and nothing muted ducks it.
#[test]
fn b03_t09_muted_speech_neither_pauses_nor_ducks_playback() {
    let mut sequencer = Sequencer::new(config());
    sequencer.set_speech_off(true);
    sequencer.push(of(Class::Response, "Paused. 9.25"), 0);
    let out = sequencer.poll(10, true, None);
    assert!(matches!(out.as_slice(), [Output::Log(_)]), "{out:?}");
    assert!(!sequencer.ducked());
}

/// B03-T09: what was queued before speech went off is still spoken ("Speech off").
#[test]
fn b03_t09_what_was_queued_before_speech_went_off_is_spoken() {
    let mut sequencer = Sequencer::new(config());
    sequencer.push(of(Class::Status, "Speech off"), 0);
    sequencer.set_speech_off(true);
    sequencer.push(of(Class::Navigation, "12.5"), 0);
    // In the queue's own order (navigation before status), as with speech on.
    let out = sequencer.poll(10, false, None);
    let spoken: Vec<&str> = out
        .iter()
        .filter_map(|output| match output {
            Output::Deliver(delivery) => Some(delivery.announcement.display.as_str()),
            _ => None,
        })
        .collect();
    let logged: Vec<&str> = out
        .iter()
        .filter_map(|output| match output {
            Output::Log(delivery) => Some(delivery.announcement.display.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        (spoken, logged),
        (vec!["Speech off"], vec!["12.5"]),
        "{out:?}"
    );
}

#[test]
fn a11y_24_a_warning_cut_off_by_a_move_stays_in_the_history() {
    let mut sequencer = Sequencer::new(config());
    let warning = "Track t plays the mallet until the project is saved";
    sequencer.push(of(Class::Status, warning), 0);
    // Delivered, so the host logs it; self-voicing starts to speak it.
    assert_eq!(spoken(&sequencer.poll(0, false, Some(false))), [warning]);
    // The move interrupts it while it is being spoken.
    sequencer.push(of(Class::Navigation, "12.5"), 500);
    let outputs = sequencer.poll(500, false, Some(true));
    assert!(
        matches!(outputs.as_slice(), [Output::Deliver(delivery)] if delivery.interrupt),
        "{outputs:?}"
    );
    let kept: Vec<(&str, bool)> = sequencer
        .history()
        .map(|entry| (entry.text.as_str(), entry.superseded))
        .collect();
    assert_eq!(kept, [(warning, false), ("12.5", false)]);
}

/// Keyboard §9.2 item 3: a message about the live sound itself is spoken while it plays, with
/// the sound ducked and without cutting anything off; other status messages still wait. With
/// speech off it is logged.
#[test]
fn a_message_about_the_sound_does_not_wait_for_a_pause() {
    let mut sequencer = Sequencer::new(config());
    sequencer.push(of(Class::Status, "Saved"), 0);
    sequencer.push_over_sound(of(Class::Status, "Many values are below"), 0);
    let out = sequencer.poll(0, true, None);
    assert_eq!(out.first(), Some(&Output::Duck(true)));
    assert_eq!(spoken(&out), ["Many values are below"]);
    assert!(
        out.iter()
            .all(|output| !matches!(output, Output::Deliver(d) if d.interrupt))
    );
    // Without sound it is a message like any other.
    sequencer.push_over_sound(of(Class::Status, "Some values were not played"), 20_000);
    assert_eq!(
        spoken(&sequencer.poll(20_000, false, None)),
        ["Saved", "Some values were not played"]
    );

    let mut off = Sequencer::new(config());
    off.set_speech_off(true);
    off.push_over_sound(of(Class::Status, "Many values are below"), 0);
    assert!(matches!(
        off.poll(0, true, None).as_slice(),
        [Output::Log(_)]
    ));
}

/// The texts of the UI delivered or logged, with their tickets.
fn tickets(sequencer: &Sequencer, outputs: &[Output]) -> Vec<(String, Option<u32>)> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::Deliver(d) | Output::Log(d) => {
                Some((d.announcement.speech.clone(), sequencer.ticket(d.seq)))
            }
            _ => None,
        })
        .collect()
}

/// ADR-0017 "Announcements from the UI": while data plays, a result is said over the ducked
/// sound, a text for after the sound waits for it, and neither pauses playback. Each comes
/// back with its ticket; the app core's own announcements have none.
#[test]
fn a_text_of_the_ui_is_said_by_its_kind_and_keeps_its_ticket() {
    let mut sequencer = Sequencer::new(config());
    sequencer.push_ui("Next: press W.", TextKind::AfterSound, 1, 0);
    sequencer.push_ui("Exported a.flac", TextKind::Message, 2, 0);
    sequencer.push(of(Class::Status, "Saved"), 0);
    let out = sequencer.poll(0, true, None);
    assert_eq!(out.first(), Some(&Output::Duck(true)));
    assert!(!out.contains(&Output::Pause));
    assert_eq!(
        tickets(&sequencer, &out),
        [("Exported a.flac".to_owned(), Some(2))]
    );
    // It still waits after more steps of playback, and comes when nothing sounds.
    assert_eq!(
        spoken(&sequencer.poll(60_000, true, None)),
        Vec::<String>::new()
    );
    let out = sequencer.poll(60_010, false, None);
    assert_eq!(
        tickets(&sequencer, &out),
        [
            ("Next: press W.".to_owned(), Some(1)),
            ("Saved".to_owned(), None)
        ]
    );
}

/// A passing text is replaced by a newer one, never pauses playback, and "repeat" says the
/// text before it.
#[test]
fn a_passing_text_is_replaced_and_not_repeated() {
    let mut sequencer = Sequencer::new(config());
    sequencer.push_ui("Exported a.flac", TextKind::Message, 1, 0);
    sequencer.poll(0, false, None);
    sequencer.push_ui("12 commands", TextKind::Passing, 2, 5_000);
    sequencer.push_ui("3 commands", TextKind::Passing, 3, 5_000);
    let out = sequencer.poll(5_000, true, None);
    assert!(!out.contains(&Output::Pause));
    assert_eq!(
        tickets(&sequencer, &out),
        [("3 commands".to_owned(), Some(3))]
    );
    assert!(sequencer.repeat(10_000));
    assert_eq!(
        spoken(&sequencer.poll(10_000, false, None)),
        ["Exported a.flac"]
    );
}

/// What answers a key or reports a failure is said at once, over the sound and during a cue,
/// also with speech off; the other kinds are then only logged, with their tickets.
#[test]
fn a_refusal_a_failure_and_an_alert_never_wait_and_are_never_muted() {
    for kind in [TextKind::Refusal, TextKind::Failure, TextKind::Alert] {
        let mut sequencer = Sequencer::new(config());
        sequencer.set_speech_off(true);
        sequencer.cue(0, Seconds(1.0));
        sequencer.push_ui("No match", kind, 7, 0);
        let out = sequencer.poll(10, true, None);
        assert_eq!(spoken(&out), ["No match"], "{kind:?}");
        assert!(!out.contains(&Output::Pause), "{kind:?}");
        let assertive = out.iter().any(|output| {
            matches!(output, Output::Deliver(d)
                if super::info(d, false).assertive)
        });
        assert_eq!(assertive, kind == TextKind::Alert, "{kind:?}");
    }
    for kind in [TextKind::Message, TextKind::AfterSound, TextKind::Passing] {
        let mut sequencer = Sequencer::new(config());
        sequencer.set_speech_off(true);
        sequencer.push_ui("Saved", kind, 7, 0);
        let out = sequencer.poll(0, false, None);
        assert!(matches!(out.as_slice(), [Output::Log(_)]), "{kind:?}");
        assert_eq!(tickets(&sequencer, &out), [("Saved".to_owned(), Some(7))]);
    }
}

/// A11Y-20: a text of the UI follows the cue, also when an error passes it during the cue while
/// data plays: a result does not then wait for the end of the data.
#[test]
fn a11y_20_a_result_passed_by_an_error_is_not_held_until_the_pause() {
    let mut sequencer = Sequencer::new(config());
    sequencer.cue(0, Seconds(0.2));
    sequencer.push_ui("Exported a.flac", TextKind::Message, 1, 0);
    sequencer.push(Announcement::error("Device lost", "Device lost"), 0);
    assert_eq!(spoken(&sequencer.poll(10, true, None)), ["Device lost"]);
    let out = sequencer.poll(200, true, None);
    assert_eq!(
        tickets(&sequencer, &out),
        [("Exported a.flac".to_owned(), Some(1))]
    );
}

/// "Stop all audio" drops what waits, and nothing of it stays behind.
#[test]
fn stopping_all_audio_drops_a_text_that_waits_for_the_sound() {
    let mut sequencer = Sequencer::new(config());
    let seq = sequencer.push_ui("Next: press W.", TextKind::AfterSound, 1, 0);
    sequencer.poll(0, true, None);
    assert_eq!(sequencer.ticket(seq), Some(1), "it waits");
    sequencer.silence();
    assert_eq!(sequencer.ticket(seq), None);
    assert_eq!(
        spoken(&sequencer.poll(10, false, None)),
        Vec::<String>::new()
    );
}
