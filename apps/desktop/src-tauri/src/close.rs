// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Closing the window (B05-T09; ADR-0017 "Project state, saving and closing"). The host
//! asks the UI, which knows what is unsaved and asks the user. The host never asks the app
//! core, so the window's thread never waits for a command that is running.
//!
//! A page that does not answer cannot trap the user. On Windows the web view is a separate
//! process: when a page hangs, the window's own thread stays healthy and the system does
//! not step in. So the UI says at once that it has the request, before it asks anything,
//! and a request that got no such answer in time lets the next one close the window.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use sonarithm_app::EventSink as _;
use sonarithm_app::ipc::{Channel, Event};
use tauri::State;

use crate::channels::Router;

/// How long the page has to say that it has the request.
const ANSWER_WITHIN: Duration = Duration::from_secs(5);

/// What the UI answers to `close_requested`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CloseStep {
    /// It has the request and is dealing with it, however long the user thinks.
    Asking,
    /// The window may close: there was nothing to ask, or the user has answered.
    Close,
}

/// What to do with a close request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    /// Keep the window open: the UI has been asked.
    Ask,
    /// Let it close: the page does not answer. The app core keeps the work.
    Close,
}

#[derive(Debug, Default)]
struct Gate {
    /// When the oldest request that the page has not acknowledged was sent.
    unanswered: Option<Instant>,
    /// The UI said that the window may close.
    settled: bool,
}

/// The state of closing the window.
#[derive(Debug, Default)]
pub(crate) struct Closing(Mutex<Gate>);

impl Closing {
    fn with<T>(&self, f: impl FnOnce(&mut Gate) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The user asked to close the window at `now`: sends `close_requested`, unless the
    /// page has gone or has left an earlier request unanswered for too long.
    pub(crate) fn request(&self, router: &Router, now: Instant) -> Decision {
        let late = self.with(|gate| {
            gate.unanswered
                .is_some_and(|since| now.saturating_duration_since(since) >= ANSWER_WITHIN)
        });
        if late {
            return Decision::Close;
        }
        // Noted before the event goes out, so an answer that comes at once is not lost.
        self.with(|gate| {
            gate.unanswered.get_or_insert(now);
        });
        router.emit(Event::CloseRequested);
        if router.has_subscriber(Channel::App) {
            Decision::Ask
        } else {
            Decision::Close
        }
    }

    /// The UI's answer.
    pub(crate) fn answer(&self, step: CloseStep) {
        self.with(|gate| {
            gate.unanswered = None;
            if step == CloseStep::Close {
                gate.settled = true;
            }
        });
    }

    /// Whether the UI said that the window may close. If not, the app is ending without the
    /// user having been asked, and the app core keeps the work.
    pub(crate) fn settled(&self) -> bool {
        self.with(|gate| gate.settled)
    }
}

/// The UI's answer to `close_requested`; with `close`, closes the window. Synchronous, so
/// Tauri runs it on the window's thread.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri passes command arguments by value"
)]
pub(crate) fn close_window(
    window: tauri::WebviewWindow,
    closing: State<'_, Closing>,
    step: CloseStep,
) -> Result<(), String> {
    closing.answer(step);
    if step == CloseStep::Close {
        // Not `close`, which would send another close request.
        window.destroy().map_err(|err| err.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::channels::Subscriber;

    /// A page that counts the close requests it gets, or one that has gone.
    struct Page {
        asked: Arc<AtomicUsize>,
        gone: bool,
    }

    impl Subscriber for Page {
        fn send(&self, event: &Event) -> bool {
            assert_eq!(event, &Event::CloseRequested);
            self.asked.fetch_add(1, Ordering::Relaxed);
            !self.gone
        }

        fn send_raw(&self, _: &[u8]) -> bool {
            !self.gone
        }
    }

    fn page(router: &Router, gone: bool) -> Arc<AtomicUsize> {
        let asked = Arc::new(AtomicUsize::new(0));
        let subscriber = Page {
            asked: Arc::clone(&asked),
            gone,
        };
        router.subscribe(Channel::App, Box::new(subscriber));
        asked
    }

    #[test]
    fn b05_t09_the_ui_is_asked_and_decides() {
        let (router, closing) = (Router::default(), Closing::default());
        let asked = page(&router, false);
        assert_eq!(closing.request(&router, Instant::now()), Decision::Ask);
        assert_eq!(asked.load(Ordering::Relaxed), 1);
        closing.answer(CloseStep::Asking);
        assert!(!closing.settled(), "the user is still being asked");
        closing.answer(CloseStep::Close);
        assert!(closing.settled());
    }

    #[test]
    fn b05_t09_a_hung_page_can_still_be_closed() {
        let (router, closing) = (Router::default(), Closing::default());
        page(&router, false);
        let start = Instant::now();
        assert_eq!(closing.request(&router, start), Decision::Ask);
        // Impatient clicks before the time is up neither close it nor put the time off.
        let soon = start + Duration::from_secs(4);
        assert_eq!(closing.request(&router, soon), Decision::Ask);
        let late = start + ANSWER_WITHIN;
        assert_eq!(closing.request(&router, late), Decision::Close);
        assert!(!closing.settled(), "so the app core keeps the work");
    }

    #[test]
    fn b05_t09_a_user_who_is_thinking_is_never_timed_out() {
        let (router, closing) = (Router::default(), Closing::default());
        page(&router, false);
        let start = Instant::now();
        assert_eq!(closing.request(&router, start), Decision::Ask);
        closing.answer(CloseStep::Asking);
        // An hour later, with the question still open, the button only asks again.
        let later = start + Duration::from_secs(3600);
        assert_eq!(closing.request(&router, later), Decision::Ask);
        closing.answer(CloseStep::Asking);
        // After Cancel, which sends nothing, closing starts over.
        let again = later + Duration::from_secs(3600);
        assert_eq!(closing.request(&router, again), Decision::Ask);
    }

    #[test]
    fn b05_t09_with_no_page_the_window_closes_at_once() {
        let (router, closing) = (Router::default(), Closing::default());
        assert_eq!(closing.request(&router, Instant::now()), Decision::Close);
        // The page went away without unsubscribing: found out by the failed send.
        let (router, closing) = (Router::default(), Closing::default());
        page(&router, true);
        assert_eq!(closing.request(&router, Instant::now()), Decision::Close);
        assert!(!closing.settled());
    }

    #[test]
    fn b05_t09_the_ui_answers_with_the_step_names() {
        for (text, step) in [("asking", CloseStep::Asking), ("close", CloseStep::Close)] {
            let parsed: Result<CloseStep, _> = serde_json::from_value(serde_json::json!(text));
            assert_eq!(parsed.ok(), Some(step));
        }
    }
}
