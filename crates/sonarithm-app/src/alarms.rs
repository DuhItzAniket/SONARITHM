// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! When a live window's alarms are said (keyboard §9.1, §11; 08 §4; A11Y-08, SDR-35).
//!
//! Each compiled window names the configured alarms that sound in it as `E-ALARM`. The
//! windows overlap, so an alarm comes back in every window until its row has left the
//! stream's window. [`Alarms`] says each one once:
//!
//! - after its earcon has sounded, so speech follows the cue (A11Y-20);
//! - at once, if a window first finds it when the playhead has passed it, or the playhead
//!   jumped over it to catch up with the stream: a true alarm is never dropped;
//! - not at all, if it is from before playback started: it is history, not news.
//!
//! Whether an alarm is then spoken or only logged is the rate limiter's rule
//! ([`sonarithm_sonotrace::rate_limit::RateLimiter::alarm`]).

use std::collections::BTreeSet;

use sonarithm_audaxis::announce::Announcement;

/// One configured alarm of a live window.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LiveAlarm {
    /// The stream it is about.
    pub(crate) stream: String,
    /// What is alarming: the detector and the series' track. A condition can stay on.
    pub(crate) condition: String,
    /// Its first row, counted from the start of the stream.
    pub(crate) row: u64,
    /// When its earcon has sounded, in Score seconds on the stream's timeline.
    pub(crate) sounded_s: f64,
    /// Its text.
    pub(crate) announcement: Announcement,
}

/// The alarms of the live session.
#[derive(Debug, Default)]
pub(crate) struct Alarms {
    /// The alarms that are not said yet, in time order: the newest window's, and those
    /// whose row left the window before the playhead came to them.
    waiting: Vec<LiveAlarm>,
    /// The alarms said, or from before playback started: condition and row.
    done: BTreeSet<(String, u64)>,
    /// Where the playhead was when playback last started.
    from: Option<f64>,
}

impl Alarms {
    /// Forgets everything: another session, or none.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Takes the alarms of the newest window, whose rows start at `first_row`. An alarm the
    /// newer data takes back does not sound any more, so it is not said either. One whose
    /// row has only left the window is still true: it waits for the playhead and is said.
    pub(crate) fn window(&mut self, alarms: Vec<LiveAlarm>, first_row: u64) {
        self.done.retain(|(_, row)| *row >= first_row);
        self.waiting.retain(|alarm| alarm.row < first_row);
        self.waiting.extend(alarms);
        self.waiting
            .retain(|alarm| !self.done.contains(&(alarm.condition.clone(), alarm.row)));
        self.waiting
            .sort_by(|a, b| a.sounded_s.total_cmp(&b.sounded_s));
    }

