// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `SoundFont` instruments in the app (C04-T04; ADR-0017, approved by the coordinator
//! 2026-12-10): a relative instrument path is read from the saved project's folder, never
//! from the app's working directory; an unsaved session reads nothing and says which track
//! plays the mallet, once; an absolute path is read as written; a file that cannot be read
//! is reported, not swallowed.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use sonarithm_app::ipc::{Event, IpcError};
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, CollectingSink};

struct Harness {
    app: App,
    sink: CollectingSink,
    dir: TempDir,
}

impl Harness {
    fn new(label: &str) -> Self {
        let dir = TempDir::new(label);
        let sink = CollectingSink::new();
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let app = App::new(config, Arc::new(sink.clone())).unwrap();
        Self { app, sink, dir }
    }

    fn send(&mut self, request: &Value) -> Result<Value, IpcError> {
        self.app.dispatch_json(&request.to_string())
    }

    fn ok(&mut self, request: &Value) -> Value {
        self.send(request)
            .unwrap_or_else(|err| panic!("{request} failed: {err}"))
    }

    /// Sets a spec whose track `font` plays the `SoundFont` at `path`, and compiles it.
    fn compile(&mut self, path: &str) -> Value {
        let spec = json!({
            "specVersion": "0.2",
            "mode": "presentation",
            "data": { "source": { "kind": "inline", "values": [
                { "t": 0, "v": 1.0 }, { "t": 1, "v": 2.0 }, { "t": 2, "v": 1.5 }
            ] } },
            "substrate": { "time": { "field": "t" } },
            "instruments": { "sine": { "kind": "soundfont", "path": path } },
            "tracks": [
                { "id": "font", "mark": "tone", "instrument": "sine",
                  "channels": { "pitch": { "field": "v" } } }
            ]
        });
        self.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
        let report = self.ok(&json!({ "command": "compile" }));
        assert_eq!(report["ok"], true, "{report}");
        report
    }

