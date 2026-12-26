// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What the project UI relies on so that nothing is lost silently (B05-T09; ADR-0017
//! "Project state, saving and closing", RFC-0002 §15).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonarithm_app::ipc::{Event, IpcError};
use sonarithm_app::project::Autosaves;
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

/// Long enough that the timer never writes during a test.
const NEVER: Duration = Duration::from_secs(3600);

/// A running copy of the app.
struct Running {
    app: App,
    sink: CollectingSink,
}

impl Running {
    /// A running copy of the app on `dir`'s settings and autosaves.
    fn start(dir: &Path) -> Self {
        Self::with_gap(dir, NEVER)
    }

    fn with_gap(dir: &Path, gap: Duration) -> Self {
        let sink = CollectingSink::new();
        let config = AppConfig::new(dir.join("config"))
            .with_audio(AudioOutput::null())
            .with_data_dir(dir.join("data"))
            .with_autosave_gap(gap);
        let app = App::new(config, Arc::new(sink.clone())).unwrap();
        Self { app, sink }
    }

    fn send(&mut self, command: &str, args: Value) -> Result<Value, IpcError> {
        let mut request = json!({ "command": command });
        if !args.is_null() {
            request["args"] = args;
        }
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, command: &str, args: Value) -> Value {
        self.send(command, args)
            .unwrap_or_else(|err| panic!("{command}: {err}"))
    }

    fn open(&mut self, path: &Path) -> Value {
        self.ok("dataset_open", json!({ "path": path }))
    }

    fn set_spec(&mut self, name: &str) {
        self.ok("spec_set", json!({ "text": spec(name) }));
    }

    fn spec(&mut self) -> Value {
        self.ok("spec_get", Value::Null)["text"].clone()
    }

    fn project(&mut self) -> Value {
        self.ok("project_get", Value::Null)
    }

    fn save_as(&mut self, path: &Path, embed: bool) -> Value {
        self.ok(
            "project_save_as",
            json!({ "path": path, "embedData": embed, "overwrite": false }),
        )
    }

    fn save(&mut self) -> Result<Value, IpcError> {
        self.send("project_save", Value::Null)
    }