    /// The alarms to say now, oldest first. `playhead` is where playback is, `None` while
    /// it does not play.
    pub(crate) fn due(&mut self, playhead: Option<f64>) -> Vec<LiveAlarm> {
        let Some(playhead) = playhead else {
            self.from = None;
            return Vec::new();
        };
        let from = *self.from.get_or_insert(playhead);
        let passed = self
            .waiting
            .partition_point(|alarm| alarm.sounded_s <= playhead);
        let mut due: Vec<LiveAlarm> = self.waiting.drain(..passed).collect();
        for alarm in &due {
            self.done.insert((alarm.condition.clone(), alarm.row));
        }
        due.retain(|alarm| alarm.sounded_s > from);
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alarm(row: u64, sounded_s: f64) -> LiveAlarm {
        LiveAlarm {
            stream: "s1".to_owned(),
            condition: "outliers v".to_owned(),
            row,
            sounded_s,
            announcement: Announcement::error("Alarm", "Alarm"),
        }
    }

    fn rows(due: &[LiveAlarm]) -> Vec<u64> {
        due.iter().map(|alarm| alarm.row).collect()
    }

    /// A11Y-08, A11Y-20: an alarm is due once its earcon has sounded, and only once,
    /// however many windows still hold it.
    #[test]
    fn an_alarm_is_due_once_after_its_earcon() {
        let mut alarms = Alarms::default();
        alarms.window(vec![alarm(10, 5.6)], 0);
        assert_eq!(rows(&alarms.due(Some(4.0))), Vec::<u64>::new());
        assert_eq!(rows(&alarms.due(Some(5.5))), Vec::<u64>::new());
        assert_eq!(rows(&alarms.due(Some(5.6))), [10]);
        for start in [1, 2, 10] {
            alarms.window(vec![alarm(10, 5.6)], start);
            assert_eq!(rows(&alarms.due(Some(6.0))), Vec::<u64>::new());
        }
    }

    /// An alarm from before playback started, or from while it was paused, is not said.
    #[test]
    fn an_alarm_from_before_playback_is_history() {
        let mut alarms = Alarms::default();
        alarms.window(vec![alarm(1, 1.0), alarm(9, 9.0)], 0);
        assert_eq!(rows(&alarms.due(None)), Vec::<u64>::new());
        assert_eq!(rows(&alarms.due(Some(8.0))), Vec::<u64>::new());
        assert_eq!(rows(&alarms.due(Some(9.0))), [9]);
        // Paused; the stream goes on, and playback starts again at its live edge.
        assert_eq!(rows(&alarms.due(None)), Vec::<u64>::new());
        alarms.window(vec![alarm(9, 9.0), alarm(20, 20.0), alarm(31, 31.0)], 0);
        assert_eq!(rows(&alarms.due(Some(30.0))), Vec::<u64>::new());
        assert_eq!(rows(&alarms.due(Some(31.0))), [31]);
        // And an old one is not news in the next window either.
        alarms.window(vec![alarm(20, 20.0)], 0);
        assert_eq!(rows(&alarms.due(Some(32.0))), Vec::<u64>::new());
    }

    /// 08 §4: a true alarm is never dropped. One found late, behind the playhead, is said
    /// at once, and so are those a jump to the live edge passes over, oldest first.
    #[test]
    fn a_late_alarm_and_a_skipped_one_are_said_at_once() {
        let mut alarms = Alarms::default();
        alarms.window(Vec::new(), 0);
        assert_eq!(rows(&alarms.due(Some(4.0))), Vec::<u64>::new());
        alarms.window(vec![alarm(12, 6.0)], 0);
        assert_eq!(rows(&alarms.due(Some(7.0))), [12]);
        alarms.window(vec![alarm(40, 20.0), alarm(30, 15.0), alarm(50, 25.0)], 5);
        assert_eq!(rows(&alarms.due(Some(22.0))), [30, 40]);
    }

    /// 08 §4: a window shorter than the playhead's lag slides past an alarm before the
    /// playhead comes to it. It is said all the same, once.
    #[test]
    fn an_alarm_whose_row_left_the_window_is_still_said() {
        let mut alarms = Alarms::default();
        alarms.window(vec![alarm(10, 5.0)], 0);
        assert_eq!(rows(&alarms.due(Some(3.0))), Vec::<u64>::new());
        for first_row in [11, 30] {
            alarms.window(Vec::new(), first_row);
            assert_eq!(rows(&alarms.due(Some(4.0))), Vec::<u64>::new());
        }
        assert_eq!(rows(&alarms.due(Some(5.0))), [10]);
        alarms.window(Vec::new(), 31);
        assert_eq!(rows(&alarms.due(Some(6.0))), Vec::<u64>::new());
    }

    /// What newer data takes back no longer sounds, so it is not said.
    #[test]
    fn an_alarm_a_newer_window_takes_back_is_not_said() {
        let mut alarms = Alarms::default();
        alarms.window(vec![alarm(10, 5.0)], 0);
        assert_eq!(rows(&alarms.due(Some(4.0))), Vec::<u64>::new());
        alarms.window(Vec::new(), 1);
        assert_eq!(rows(&alarms.due(Some(6.0))), Vec::<u64>::new());
    }

    /// F-320 review: an alarm that a window takes back and a later one finds again is said,
    /// once, also when the playhead has passed it. So is one that is found only when it is many
    /// rows old, as when its series has no value in most rows, or on a still line when an
    /// earlier spike has left the window: a late alarm is better than a true one never said.
    #[test]
    fn f_320_an_alarm_found_again_or_late_is_said() {
        let mut alarms = Alarms::default();
        alarms.window(vec![alarm(160, 32.6)], 18);
        assert_eq!(rows(&alarms.due(Some(31.8))), Vec::<u64>::new());
        alarms.window(Vec::new(), 23);
        assert_eq!(rows(&alarms.due(Some(32.8))), Vec::<u64>::new());
        for start in [28, 33] {
            alarms.window(vec![alarm(160, 32.6)], start);
            let said = rows(&alarms.due(Some(33.8)));
            assert_eq!(said, if start == 28 { vec![160] } else { Vec::new() });
        }
        alarms.window(vec![alarm(160, 32.6), alarm(200, 40.6)], 100);
        assert_eq!(rows(&alarms.due(Some(60.0))), [200]);
    }
}
