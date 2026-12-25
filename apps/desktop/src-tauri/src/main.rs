// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The SONARITHM desktop host (09 §1, B01-T03): a thin Tauri 2 adapter over the headless app
//! core. It moves IPC requests between the webview and `sonarithm_app::App::dispatch`,
//! forwards app-core events to Tauri channels and owns the window. Everything else lives in
//! `sonarithm-app`, so another host (Electron, a test harness) replaces only this crate
//! (OD-15, ADR-0017).
//!
//! Command line: `--smoke <report.json>` runs the CI smoke test (`smoke.rs`) and exits.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Only `platform/windows.rs` may use `unsafe` (coding-standards §5, ADR-0025).
#![deny(unsafe_code)]

mod channels;
mod close;
mod commands;
mod drop;
mod gpu;
mod memory;
mod navigation;
mod platform;
mod smoke;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use sonarithm_app::ipc::{Reply, Request};
use sonarithm_app::settings::GpuPreference;
use sonarithm_app::{App, AppConfig, AudioOutput, EventSink};
use tauri::{
    AppHandle, DragDropEvent, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};

use crate::channels::Router;
use crate::close::{Closing, Decision};
use crate::commands::Core;
use crate::smoke::Smoke;

/// The main window's label; the capability in `capabilities/default.json` names it.
const MAIN_WINDOW: &str = "main";

fn main() -> ExitCode {
    let smoke = match Smoke::from_args(std::env::args()) {
        Ok(smoke) => smoke,
        Err(err) => return fail(&format!("smoke test setup: {err}")),
    };
    let router = Arc::new(Router::default());
    let app = tauri::Builder::default()
        // The OS save dialog for exports; the capability grants `dialog:allow-save` only
        // (ADR-0033).
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::clone(&router))
        .manage(Closing::default())
        .manage(smoke)
        .setup(move |app| {
            let smoke = app.state::<Option<Smoke>>().inner();
            let (config_dir, data_dir, audio) = match smoke {
                // The smoke test never touches the user's settings or audio devices.
                Some(smoke) => (smoke.config_dir(), smoke.config_dir(), AudioOutput::null()),
                None => (
                    app.path().app_config_dir()?,
                    app.path().app_data_dir()?,
                    AudioOutput::System,
                ),
            };
            let config = AppConfig::new(config_dir)
                .with_data_dir(data_dir)
                .with_audio(audio);
            let sink: Arc<dyn sonarithm_app::EventSink> = router.clone();
            let mut core = App::new(config, sink)?;
            // The GPU setting is read once, at start-up (B04-T02, F-044).
            let gpu = match core.dispatch(Request::SettingsGet) {
                Ok(Reply::Settings(settings)) => settings.gpu,
                _ => GpuPreference::Default,
            };
            app.manage(Core::new(core));

            let build = |args: Option<&str>, gpu_fallback: bool| {
                let mut window = WebviewWindowBuilder::new(app, MAIN_WINDOW, WebviewUrl::default())
                    .title(PRODUCT_NAME)
                    .inner_size(1280.0, 800.0)
                    .min_inner_size(640.0, 480.0)
                    // No remote content, ever (09 §4).
                    .on_navigation(navigation::allowed)
                    // The page names the project and says whether it is saved (B05-T09).
                    .on_document_title_changed(|window, title| {
                        let title = title.trim();
                        let _ = window.set_title(if title.is_empty() {
                            PRODUCT_NAME
                        } else {
                            title
                        });
                    })
                    .initialization_script(gpu::start_script(gpu_fallback));
                if let Some(args) = args {
                    window = window.additional_browser_args(args);
                }
                if let Some(script) = smoke.as_ref().map(Smoke::init_script) {
                    window = window.initialization_script(script);
                }
                window.build()
            };
            let window = match gpu::browser_args(gpu) {
                None => build(None, false)?,
                // WebView2 refuses browser arguments that differ from a running instance's on
                // the same data folder (a second window, or the last run still closing). The
                // GPU setting must never stop the app from starting: start without the switch
                // and tell the user it applies after a full restart (the UI says it).
                Some(args) => {
                    if let Ok(window) = build(Some(&args), false) {
                        window
                    } else {
                        if let Some(stale) = app.get_webview_window(MAIN_WINDOW) {
                            let _ = stale.destroy();
                        }
                        build(None, true)?
                    }
                }
            };
            let state = smoke.as_ref().map(Smoke::accelerators);
            window.with_webview(move |webview| {
                let disabled = platform::disable_browser_accelerators(&webview);
                if let Some(state) = state {
                    state.record(disabled);
                }
            })?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::ipc_dispatch,
            commands::ipc_binary,
            commands::ipc_subscribe,
            commands::ipc_unsubscribe,
            commands::announce_native,
            close::close_window,
            smoke::smoke_report,
        ])
        .build(tauri::generate_context!());
    let app = match app {
        Ok(app) => app,
        Err(err) => return fail(&format!("could not start: {err}")),
    };
    app.run(on_event);
    ExitCode::SUCCESS
}

/// Ends the app, asks before the window closes and hands over dropped files.
fn on_event(handle: &AppHandle, event: RunEvent) {
    match event {
        RunEvent::Exit => {
            // The autosaves go only if the UI said that the window may close. The system
            // may end the app without asking (signing out), and a page may not answer:
            // then the work is kept for the next start (RFC-0002 §15).
            let settled = handle
                .try_state::<Closing>()
                .is_some_and(|closing| closing.settled());
            if let Some(core) = handle.try_state::<Core>() {
                if settled {
                    core.shutdown();
                } else {
                    core.leave();
                }
            }
        }
        // The UI asks about unsaved changes, then closes the window (B05-T09).
        RunEvent::WindowEvent {
            event: WindowEvent::CloseRequested { api, .. },
            ..
        } => {
            if let (Some(router), Some(closing)) = (
                handle.try_state::<Arc<Router>>(),
                handle.try_state::<Closing>(),
            ) && closing.request(&router, Instant::now()) == Decision::Ask
            {
                api.prevent_close();
            }
        }
        // A file dropped on the window goes to the UI on the `app` channel (C01-T13).
        RunEvent::WindowEvent {
            event: WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }),
            ..
        } => {
            if let (Some(router), Some(dropped)) = (
                handle.try_state::<Arc<Router>>(),
                drop::files_dropped(&paths),
            ) {
                router.emit(dropped);
            }
        }
        _ => {}
    }
}

/// The window title until the page sets its own: the product name, which is not translated
/// (12 §5).
const PRODUCT_NAME: &str = "SONARITHM";

/// Reports a start-up failure on standard error. The message names no user folder.
#[expect(
    clippy::print_stderr,
    reason = "start-up failures have no window to show them in"
)]
fn fail(message: &str) -> ExitCode {
    eprintln!("sonarithm-desktop: {message}");
    ExitCode::FAILURE
}