    /// The autosaves offered after a crash.
    fn offered(&mut self) -> Vec<Value> {
        self.ok("project_recovery", Value::Null)["autosaves"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn recover(&mut self, id: &Value) -> Value {
        self.ok("project_recover", json!({ "id": id }))
    }

    /// Ends as a crash does, with what it has written so far.
    fn crash(self) {
        drop(self.app);
    }

    fn projects_sent(&self) -> Vec<Value> {
        self.sink
            .events()
            .into_iter()
            .filter_map(|event| match event {
                Event::ProjectChanged { project } => Some(serde_json::to_value(project).unwrap()),
                _ => None,
            })
            .collect()
    }
}

/// A spec over dataset `d1`, told from others by its name.
fn spec(name: &str) -> String {
    json!({
        "specVersion": "0.1",
        "name": name,
        "data": { "source": { "kind": "dataset", "id": "d1" } },
        "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }]
    })
    .to_string()
}

fn csv(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, "day,temp\n1,8.5\n2,9.25\n3,7.0\n").unwrap();
    path
}

/// Each dataset's storage in the project file at `path`.
fn storages(path: &Path) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let manifest: Value =
        serde_json::from_reader(archive.by_name("manifest.json").unwrap()).unwrap();
    manifest["datasets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|dataset| dataset["storage"].as_str().unwrap().to_owned())
        .collect()
}

/// A copy of the app with one dataset, a spec over it and an autosave of both, crashed.
fn crashed(dir: &Path, name: &str) {
    let mut copy = Running::start(dir);
    copy.open(&csv(dir, "temps.csv"));
    copy.set_spec(name);
    assert!(copy.app.autosave_now());
    copy.crash();
}

#[test]
fn b05_t09_save_after_including_the_data_still_includes_it() {
    let dir = TempDir::new("ui-embed");
    let mut copy = Running::start(dir.path());
    copy.open(&csv(dir.path(), "temps.csv"));
    copy.set_spec("first");
    let file = dir.path().join("p.sonarithm");
    let saved = copy.save_as(&file, true);
    assert_eq!(saved["embedsData"], true);
    assert_eq!(storages(&file), ["embedded"]);
    copy.set_spec("second");
    copy.save().unwrap();
    assert_eq!(storages(&file), ["embedded"], "a plain Save kept the data");
    // And the other choice stays a link.
    let linked = dir.path().join("q.sonarithm");
    copy.save_as(&linked, false);
    copy.set_spec("third");
    assert_eq!(copy.save().unwrap()["datasets"][0]["linked"], true);
    assert_eq!(storages(&linked), ["linked"]);
}

#[test]
fn b05_t09_a_project_with_both_kinds_keeps_each_as_it_was() {
    let dir = TempDir::new("ui-mixed");
    let file = dir.path().join("p.sonarithm");
    let mut copy = Running::start(dir.path());
    copy.open(&csv(dir.path(), "a.csv"));
    copy.set_spec("first");
    copy.save_as(&file, true);
    // Reopened, the embedded data has no file any more; the new data has.
    copy.ok("project_open", json!({ "path": file }));
    copy.open(&csv(dir.path(), "b.csv"));
    let mixed = dir.path().join("mixed.sonarithm");
    let summary = copy.save_as(&mixed, false);
    assert_eq!(storages(&mixed), ["embedded", "linked"]);
    assert_eq!(summary["datasets"][0]["canLink"], false);
    assert_eq!(summary["datasets"][1]["canLink"], true);

    let opened = copy.ok("project_open", json!({ "path": mixed }));
    assert_eq!(opened["embedsData"], Value::Null, "both kinds: no choice");
    assert_eq!(opened["needsDataChoice"], false);
    copy.set_spec("second");
    copy.save().unwrap();
    assert_eq!(storages(&mixed), ["embedded", "linked"]);

    // Data new to it is asked about, and the others still keep their storage.
    copy.open(&csv(dir.path(), "c.csv"));
    let before = std::fs::read(&mixed).unwrap();
    assert_eq!(copy.save().unwrap_err().code, "SNR-APP-101");
    assert_eq!(std::fs::read(&mixed).unwrap(), before);
    copy.ok("project_data_choice", json!({ "embedData": true }));
    copy.save().unwrap();
    assert_eq!(storages(&mixed), ["embedded", "linked", "embedded"]);
}

#[test]
fn b05_t09_data_added_to_a_project_without_any_is_never_copied_unasked() {
    let dir = TempDir::new("ui-nodata");
    let file = dir.path().join("p.sonarithm");
    let data = csv(dir.path(), "private.csv");
    let mut copy = Running::start(dir.path());
    copy.set_spec("no data");
    // Save as had nothing to choose about, so it leaves no choice behind.
    let saved = copy.save_as(&file, true);
    assert_eq!(saved["embedsData"], Value::Null);
    for reopened in [false, true] {
        if reopened {
            copy.ok("project_open", json!({ "path": file }));
        }
        let opened = copy.project();
        assert_eq!(opened["embedsData"], Value::Null);
        assert_eq!(opened["needsDataChoice"], false);
        let before = std::fs::read(&file).unwrap();
        copy.open(&data);
        assert_eq!(copy.project()["needsDataChoice"], true);
        let refused = copy.save().unwrap_err();
        assert_eq!(refused.code, "SNR-APP-101");
        assert_eq!(std::fs::read(&file).unwrap(), before, "nothing was written");
        assert_eq!(copy.project()["unsaved"], true);
    }
    // Asked once; the saves after it follow the answer.
    let chosen = copy.ok("project_data_choice", json!({ "embedData": false }));
    assert_eq!(chosen["needsDataChoice"], false);
    copy.save().unwrap();
    assert_eq!(storages(&file), ["linked"]);
    copy.open(&csv(dir.path(), "more.csv"));
    copy.save().unwrap();
    assert_eq!(storages(&file), ["linked", "linked"]);
}

#[test]
fn b05_t09_files_only_opened_are_not_work_to_lose() {
    let dir = TempDir::new("ui-work");
    let mut copy = Running::start(dir.path());
    assert_eq!(copy.project()["unsavedWork"], false);
    copy.open(&csv(dir.path(), "temps.csv"));
    let opened = copy.project();
    assert_eq!(opened["unsaved"], true);
    assert_eq!(opened["unsavedWork"], false, "the file is where it was");
    copy.set_spec("mine");
    assert_eq!(copy.project()["unsavedWork"], true);
    copy.save_as(&dir.path().join("p.sonarithm"), true);
    assert_eq!(copy.project()["unsavedWork"], false);
    // In a project with a file, another dataset is a change to it.
    copy.open(&csv(dir.path(), "more.csv"));
    assert_eq!(copy.project()["unsavedWork"], true);
    // A formula someone typed is work, with no spec yet.
    copy.ok("project_new", Value::Null);
    copy.ok(
        "function_open",
        json!({ "expr": "sin(x)", "domain": [0, 10] }),
    );
    assert_eq!(copy.project()["unsavedWork"], true);
}

#[test]
fn b05_t09_a_save_never_replaces_a_file_unasked_and_a_failed_one_changes_nothing() {
    let dir = TempDir::new("ui-overwrite");
    let mut copy = Running::start(dir.path());
    copy.open(&csv(dir.path(), "temps.csv"));
    copy.set_spec("mine");
    let before = copy.project();
    let taken = dir.path().join("taken.sonarithm");
    std::fs::write(&taken, "someone else's").unwrap();
    let args =
        |overwrite: bool| json!({ "path": taken, "embedData": true, "overwrite": overwrite });
    let refused = copy.send("project_save_as", args(false)).unwrap_err();
    assert_eq!(refused.code, "SNR-APP-023");
    assert_eq!(refused.message, "taken.sonarithm already exists.");
    assert_eq!(std::fs::read(&taken).unwrap(), b"someone else's");
    assert!(!dir.path().join("taken.sonarithm.tmp").exists());
    assert_eq!(
        copy.project(),
        before,
        "no name, file or choice was taken over"
    );
    // Asked and answered.
    let saved = copy.ok("project_save_as", args(true));
    assert_eq!(saved["name"], "taken");
    assert_eq!(storages(&taken), ["embedded"]);
}

#[test]
fn b05_t09_the_project_is_sent_only_when_it_differs() {
    let dir = TempDir::new("ui-events");
    let mut copy = Running::start(dir.path());
    assert!(copy.projects_sent().is_empty(), "nothing changed yet");
    copy.open(&csv(dir.path(), "temps.csv"));
    assert_eq!(copy.projects_sent().len(), 1);
    copy.set_spec("one");
    let sent = copy.projects_sent();
    assert_eq!(sent.len(), 2);
    let mut now = copy.project();
    now.as_object_mut().unwrap().remove("reply");
    assert_eq!(sent[1], now);
    // Reading, playing, and further edits that leave the summary as it is send nothing.
    copy.spec();
    copy.ok("compile", Value::Null);
    copy.ok("transport_play", Value::Null);
    copy.ok("transport_stop", Value::Null);
    copy.set_spec("two");
    assert_eq!(copy.projects_sent().len(), 2);
    copy.save_as(&dir.path().join("p.sonarithm"), true);
    let sent = copy.projects_sent();
    assert_eq!(sent.len(), 3);
    assert_eq!(sent[2]["unsaved"], false);
    assert_eq!(sent[2]["fileName"], "p.sonarithm");
}

#[test]
fn b05_t09_an_unanswered_recovery_offer_survives_a_save_and_a_clean_exit() {
    let dir = TempDir::new("ui-offer");
    crashed(dir.path(), "lost");
    let mut next = Running::start(dir.path());
    let offered = next.offered();
    assert_eq!(offered.len(), 1);
    // The user goes on without answering: works, saves, starts another project, quits.
    next.open(&csv(dir.path(), "other.csv"));
    next.set_spec("other");
    assert!(next.app.autosave_now());
    next.save_as(&dir.path().join("other.sonarithm"), true);
    assert_eq!(next.offered(), offered);
    next.ok("project_new", Value::Null);
    assert_eq!(next.offered(), offered);
    next.app.shutdown();

    let mut third = Running::start(dir.path());
    assert_eq!(third.offered(), offered);
    let recovered = third.recover(&offered[0]["id"]);
    assert_eq!(recovered["unsaved"], true);
    assert_eq!(third.spec(), spec("lost"));
    // What the autosave embedded is not what the user chose for the file.
    assert_eq!(recovered["embedsData"], Value::Null);
    assert_eq!(recovered["datasets"][0]["canLink"], false);
    assert!(third.offered().is_empty(), "answered");
    // It is this session's work now: a second crash offers it again.
    third.crash();
    let mut fourth = Running::start(dir.path());
    assert_eq!(fourth.offered().len(), 1);
    assert!(
        fourth.ok("project_discard_recovery", Value::Null)["autosaves"]
            .as_array()
            .unwrap()
            .is_empty(),
        "all are deleted"
    );
    fourth.app.shutdown();
    assert!(
        Running::start(dir.path()).offered().is_empty(),
        "nothing is offered"
    );
}

#[test]
fn b05_t09_a_second_copy_is_not_offered_the_first_ones_work() {
    let dir = TempDir::new("ui-copies");
    let mut first = Running::start(dir.path());
    first.open(&csv(dir.path(), "temps.csv"));
    first.set_spec("running");
    assert!(first.app.autosave_now());
    let mut second = Running::start(dir.path());
    assert!(second.offered().is_empty(), "the first is still running");
    second.ok("project_discard_recovery", Value::Null);
    second.set_spec("mine");
    assert!(second.app.autosave_now());
    second.app.shutdown();
    // Neither discarding nor leaving touched the first one's autosave.
    first.crash();
    let mut third = Running::start(dir.path());
    let offered = third.offered();
    assert_eq!(offered.len(), 1);
    third.recover(&offered[0]["id"]);
    assert_eq!(third.spec(), spec("running"));
}

#[test]
fn b05_t09_one_autosave_is_kept_for_each_crashed_session() {
    let dir = TempDir::new("ui-newest");
    let mut copy = Running::start(dir.path());
    copy.open(&csv(dir.path(), "temps.csv"));
    for name in ["one", "two", "three"] {
        copy.set_spec(name);
        assert!(copy.app.autosave_now());
    }
    copy.crash();
    // File times order the sessions.
    std::thread::sleep(Duration::from_millis(50));
    crashed(dir.path(), "later");
    let mut next = Running::start(dir.path());
    let offered = next.offered();
    assert_eq!(offered.len(), 2);
    next.recover(&offered[0]["id"]);
    assert_eq!(next.spec(), spec("later"), "newest first");
    next.recover(&offered[1]["id"]);
    assert_eq!(
        next.spec(),
        spec("three"),
        "the last one that session wrote"
    );
}

#[test]
fn b05_t09_autosaves_of_older_versions_are_offered_too() {
    let dir = TempDir::new("ui-older");
    let mut copy = Running::start(dir.path());
    let file = dir.path().join("p.sonarithm");
    copy.set_spec("older");
    copy.save_as(&file, true);
    copy.app.shutdown();
    // Before RFC-0002 §15 they lay in the autosave folder itself.
    let root = dir.path().join("data").join("autosave");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("autosave-3.sonarithm"), "an older one").unwrap();
    std::fs::copy(&file, root.join("autosave-4.sonarithm")).unwrap();
    let mut next = Running::start(dir.path());
    let offered = next.offered();
    assert_eq!(offered.len(), 1);
    next.recover(&offered[0]["id"]);
    assert_eq!(next.spec(), spec("older"));
    assert!(next.offered().is_empty(), "nothing is offered");
}

