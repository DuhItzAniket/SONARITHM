// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Files dropped on the window (C01-T13, ADR-0017 "Opening files"). Tauri reports a native
//! drop as a window event; the host forwards it on the app core's own `app` channel, so the
//! webview needs no event permission and the capability stays as ADR-0033 has it.

use std::path::PathBuf;

use sonarithm_app::ipc::Event;

/// The event for files dropped at `paths`; `None` when nothing was dropped (a drop of text
/// or of something that is not a file gives no paths).
pub(crate) fn files_dropped(paths: &[PathBuf]) -> Option<Event> {
    if paths.is_empty() {
        return None;
    }
    Some(Event::FilesDropped {
        paths: paths
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c01_t13_a_drop_of_files_becomes_one_event_in_order() {
        let event = files_dropped(&[PathBuf::from("a.csv"), PathBuf::from("b.json")]);
        assert_eq!(
            event,
            Some(Event::FilesDropped {
                paths: vec!["a.csv".to_owned(), "b.json".to_owned()],
            })
        );
    }

    #[test]
    fn c01_t13_a_drop_with_no_files_says_nothing() {
        assert_eq!(files_dropped(&[]), None);
    }
}
