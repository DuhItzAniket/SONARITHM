// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What the user is told when their settings were lost, replaced or not used (ADR-0017
//! "Settings notices"; F-239, F-286; NFR-11). The notices of the start come before any page
//! listens, so the app core holds them until `settings_notices`; later ones are events.
//! What happens to the files themselves is tested in `settings.rs`.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};
use sonarithm_app::ipc::{Event, IpcError, SettingsNotice};
use sonarithm_app::settings::Settings;
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

struct Harness {
    app: App,
    sink: CollectingSink,
    dir: TempDir,
}

impl Harness {
    /// Starts the app over a settings folder that `prepare` has filled.
    fn new(label: &str, prepare: impl FnOnce(&Path)) -> Self {
        let dir = TempDir::new(label);
        let config = dir.path().join("config");
        std::fs::create_dir_all(&config).unwrap();
        prepare(&config);
        let sink = CollectingSink::new();
        let app = App::new(
            AppConfig::new(config).with_audio(AudioOutput::null()),
            Arc::new(sink.clone()),
        )
        .unwrap();
        Self { app, sink, dir }
    }

    /// Starts the app over a settings file that holds `text`.
    fn with_settings(label: &str, text: &str) -> Self {
        Self::new(label, |config| {
            std::fs::write(config.join("settings.json"), text).unwrap();
        })
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.path().join("config").join(name)
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    /// What `settings_notices` replies: each notice without its error.
    fn take(&mut self) -> Vec<Value> {
        let reply = self.ok(&json!({ "command": "settings_notices" }));
        let notices = reply["notices"].as_array().unwrap();
        notices.iter().map(|n| n["notice"].clone()).collect()
    }

    /// The `settings_notice` events so far.
    fn events(&self) -> Vec<SettingsNotice> {
        self.sink
            .events()
            .into_iter()
            .filter_map(|event| match event {
                Event::SettingsNotice { notice, .. } => Some(notice),
                _ => None,
            })
            .collect()
    }

    /// Opens a project whose profile sets keys, which gives one notice.
    fn open_project_with_keys(&mut self) {
        let profile = json!({
            "format": "sonarithm-profile", "formatVersion": "1.0", "name": "Keys",
            "interaction": { "keymap": { "nav.next": "L" } }
        });
        let spec = json!({
            "specVersion": "0.1",
            "data": { "source": { "kind": "inline", "values": [{ "x": 1, "y": 2 }] } },
            "tracks": [{ "id": "y", "mark": "tone", "channels": { "pitch": { "field": "y" } } }]
        })
        .to_string();
        let path = self.dir.path().join("keys.sonarithm");
        for request in [
            json!({ "command": "spec_set", "args": { "text": spec } }),
            json!({ "command": "profile_save", "args": { "id": "project", "profile": profile } }),
            json!({ "command": "project_save_as", "args": { "path": path, "embedData": true } }),
            json!({ "command": "project_open", "args": { "path": path } }),
        ] {
            self.ok(&request);
        }
    }
}

fn settings_with(change: impl FnOnce(&mut Value)) -> String {
    let mut value = serde_json::to_value(Settings::default()).unwrap();
    change(&mut value);
    value.to_string()
}

const NEWER: &str = r#"{"settingsVersion": 99, "future": true}"#;

/// F-239: the notices of the start wait for the page, are given once, and none is an event.
#[test]
fn f_239_the_notices_of_the_start_wait_for_the_page() {
    let mut h = Harness::with_settings("notice-start", "broken");
    assert_eq!(h.events(), Vec::new(), "no page listens yet");
    let expected = json!({ "kind": "reset", "kept": true, "keptAs": "settings.damaged.json" });
    assert_eq!(h.take(), [expected]);
    // The page asks a second time, as after a reload.
    assert_eq!(h.take(), Vec::<Value>::new());
    assert_eq!(h.events(), Vec::new());
}

/// F-239: a notice raised after the page subscribed and before it asked is in the reply,
/// and not an event as well; the next one is an event, and not in a reply.
#[test]
fn f_239_a_notice_between_subscribing_and_asking_comes_once() {
    let mut h = Harness::new("notice-between", |_| {});
    h.open_project_with_keys();
    assert_eq!(h.events(), Vec::new());
    assert_eq!(h.take(), [json!({ "kind": "project_keys" })]);
    assert_eq!(h.events(), Vec::new());
    h.open_project_with_keys();
    assert_eq!(h.events(), [SettingsNotice::ProjectKeys]);
    assert_eq!(h.take(), Vec::<Value>::new());
}

/// F-286: each thing that can happen to the file at the start has its own notice.
#[test]
fn nfr_11_each_kind_of_settings_file_has_its_own_notice() {
    let mut h = Harness::with_settings("notice-newer", NEWER);
    assert_eq!(h.take(), [json!({ "kind": "newer" })]);

    let refused = settings_with(|s| s["keymap"] = json!({ "nav.next": "Tab" }));
    let mut h = Harness::with_settings("notice-keys", &refused);
    assert_eq!(
        h.take(),
        [json!({ "kind": "keys_refused", "source": "settings", "commands": ["nav.next"] })]
    );

    // A folder in the file's place cannot be read on any system.
    let mut h = Harness::new("notice-unreadable", |config| {
        std::fs::create_dir(config.join("settings.json")).unwrap();
    });
    assert_eq!(h.take(), [json!({ "kind": "unreadable" })]);
    assert!(h.file("settings.json").is_dir(), "left as it is");

    let mut h = Harness::new("notice-none", |_| {});
    assert_eq!(h.take(), Vec::<Value>::new(), "a first start says nothing");
}

/// Two notices at once: the damaged file, then the keys of the good copy that replaced it.
#[test]
fn nfr_11_two_notices_of_the_start_come_together_in_order() {
    let mut h = Harness::new("notice-two", |config| {
        let good = settings_with(|s| s["keymap"] = json!({ "nav.next": "Tab" }));
        std::fs::write(config.join("settings.json.bak"), good).unwrap();
        std::fs::write(config.join("settings.json"), "broken").unwrap();
    });
    let kinds: Vec<Value> = h.take().iter().map(|n| n["kind"].clone()).collect();
    assert_eq!(kinds, ["restored", "keys_refused"]);
}

/// AGENTS rule 9: a notice names the kept copy, never the folder it is in.
#[test]
fn nfr_11_a_notice_never_holds_a_path() {
    for text in ["broken", NEWER] {
        let mut h = Harness::with_settings("notice-path", text);
        let folder = h.dir.path().file_name().unwrap().to_string_lossy();
        let folder = folder.into_owned();
        let reply = h.ok(&json!({ "command": "settings_notices" })).to_string();
        assert!(!reply.contains(&folder), "a folder leaked: {reply}");
    }
}