/// The first dataset's manifest entry in the project file at `path`.
fn first_entry(path: &Path) -> Value {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let manifest: Value =
        serde_json::from_reader(archive.by_name("manifest.json").unwrap()).unwrap();
    manifest["datasets"][0].clone()
}

/// A project in `<dir>/old` linked to `<dir>/raw/temps.csv`, which has gone since; returns
/// the project's file and the data's.
fn with_missing_data(dir: &Path) -> (PathBuf, PathBuf) {
    for folder in ["old", "raw", "new"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    let data = csv(&dir.join("raw"), "temps.csv");
    let file = dir.join("old").join("p.sonarithm");
    let mut copy = Running::start(dir);
    copy.open(&data);
    copy.set_spec("first");
    copy.save_as(&file, false);
    copy.app.shutdown();
    assert_eq!(first_entry(&file)["link"], "../raw/temps.csv");
    std::fs::rename(&data, dir.join("raw").join("away.csv")).unwrap();
    (file, data)
}

#[test]
fn b05_t09_the_link_of_missing_data_still_leads_to_it_from_another_folder() {
    let dir = TempDir::new("ui-relocated");
    let (file, data) = with_missing_data(dir.path());
    let mut copy = Running::start(dir.path());
    let opened = copy.ok("project_open", json!({ "path": file }));
    assert_eq!(opened["datasets"][0]["available"], false);
    // Two levels down, so that the recorded link would lead nowhere.
    let deeper = dir.path().join("new").join("deeper");
    std::fs::create_dir_all(&deeper).unwrap();
    let moved = deeper.join("p.sonarithm");
    let saved = copy.save_as(&moved, false);
    assert_eq!(saved["diagnostics"], json!([]), "nothing is lost");
    assert_eq!(first_entry(&moved)["link"], "../../raw/temps.csv");
    // The old project is as it was.
    assert_eq!(first_entry(&file)["link"], "../raw/temps.csv");
    // The file comes back unchanged: both open with it.
    std::fs::rename(dir.path().join("raw").join("away.csv"), &data).unwrap();
    for path in [&moved, &file] {
        let opened = copy.ok("project_open", json!({ "path": path }));
        assert_eq!(opened["datasets"][0]["available"], true);
        assert_eq!(opened["datasets"][0]["linked"], true);
    }
}

#[test]
fn b05_t09_missing_data_is_relinked_after_a_save_elsewhere_and_a_recovery() {
    let dir = TempDir::new("ui-relocated-relink");
    let (file, data) = with_missing_data(dir.path());
    let mut copy = Running::start(dir.path());
    copy.ok("project_open", json!({ "path": file }));
    copy.save_as(&dir.path().join("p.sonarithm"), false);
    copy.set_spec("second");
    assert!(copy.app.autosave_now());
    // Back with other values, so that it opens nowhere by itself.
    std::fs::write(&data, "day,temp\n1,1\n2,2\n3,3\n").unwrap();
    let check = copy.ok("dataset_relink_check", json!({ "id": "d1" }));
    assert_eq!(check["rows"], 3);
    copy.crash();

    let mut next = Running::start(dir.path());
    let id = next.offered()[0]["id"].clone();
    let recovered = next.recover(&id);
    assert_eq!(recovered["datasets"][0]["available"], false);
    let check = next.ok("dataset_relink_check", json!({ "id": "d1" }));
    assert_eq!(check["rows"], 3, "the recovered link leads to the file");
    let relinked = next.ok("dataset_relink", json!({ "id": "d1" }));
    assert_eq!(relinked["project"]["datasets"][0]["available"], true);
}

#[test]
fn b05_t09_a_link_that_cannot_be_written_is_left_out_and_named() {
    let dir = TempDir::new("ui-unlinkable");
    let (file, _) = with_missing_data(dir.path());
    // Stands for a file on another drive: no relative path leads to it either.
    let link = "Q:/private/temps.csv";
    let crafted = dir.path().join("old").join("crafted.sonarithm");
    with_link(&file, &crafted, link);
    let mut copy = Running::start(dir.path());
    copy.ok("project_open", json!({ "path": crafted }));
    let moved = dir.path().join("new").join("p.sonarithm");
    let saved = copy.save_as(&moved, false);
    let warnings = saved["diagnostics"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0]["code"], "SNR-APP-034");
    let message = warnings[0]["message"].as_str().unwrap();
    assert!(message.contains("`temps.csv`"), "{message}");
    assert!(!message.contains("private"), "file names only: {message}");
    let entry = first_entry(&moved);
    assert_eq!(entry["storage"], "linked");
    assert_eq!(entry["link"], Value::Null);
    assert_eq!(entry["name"], "temps.csv");
    // It opens, with the data unavailable, and can be saved again.
    let opened = copy.ok("project_open", json!({ "path": moved }));
    assert_eq!(opened["datasets"][0]["available"], false);
    copy.set_spec("second");
    copy.save().unwrap();
}