    /// The codes of the compile report's diagnostics.
    fn codes(report: &Value) -> Vec<String> {
        report["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|d| d["code"].as_str().map(str::to_owned))
            .collect()
    }

    /// Waits up to 3 s for `text` to have been announced `times` times, and no more.
    fn wait_until_said(&self, text: &str, times: usize) {
        let start = std::time::Instant::now();
        while self.said(text) < times && start.elapsed().as_secs() < 3 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(self.said(text), times, "{text}");
    }

    /// The announcements so far that mention `text`.
    fn said(&self, text: &str) -> usize {
        self.sink
            .events()
            .into_iter()
            .filter(
                |event| matches!(event, Event::Announcement(info) if info.speech.contains(text)),
            )
            .count()
    }
}

/// A one-voice sine `SoundFont` in `dir/name`.
fn write_sf2(dir: &Path, name: &str) {
    std::fs::write(
        dir.join(name),
        sonarithm_axonote::sf2::sine_sf2(48_000, 440.0, 11),
    )
    .unwrap();
}

#[test]
fn c04_t04_a_saved_project_reads_its_soundfont_from_its_folder() {
    let mut h = Harness::new("instruments-saved");
    let project = h.dir.path().join("work");
    std::fs::create_dir_all(&project).unwrap();
    write_sf2(&project, "sine.sf2");
    h.compile("sine.sf2");
    h.ok(&json!({ "command": "project_save_as",
        "args": { "path": project.join("song.sonarithm"), "embedData": true } }));
    let report = h.compile("sine.sf2");
    let codes = Harness::codes(&report);
    assert!(
        !codes
            .iter()
            .any(|c| c == "SNR-APP-099" || c == "SNR-APP-100"),
        "read from the project's folder: {report}"
    );
    // Playback opens with it on the null device.
    h.ok(&json!({ "command": "transport_play" }));
}

#[test]
fn c04_t04_an_unsaved_session_reads_nothing_and_says_which_track_once() {
    let mut h = Harness::new("instruments-unsaved");
    // A file with that name in the working directory must never be what is read; the
    // session has no folder, so nothing is.
    let report = h.compile("sine.sf2");
    let warning = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "SNR-APP-099")
        .unwrap_or_else(|| panic!("no SNR-APP-099: {report}"))
        .clone();
    assert_eq!(warning["severity"], "warning");
    assert_eq!(warning["pointer"], "/instruments/sine");
    let message = warning["message"].as_str().unwrap();
    assert!(message.contains("track font"), "{message}");
    assert!(
        !message.contains(".sf2"),
        "the track by name, not the file: {message}"
    );
    assert!(
        report["counts"]["warnings"].as_u64().unwrap() >= 1,
        "{report}"
    );
    // Said once: a recompile with the same problem keeps quiet.
    let start = std::time::Instant::now();
    while h.said("Save the project") == 0 && start.elapsed().as_secs() < 3 {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(h.said("Save the project"), 1);
    h.compile("sine.sf2");
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(h.said("Save the project"), 1, "not repeated");
}

#[test]
fn c04_t04_an_absolute_path_is_read_as_written() {
    let mut h = Harness::new("instruments-absolute");
    write_sf2(h.dir.path(), "abs.sf2");
    let path = h.dir.path().join("abs.sf2");
    let report = h.compile(path.to_str().unwrap());
    let codes = Harness::codes(&report);
    assert!(
        !codes
            .iter()
            .any(|c| c == "SNR-APP-099" || c == "SNR-APP-100"),
        "{report}"
    );
    // The spec's author is warned that the path is absolute (SNR-SPEC-052).
    assert!(codes.iter().any(|c| c == "SNR-SPEC-052"), "{report}");
}

#[test]
fn c04_t04_a_missing_soundfont_is_reported_not_swallowed() {
    let mut h = Harness::new("instruments-missing");
    let project = h.dir.path().join("work");
    std::fs::create_dir_all(&project).unwrap();
    h.compile("missing.sf2");
    h.ok(&json!({ "command": "project_save_as",
        "args": { "path": project.join("song.sonarithm"), "embedData": true } }));
    let report = h.compile("missing.sf2");
    let warning = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "SNR-APP-100")
        .unwrap_or_else(|| panic!("no SNR-APP-100: {report}"))
        .clone();
    let message = warning["message"].as_str().unwrap();
    assert!(message.contains("missing.sf2"), "{message}");
    let folder = project.to_string_lossy();
    assert!(
        !message.contains(&*folder),
        "the file alone, no folder: {message}"
    );
}

/// ADR-0014 amendment (2026-12-26): playback tells the user about the mallet, but a file
/// cannot, so an unsaved session's export is refused and writes nothing. Saved, it exports.
#[test]
fn c04_t04_an_unsaved_session_exports_no_file_without_its_soundfont() {
    let mut h = Harness::new("instruments-export");
    let project = h.dir.path().join("work");
    std::fs::create_dir_all(&project).unwrap();
    write_sf2(&project, "sine.sf2");
    h.compile("sine.sf2");
    let wav = project.join("song.wav");
    let export = json!({ "command": "export_render", "args": { "options": { "path": wav } } });
    let finished = |h: &mut Harness| -> Value {
        let job = h.ok(&export);
        assert!(h.app.wait_for_jobs(std::time::Duration::from_secs(60)));
        h.ok(&json!({ "command": "job_status", "args": { "id": job["id"] } }))
    };
    let refused = finished(&mut h);
    assert_eq!(refused["state"], "failed", "{refused}");
    assert!(
        refused
            .to_string()
            .contains("Save the project, then export"),
        "{refused}"
    );
    assert!(!wav.exists() && !project.join("song.render.json").exists());
    h.ok(&json!({ "command": "project_save_as",
        "args": { "path": project.join("song.sonarithm"), "embedData": true } }));
    let done = finished(&mut h);
    assert_eq!(done["state"], "finished", "{done}");
    assert!(wav.is_file());
}

