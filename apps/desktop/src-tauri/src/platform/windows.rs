// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! WebView2 and UI Automation calls, the only `unsafe` code in this crate (coding-standards
//! §5 register, ADR-0025). Invariants: every call is made on the window's thread (from
//! Tauri's `with_webview`, or a synchronous command, which Tauri runs on that thread), on a
//! controller or window handle Tauri created and keeps alive for the call; each COM method
//! returns an `HRESULT` that is checked; interface pointers are reference-counted by
//! `windows-core` and released when they go out of scope.
#![expect(unsafe_code, reason = "WebView2 COM methods are unsafe fns (ADR-0025)")]

use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Controller, ICoreWebView2Settings3,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    NotificationKind_Other, NotificationProcessing, NotificationProcessing_All,
    NotificationProcessing_ImportantAll, NotificationProcessing_MostRecent,
    UiaHostProviderFromHwnd, UiaRaiseNotificationEvent,
};
use windows::core::{BOOL, BSTR, Interface as _, Result};

/// How a notification is to be spoken, and its activity ID (ADR-0025, 08 §4). A passing
/// text, which the next command makes stale, may be superseded; a message is never to be
/// dropped, and an assertive one is also to be spoken as soon as possible, whatever
/// `passing` says. Each kind has an activity ID of its own, so that a screen reader can
/// tell them apart.
fn processing(assertive: bool, passing: bool) -> (NotificationProcessing, &'static str) {
    if assertive {
        (NotificationProcessing_ImportantAll, "sonarithm.alert")
    } else if passing {
        (NotificationProcessing_MostRecent, "sonarithm.passing")
    } else {
        (NotificationProcessing_All, "sonarithm.message")
    }
}

/// Raises a UI Automation notification with `text` on the window's host provider: the
/// native announcer route (B03-T04, OD-05), spoken as [`processing`] says.
pub(super) fn raise_notification(
    hwnd: *mut core::ffi::c_void,
    text: &str,
    assertive: bool,
    passing: bool,
) -> Result<()> {
    // SAFETY: `hwnd` is the live top-level window of this app (module invariants); the
    // call writes only its out-parameter, and its HRESULT is checked.
    let provider = unsafe { UiaHostProviderFromHwnd(HWND(hwnd)) }?;
    let (processing, activity) = processing(assertive, passing);
    let (text, activity) = (BSTR::from(text), BSTR::from(activity));
    // SAFETY: `provider` is the live provider returned above; `processing` is one of the
    // enumeration's own values, passed by value; both BSTRs outlive the call, and its
    // HRESULT is checked.
    unsafe {
        UiaRaiseNotificationEvent(
            &provider,
            NotificationKind_Other,
            processing,
            &text,
            &activity,
        )
    }
}

/// Sets `AreBrowserAcceleratorKeysEnabled` to false and reads it back; `Ok(true)` when
/// the setting is off.
pub(super) fn disable_browser_accelerators(controller: &ICoreWebView2Controller) -> Result<bool> {
    // SAFETY: `controller` is a live WebView2 controller (module invariants); the call
    // takes no pointer arguments and its HRESULT is checked.
    let webview = unsafe { controller.CoreWebView2() }?;
    // SAFETY: `webview` is the live ICoreWebView2 returned above; no pointer arguments.
    let settings = unsafe { webview.Settings() }?;
    // Settings3 exists from WebView2 runtime 1.0.864; `cast` fails cleanly on older ones.
    let settings: ICoreWebView2Settings3 = settings.cast()?;
    // SAFETY: `settings` is live; the method takes a plain bool.
    unsafe { settings.SetAreBrowserAcceleratorKeysEnabled(false) }?;
    let mut enabled = BOOL::from(true);
    // SAFETY: `enabled` is a valid, writable BOOL that outlives the call.
    unsafe { settings.AreBrowserAcceleratorKeysEnabled(&raw mut enabled) }?;
    Ok(!enabled.as_bool())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a11y_17_only_passing_notifications_may_be_superseded() {
        let kinds = [(false, true), (false, false), (true, false), (true, true)]
            .map(|(assertive, passing)| processing(assertive, passing));
        assert_eq!(
            kinds,
            [
                (NotificationProcessing_MostRecent, "sonarithm.passing"),
                (NotificationProcessing_All, "sonarithm.message"),
                (NotificationProcessing_ImportantAll, "sonarithm.alert"),
                (NotificationProcessing_ImportantAll, "sonarithm.alert"),
            ]
        );
    }
}