#[test]
fn b05_t09_a_copy_saved_elsewhere_does_not_carry_the_old_files_name() {
    let dir = TempDir::new("ui-name");
    let mut copy = Running::start(dir.path());
    copy.set_spec("one");
    let first = copy.save_as(&dir.path().join("private.sonarithm"), true);
    assert_eq!(first["name"], "private");
    let shared = dir.path().join("shared.sonarithm");
    assert_eq!(copy.save_as(&shared, true)["name"], "shared");
    let mut other = Running::start(dir.path());
    let opened = other.ok("project_open", json!({ "path": shared }));
    assert_eq!(opened["name"], "shared", "in the file too");
}

/// A copy of the project file `from` at `to` whose first dataset has `link`.
fn with_link(from: &Path, to: &Path, link: &str) {
    use std::io::{Read as _, Write as _};
    let mut archive = zip::ZipArchive::new(std::fs::File::open(from).unwrap()).unwrap();
    let mut out = zip::ZipWriter::new(std::fs::File::create(to).unwrap());
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = member.name().unwrap().into_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == "manifest.json" {
            let mut manifest: Value = serde_json::from_slice(&bytes).unwrap();
            manifest["datasets"][0]["link"] = json!(link);
            bytes = serde_json::to_vec(&manifest).unwrap();
        }
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        out.start_file(name, options).unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.finish().unwrap();
}