/// ADR-0014 amendment (2026-12-26): live playback of a misspelled preset plays the mallet
/// and says so, once, with the closest name; an export is refused and writes nothing.
#[test]
fn c04_t04_a_misspelled_preset_is_said_live_and_refused_in_an_export() {
    let mut h = Harness::new("instruments-misspelled");
    let spec = json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "inline", "values": [
            { "t": 0, "v": 1.0 }, { "t": 1, "v": 2.0 }
        ] } },
        "substrate": { "time": { "field": "t" } },
        "tracks": [ { "id": "melody", "mark": "tone", "instrument": "sqaure",
            "channels": { "pitch": { "field": "v" } } } ]
    });
    h.ok(&json!({ "command": "spec_set", "args": { "text": spec.to_string() } }));
    let report = h.ok(&json!({ "command": "compile" }));
    assert_eq!(report["ok"], true, "{report}");
    let warning = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "SNR-RENDER-001")
        .unwrap_or_else(|| panic!("no SNR-RENDER-001: {report}"))
        .clone();
    assert_eq!(warning["severity"], "warning");
    let message = warning["message"].as_str().unwrap();
    for part in [
        "`melody`",
        "`sqaure`",
        "`square`",
        "The mallet plays instead",
    ] {
        assert!(message.contains(part), "{part}: {message}");
    }
    let start = std::time::Instant::now();
    while h.said("The mallet plays instead") == 0 && start.elapsed().as_secs() < 3 {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(h.said("The mallet plays instead"), 1);
    h.ok(&json!({ "command": "compile" }));
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(h.said("The mallet plays instead"), 1, "not repeated");
    h.ok(&json!({ "command": "transport_play" }));

    let wav = h.dir.path().join("song.wav");
    let job = h.ok(&json!({ "command": "export_render", "args": { "options": { "path": wav } } }));
    assert!(h.app.wait_for_jobs(std::time::Duration::from_secs(60)));
    let done = h.ok(&json!({ "command": "job_status", "args": { "id": job["id"] } }));
    assert_eq!(done["state"], "failed", "{done}");
    assert!(done.to_string().contains("`square`"), "{done}");
    assert!(done.to_string().contains("Nothing was written."), "{done}");
    assert!(!wav.exists());
}

/// A spec with one glide track on the `SoundFont` at `path`.
fn glide_spec(path: &Path) -> String {
    json!({
        "specVersion": "0.2",
        "mode": "presentation",
        "data": { "source": { "kind": "inline", "values": [
            { "t": 0, "v": 1.0 }, { "t": 1, "v": 2.0 }, { "t": 2, "v": 1.5 }
        ] } },
        "substrate": { "time": { "field": "t" } },
        "instruments": { "sine": { "kind": "soundfont", "path": path } },
        "tracks": [ { "id": "line", "mark": "glide", "instrument": "sine",
            "channels": { "pitch": { "field": "v" } } } ]
    })
    .to_string()
}

/// C04-T11, SDR-29: a `SoundFont` track's glides play and export, and nothing is said.
#[test]
fn sdr_29_soundfont_glides_play_and_export() {
    let mut h = Harness::new("instruments-glides");
    write_sf2(h.dir.path(), "sine.sf2");
    // Absolute, so the SoundFont itself is read and only the glides are in question.
    let spec = glide_spec(&h.dir.path().join("sine.sf2"));
    h.ok(&json!({ "command": "spec_set", "args": { "text": spec } }));
    let report = h.ok(&json!({ "command": "compile" }));
    assert_eq!(report["ok"], true, "{report}");
    let found = Harness::codes(&report);
    assert!(
        !found.iter().any(|c| c.starts_with("SNR-ENG-52")),
        "{report}"
    );
    h.ok(&json!({ "command": "transport_play" }));

    let wav = h.dir.path().join("song.wav");
    let job = h.ok(&json!({ "command": "export_render", "args": { "options": { "path": wav } } }));
    assert!(h.app.wait_for_jobs(std::time::Duration::from_secs(60)));
    let done = h.ok(&json!({ "command": "job_status", "args": { "id": job["id"] } }));
    assert_eq!(done["state"], "finished", "{done}");
    assert_eq!(done["export"]["diagnostics"], json!([]), "{done}");
    assert!(wav.exists());
}