/// How many autosaves lie in every session's folder.
fn on_disk(dir: &Path) -> usize {
    let Ok(sessions) = std::fs::read_dir(dir.join("data").join("autosave")) else {
        return 0;
    };
    sessions
        .filter_map(Result::ok)
        .filter_map(|session| std::fs::read_dir(session.path()).ok())
        .flatten()
        .filter_map(Result::ok)
        .filter(|file| {
            let name = file.file_name().to_string_lossy().into_owned();
            name.starts_with("autosave-") && name.ends_with(".sonarithm")
        })
        .count()
}

fn wait_for(limit: Duration, done: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while !done() {
        if start.elapsed() > limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

#[test]
fn b05_t09_the_last_change_is_autosaved_without_another_and_nothing_more_is() {
    let dir = TempDir::new("ui-timer");
    let gap = Duration::from_millis(400);
    let mut copy = Running::with_gap(dir.path(), gap);
    copy.set_spec("first");
    assert!(wait_for(Duration::from_secs(10), || on_disk(dir.path()) == 1));
    copy.set_spec("second");
    copy.set_spec("last");
    // No change follows these two: the timer writes them, once.
    assert!(wait_for(Duration::from_secs(10), || on_disk(dir.path()) == 2));
    std::thread::sleep(gap * 4);
    assert_eq!(on_disk(dir.path()), 2, "nothing changed, nothing written");
    copy.crash();
    let mut next = Running::start(dir.path());
    let id = next.offered()[0]["id"].clone();
    next.recover(&id);
    assert_eq!(next.spec(), spec("last"));
}

#[test]
fn b05_t09_nothing_unsaved_is_autosaved_after_a_save() {
    let dir = TempDir::new("ui-after-save");
    let gap = Duration::from_millis(400);
    let mut copy = Running::with_gap(dir.path(), gap);
    copy.set_spec("first");
    assert!(wait_for(Duration::from_secs(10), || on_disk(dir.path()) == 1));
    copy.set_spec("second");
    copy.save_as(&dir.path().join("p.sonarithm"), true);
    std::thread::sleep(gap * 4);
    assert_eq!(on_disk(dir.path()), 0);
}

#[test]
fn b05_t09_a_window_closed_without_an_answer_keeps_the_work() {
    let dir = TempDir::new("ui-leave");
    let mut copy = Running::start(dir.path());
    copy.set_spec("first");
    assert!(copy.app.autosave_now());
    // Not written yet: the gap is an hour.
    copy.set_spec("last");
    copy.app.leave();
    let mut next = Running::start(dir.path());
    let id = next.offered()[0]["id"].clone();
    next.recover(&id);
    assert_eq!(next.spec(), spec("last"));
    // With nothing unsaved it is an ordinary exit.
    next.save_as(&dir.path().join("p.sonarithm"), true);
    next.app.leave();
    let mut third = Running::start(dir.path());
    assert!(third.offered().is_empty(), "nothing is offered");
    third.open(&csv(dir.path(), "temps.csv"));
    third.app.leave();
    assert!(
        Running::start(dir.path()).offered().is_empty(),
        "nothing is offered"
    );
}

#[test]
fn b05_t09_a_held_autosave_cannot_be_taken_by_another_copy() {
    let dir = TempDir::new("ui-held");
    crashed(dir.path(), "lost");
    let root = dir.path().join("data").join("autosave");
    let (one, other) = (Autosaves::new(root.clone()), Autosaves::new(root));
    let id = one.earlier()[0].id;
    let held = one.open_earlier(id).unwrap();
    assert!(other.earlier().is_empty(), "nothing is offered");
    assert!(other.open_earlier(id).is_none());
    other.discard_earlier();
    assert!(
        held.path.is_file(),
        "still there for the copy that reads it"
    );
    held.discard();
    assert!(one.earlier().is_empty(), "nothing is offered");
}

/// A CSV file with `rows` rows, told from others by how many it has.
fn rows_csv(dir: &Path, name: &str, rows: u32) -> PathBuf {
    use std::fmt::Write as _;
    let path = dir.join(name);
    let mut text = "day,temp\n".to_owned();
    for day in 1..=rows {
        let _ = writeln!(text, "{day},{}", day * 2);
    }
    std::fs::write(&path, text).unwrap();
    path
}

/// A spec that plays dataset `id`.
fn plays(id: &str) -> String {
    json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "dataset", "id": id } },
        "substrate": { "time": { "field": "day" } },
        "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }]
    })
    .to_string()
}

/// Each open dataset's ID and rows.
fn open_data(copy: &mut Running) -> Vec<(String, u64)> {
    copy.ok("dataset_list", Value::Null)["datasets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|dataset| {
            (
                dataset["id"].as_str().unwrap().to_owned(),
                dataset["rows"].as_u64().unwrap(),
            )
        })
        .collect()
}

/// F-302: closing leaves a gap in the IDs. After the project is opened again, a new file must
/// not take the ID of another, whose data it would replace in the sound and in the file.
#[test]
fn f_302_a_new_file_never_takes_the_id_of_another() {
    let dir = TempDir::new("ui-ids");
    let mut copy = Running::start(dir.path());
    copy.open(&rows_csv(dir.path(), "a.csv", 2));
    copy.open(&rows_csv(dir.path(), "b.csv", 3));
    copy.ok("spec_set", json!({ "text": plays("d2") }));
    copy.ok("dataset_close", json!({ "id": "d1" }));
    let file = dir.path().join("p.sonarithm");
    copy.save_as(&file, true);

    copy.ok("project_open", json!({ "path": file }));
    let before = copy.ok("compile", Value::Null);
    assert_eq!(before["ok"], true, "{before}");
    let opened = copy.open(&rows_csv(dir.path(), "c.csv", 5));
    assert_eq!(opened["id"], "d3", "{opened}");
    let after = copy.ok("compile", Value::Null);
    assert_eq!(
        after["score"], before["score"],
        "the spec still plays b.csv"
    );

    // Both are in the file, each with its own data.
    copy.save().unwrap();
    copy.ok("project_open", json!({ "path": file }));
    assert_eq!(
        open_data(&mut copy),
        [("d2".to_owned(), 3), ("d3".to_owned(), 5)]
    );
}