/// C04-T11: who exports learns that a long glide can fall silent, however long ago the
/// compile said it. The export holds the render's own warnings and not the compile's, and no
/// message names a folder (ADR-0012).
#[test]
fn c04_t11_an_export_hands_on_what_the_render_warned_about() {
    let mut h = Harness::new("instruments-glides-export");
    let folder = h.dir.path().join("private folder");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("fading.sf2"),
        sonarithm_axonote::sf2::sine_sf2_with(48_000, 440.0, 11, &[]),
    )
    .unwrap();
    // An absolute path, which the compile itself warns about.
    let spec = glide_spec(&folder.join("fading.sf2"));
    h.ok(&json!({ "command": "spec_set", "args": { "text": spec } }));
    let report = h.ok(&json!({ "command": "compile" }));
    let compiled = Harness::codes(&report);
    assert!(compiled.iter().any(|c| c == "SNR-SPEC-052"), "{report}");

    let wav = folder.join("song.wav");
    let job = h.ok(&json!({ "command": "export_render", "args": { "options": { "path": wav } } }));
    assert!(h.app.wait_for_jobs(std::time::Duration::from_secs(60)));
    let done = h.ok(&json!({ "command": "job_status", "args": { "id": job["id"] } }));
    assert_eq!(done["state"], "finished", "{done}");
    let warnings = done["export"]["diagnostics"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{done}");
    assert_eq!(warnings[0]["code"], "SNR-ENG-525");
    assert_eq!(warnings[0]["severity"], "warning");
    let message = warnings[0]["message"].as_str().unwrap();
    assert!(
        message.contains("`line`") && message.contains("`sine`"),
        "{message}"
    );
    for text in [done.to_string(), report["diagnostics"].to_string()] {
        assert!(!text.contains("private folder"), "{text}");
    }
}

/// C04-T11: when the `SoundFont` fades out by itself, the compile's report and the announcer
/// say that a long glide can fall silent. Only the file tells, so an unsaved project cannot
/// know: saving it compiles again (B05-T09), and then it is said, without the warning that
/// asked for the save.
#[test]
fn c04_t11_a_fading_soundfont_is_said_once_its_file_is_read() {
    let mut h = Harness::new("instruments-glides-saved");
    std::fs::write(
        h.dir.path().join("sine.sf2"),
        sonarithm_axonote::sf2::sine_sf2_with(48_000, 440.0, 11, &[]),
    )
    .unwrap();
    let spec = glide_spec(Path::new("sine.sf2"));
    h.ok(&json!({ "command": "spec_set", "args": { "text": spec } }));
    let report = h.ok(&json!({ "command": "compile" }));
    let found = Harness::codes(&report);
    assert!(found.iter().any(|c| c == "SNR-APP-099"), "{report}");
    assert!(!found.iter().any(|c| c == "SNR-ENG-525"), "{report}");
    h.wait_until_said("Save the project to play its SoundFonts", 1);
    assert_eq!(h.said("fades out by itself"), 0);

    let path = h.dir.path().join("song.sonarithm");
    h.ok(&json!({ "command": "project_save_as",
        "args": { "path": path, "embedData": true } }));
    let report = h.ok(&json!({ "command": "compile" }));
    let found = Harness::codes(&report);
    assert!(!found.iter().any(|c| c == "SNR-APP-099"), "{report}");
    let warning = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "SNR-ENG-525")
        .unwrap_or_else(|| panic!("no SNR-ENG-525: {report}"));
    assert_eq!(warning["severity"], "warning");
    assert!(warning["message"].as_str().unwrap().contains("`line`"));
    h.wait_until_said("fades out by itself", 1);
    assert_eq!(h.said("Save the project to play its SoundFonts"), 1);
    // Not again on every compile.
    h.ok(&json!({ "command": "compile" }));
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(h.said("fades out by itself"), 1);

    // The same project opened again is a new session: its warning is said, not taken as
    // heard.
    h.ok(&json!({ "command": "project_open", "args": { "path": path } }));
    h.ok(&json!({ "command": "compile" }));
    h.wait_until_said("fades out by itself", 2);
}