/// F-302: the spec of a project whose data was closed never plays another file instead.
#[test]
fn f_302_a_new_file_never_plays_in_place_of_closed_data() {
    let dir = TempDir::new("ui-ids-spec");
    let mut copy = Running::start(dir.path());
    copy.open(&rows_csv(dir.path(), "a.csv", 2));
    copy.ok("spec_set", json!({ "text": plays("d1") }));
    copy.ok("dataset_close", json!({ "id": "d1" }));
    let file = dir.path().join("p.sonarithm");
    copy.save_as(&file, true);
    copy.ok("project_open", json!({ "path": file }));
    let opened = copy.open(&rows_csv(dir.path(), "b.csv", 3));
    assert_eq!(opened["id"], "d2", "{opened}");
    assert_eq!(copy.ok("compile", Value::Null)["ok"], false);
}

/// RFC-0002 §15: a crash does not bring back a file the user closed. The gap is an hour, so
/// the autosave without it does not wait for the timer, and the older ones are gone.
#[test]
fn f_300_a_closed_dataset_is_in_no_autosave() {
    let dir = TempDir::new("ui-closed");
    let mut copy = Running::start(dir.path());
    copy.open(&rows_csv(dir.path(), "private.csv", 2));
    copy.open(&rows_csv(dir.path(), "b.csv", 3));
    for name in ["first", "second"] {
        copy.set_spec(name);
        assert!(copy.app.autosave_now());
    }
    assert!(on_disk(dir.path()) >= 2);
    copy.ok("dataset_close", json!({ "id": "d1" }));
    assert!(wait_for(Duration::from_secs(10), || on_disk(dir.path()) == 1));
    copy.crash();

    let mut next = Running::start(dir.path());
    let id = next.offered()[0]["id"].clone();
    let recovered = next.recover(&id);
    let names: Vec<&Value> = recovered["datasets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|dataset| &dataset["name"])
        .collect();
    assert_eq!(names, ["b.csv"]);
    assert_eq!(next.spec(), spec("second"), "the rest of the work is there");
}

/// Without a spec there can be no new autosave, so the old ones go.
#[test]
fn f_300_closed_data_stays_in_no_autosave_without_a_spec_either() {
    let dir = TempDir::new("ui-closed-no-spec");
    let mut copy = Running::start(dir.path());
    copy.open(&rows_csv(dir.path(), "private.csv", 2));
    copy.set_spec("first");
    assert!(copy.app.autosave_now());
    copy.ok("history_undo", Value::Null);
    assert_eq!(copy.spec(), Value::Null);
    copy.ok("dataset_close", json!({ "id": "d1" }));
    assert_eq!(on_disk(dir.path()), 0);
}
