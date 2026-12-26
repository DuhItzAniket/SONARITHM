// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `.sonarithm` project bundles through the protocol and the bundle module (RFC-0002 §11,
//! B05-T04).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use sonarithm_app::ipc::IpcError;
use sonarithm_app::project::{self, Project};
use sonarithm_app::settings::Fault;
use sonarithm_app::testing::TempDir;
use sonarithm_app::{App, AppConfig, AudioOutput, NullSink};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const CSV: &str = "day,temp\n1,8.5\n2,9.25\n3,7.0\n";

fn spec(dataset: &str) -> String {
    json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "dataset", "id": dataset } },
        "substrate": { "time": { "field": "day" } },
        "tracks": [{ "id": "t", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }]
    })
    .to_string()
}

fn app(dir: &Path) -> App {
    let config = AppConfig::new(dir.join("config"))
        .with_audio(AudioOutput::null())
        .with_data_dir(dir.join("data"));
    App::new(config, Arc::new(NullSink)).unwrap()
}

fn send(app: &mut App, request: &Value) -> Result<Value, IpcError> {
    app.dispatch_json(&request.to_string())
}

fn ok(app: &mut App, request: &Value) -> Value {
    send(app, request).unwrap_or_else(|err| panic!("{request}: {err}"))
}

fn write_csv(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

/// A session with one dataset and a spec over it.
fn session(dir: &Path) -> App {
    let mut app = app(dir);
    let csv = write_csv(dir, "temps.csv", CSV);
    ok(
        &mut app,
        &json!({ "command": "dataset_open", "args": { "path": csv } }),
    );
    ok(
        &mut app,
        &json!({ "command": "spec_set", "args": { "text": spec("d1") } }),
    );
    app
}

/// B04-T04, AGENTS rule 9: stored latencies are keyed by device IDs, which can hold a
/// person's name, so they stay in the local settings file and never reach a project.
#[test]
fn b04_t04_a_saved_project_carries_no_latency_or_device_name() {
    let dir = TempDir::new("no-latency");
    let mut app = session(dir.path());
    let mut settings = ok(&mut app, &json!({ "command": "settings_get" }));
    settings.as_object_mut().unwrap().remove("reply");
    settings["audio"]["device"] = json!("Ada's AirPods");
    settings["audio"]["calibratedLatencyS"] = json!({ "Ada's AirPods": 0.142_857 });
    ok(
        &mut app,
        &json!({ "command": "settings_set", "args": { "settings": settings } }),
    );
    let bundle = dir.path().join("p.sonarithm");
    ok(
        &mut app,
        &json!({ "command": "project_save_as", "args": { "path": bundle, "embedData": true } }),
    );
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&bundle).unwrap()).unwrap();
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = member
            .name()
            .map(std::borrow::Cow::into_owned)
            .unwrap_or_default();
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut member, &mut bytes).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        for leak in ["Ada", "AirPods", "calibratedLatency", "0.142857"] {
            assert!(!text.contains(leak), "{name} contains {leak}");
        }
    }
}

#[test]
fn a_saved_project_reopens_and_saves_to_the_same_bytes() {
    let dir = TempDir::new("roundtrip");
    let mut app = session(dir.path());
    let first = dir.path().join("p.sonarithm");
    let saved = ok(
        &mut app,
        &json!({ "command": "project_save_as", "args": { "path": first, "embedData": true } }),
    );
    assert_eq!(saved["fileName"], "p.sonarithm");
    assert_eq!(saved["unsaved"], false);
    let bytes = std::fs::read(&first).unwrap();

    // A second dataset from a file is linked when data is not embedded.
    let mut app = self::app(dir.path());
    ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": first } }),
    );
    let other = write_csv(dir.path(), "more.csv", "day,temp\n1,1.0\n2,2.0\n");
    ok(
        &mut app,
        &json!({ "command": "dataset_open", "args": { "path": other } }),
    );
    let second = dir.path().join("q.sonarithm");
    let summary = ok(
        &mut app,
        &json!({ "command": "project_save_as", "args": { "path": second, "embedData": false } }),
    );
    let linked: Vec<bool> = summary["datasets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["linked"].as_bool().unwrap())
        .collect();
    assert_eq!(linked, [false, true]);

    // Reopen and save without changes: identical bytes, specs byte for byte.
    let mut app = self::app(dir.path());
    ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": first } }),
    );
    assert_eq!(
        ok(&mut app, &json!({ "command": "spec_get" }))["text"],
        spec("d1")
    );
    ok(&mut app, &json!({ "command": "project_save" }));
    assert_eq!(
        std::fs::read(&first).unwrap(),
        bytes,
        "re-saved bytes differ"
    );
    let compiled = ok(&mut app, &json!({ "command": "compile" }));
    assert_eq!(compiled["ok"], true, "{compiled}");
}

#[test]
fn reserved_members_and_several_specs_survive_byte_for_byte() {
    let dir = TempDir::new("reserved");
    let mut project = Project::default();
    project.name = "Kept".to_owned();
    project.specs = vec![
        (
            "main".to_owned(),
            "{ \"specVersion\": \"0.1\" }\n".to_owned(),
        ),
        (
            "alt".to_owned(),
            "{\"specVersion\":\"0.1\",\"name\":\"alt\"}".to_owned(),
        ),
    ];
    project.active_spec = "main".to_owned();
    project.reserved.insert(
        "annotations/d1.json".to_owned(),
        b"{\"notes\": [1, 2]}".to_vec(),
    );
    project
        .reserved
        .insert("profiles/project-profile.json".to_owned(), b"{}".to_vec());
    let path = dir.path().join("kept.sonarithm");
    project::save(&project, &path, true).unwrap();
    let opened = project::open(&path, &mut || 1).unwrap();
    assert_eq!(opened.project.specs, project.specs);
    assert_eq!(opened.project.reserved, project.reserved);
    assert_eq!(opened.warnings.len(), 0);
    // Writing again gives the same bytes.
    let again = project::write(&opened.project, &path, true).unwrap();
    assert_eq!(again, std::fs::read(&path).unwrap());
}

#[test]
fn an_interrupted_save_leaves_the_previous_project_readable() {
    let dir = TempDir::new("crashsave");
    let path = dir.path().join("p.sonarithm");
    let mut project = Project::default();
    project.specs = vec![("main".to_owned(), "{\"v\": 1}".to_owned())];
    project.active_spec = "main".to_owned();
    project::save(&project, &path, true).unwrap();
    project.specs[0].1 = "{\"v\": 2}".to_owned();
    for fault in [Fault::PartialTemp, Fault::BeforeRename] {
        assert!(project::save_with_fault(&project, &path, true, Some(fault)).is_err());
        let opened = project::open(&path, &mut || 1).unwrap();
        assert_eq!(opened.project.specs[0].1, "{\"v\": 1}", "{fault:?}");
    }
}

#[test]
fn a_crash_leaves_autosaves_that_the_next_start_recovers() {
    let dir = TempDir::new("recover");
    let mut app = session(dir.path());
    assert!(app.autosave_now());
    // Dropped without shutdown: what a crash looks like.
    drop(app);
    let mut next = self::app(dir.path());
    let recovery = ok(&mut next, &json!({ "command": "project_recovery" }));
    let autosaves = recovery["autosaves"].as_array().unwrap().clone();
    assert!(!autosaves.is_empty(), "{recovery}");
    let id = autosaves[0]["id"].clone();
    let recovered = ok(
        &mut next,
        &json!({ "command": "project_recover", "args": { "id": id } }),
    );
    assert_eq!(recovered["unsaved"], true);
    assert_eq!(recovered["fileName"], Value::Null);
    assert_eq!(
        ok(&mut next, &json!({ "command": "spec_get" }))["text"],
        spec("d1")
    );
    assert_eq!(recovered["datasets"][0]["available"], true);
    // The session took the work over, and a clean exit removes its autosaves.
    next.shutdown();
    let mut third = self::app(dir.path());
    let recovery = ok(&mut third, &json!({ "command": "project_recovery" }));
    assert_eq!(recovery["autosaves"], json!([]));
}

#[test]
fn autosaves_keep_the_newest_five_within_the_budget() {
    let dir = TempDir::new("autosaves");
    let mut autosaves = project::Autosaves::new(dir.path().join("a"));
    for i in 0..8 {
        autosaves.write(format!("bundle {i}").as_bytes()).unwrap();
    }
    let ids: Vec<u64> = autosaves.list().into_iter().map(|a| a.id).collect();
    assert_eq!(ids, [8, 7, 6, 5, 4]);
    let mut small = project::Autosaves::new(dir.path().join("b")).with_budget(10);
    for i in 0..3 {
        small.write(format!("bundle {i}").as_bytes()).unwrap();
    }
    assert_eq!(small.list().len(), 1, "only the newest fits the budget");
}

/// A bundle with custom members, its manifest listing `listed` with their real hashes.
fn craft(path: &Path, members: &[(&str, Vec<u8>, CompressionMethod)], manifest: &Value) {
    let file = std::fs::File::create(path).unwrap();
    let mut zip = ZipWriter::new(file);
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file("manifest.json", deflated).unwrap();
    zip.write_all(manifest.to_string().as_bytes()).unwrap();
    for (name, bytes, method) in members {
        let options = SimpleFileOptions::default().compression_method(*method);
        zip.start_file(*name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

fn member(path: &str, bytes: &[u8]) -> Value {
    let digest = Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        });
    json!({ "path": path, "bytes": bytes.len(), "sha256": digest })
}

fn manifest(version: &str, members: &[Value]) -> Value {
    json!({
        "format": "sonarithm-project",
        "formatVersion": version,
        "generator": { "name": "test", "version": "0" },
        "name": "Crafted",
        "specs": [{ "id": "main", "path": "specs/main.json" }],
        "activeSpec": "main",
        "datasets": [],
        "members": members,
    })
}

fn open_code(path: &Path) -> String {
    match project::open(path, &mut || 1) {
        Ok(_) => "ok".to_owned(),
        Err(err) => err.code,
    }
}

#[test]
fn unsafe_damaged_and_newer_bundles_are_refused() {
    let dir = TempDir::new("refusals");
    let spec = b"{\"specVersion\":\"0.1\"}".to_vec();
    let good = [("specs/main.json", spec.clone(), CompressionMethod::Deflated)];
    let listed = [member("specs/main.json", &spec)];
    let case = |name: &str, members: &[(&str, Vec<u8>, CompressionMethod)], manifest: Value| {
        let path = dir.path().join(format!("{name}.sonarithm"));
        craft(&path, members, &manifest);
        open_code(&path)
    };
    assert_eq!(case("good", &good, manifest("1.0", &listed)), "ok");
    // Zip-slip.
    let slip = [
        good[0].clone(),
        ("../evil.json", b"{}".to_vec(), CompressionMethod::Stored),
    ];
    assert_eq!(case("slip", &slip, manifest("1.0", &listed)), "SNR-APP-032");
    // Altered member.
    let altered = [(
        "specs/main.json",
        b"{\"evil\":1}".to_vec(),
        CompressionMethod::Deflated,
    )];
    assert_eq!(
        case("altered", &altered, manifest("1.0", &listed)),
        "SNR-APP-032"
    );
    // Missing listed member.
    assert_eq!(
        case("missing", &[], manifest("1.0", &listed)),
        "SNR-APP-032"
    );
    // A deflated data member.
    let deflated_data = [
        good[0].clone(),
        (
            "data/d1.parquet",
            b"PAR1".to_vec(),
            CompressionMethod::Deflated,
        ),
    ];
    assert_eq!(
        case("deflated", &deflated_data, manifest("1.0", &listed)),
        "SNR-APP-032"
    );
    // A compression bomb: 1 MiB of zeros deflates far beyond 100:1.
    let bomb = [
        good[0].clone(),
        (
            "annotations/x.json",
            vec![b' '; 1 << 20],
            CompressionMethod::Deflated,
        ),
    ];
    assert_eq!(case("bomb", &bomb, manifest("1.0", &listed)), "SNR-APP-032");
    // A newer major version is refused; a newer minor one opens with a warning.
    assert_eq!(
        case("major", &good, manifest("2.0", &listed)),
        "SNR-APP-031"
    );
    let mut newer = manifest("1.7", &listed);
    newer["futureField"] = json!(true);
    let path = dir.path().join("minor.sonarithm");
    craft(&path, &good, &newer);
    let opened = project::open(&path, &mut || 1).unwrap();
    assert_eq!(opened.warnings[0].code, "SNR-APP-035");
    // Not a ZIP at all.
    let junk = dir.path().join("junk.sonarithm");
    std::fs::write(&junk, b"not a zip").unwrap();
    assert_eq!(open_code(&junk), "SNR-APP-032");
}

#[test]
fn linked_data_that_is_missing_changed_or_not_data_stays_unavailable() {
    let dir = TempDir::new("links");
    let mut app = session(dir.path());
    let path = dir.path().join("linked.sonarithm");
    ok(
        &mut app,
        &json!({ "command": "project_save_as", "args": { "path": path, "embedData": false } }),
    );
    // Unchanged: available.
    let mut app = self::app(dir.path());
    let opened = ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": path } }),
    );
    assert_eq!(opened["datasets"][0]["available"], true);
    // Changed: unavailable, named by file only, and kept as a link on the next save.
    std::fs::write(dir.path().join("temps.csv"), "day,temp\n1,99\n").unwrap();
    let mut app = self::app(dir.path());
    let opened = ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": path } }),
    );
    assert_eq!(opened["datasets"][0]["available"], false);
    let warning = &opened["diagnostics"][0];
    assert_eq!(warning["code"], "SNR-APP-034");
    assert!(warning["message"].as_str().unwrap().contains("`temps.csv`"));
    assert!(
        !warning["message"]
            .as_str()
            .unwrap()
            .contains(&*dir.path().to_string_lossy())
    );
    ok(&mut app, &json!({ "command": "project_save" }));
    let reopened = project::open(&std::fs::canonicalize(&path).unwrap(), &mut || 1).unwrap();
    assert!(reopened.project.datasets[0].linked);
    assert!(reopened.project.datasets[0].table.is_none());

    // Links that point at something that is not a regular data file are refused unread.
    for (name, target) in [("notes", "notes.txt"), ("folder", "folder.csv")] {
        let bundle = dir.path().join(format!("{name}.sonarithm"));
        craft_linked(&bundle, target);
        let opened = project::open(&bundle, &mut || 1).unwrap();
        assert_eq!(opened.warnings[0].code, "SNR-APP-034", "{name}");
        assert!(opened.project.datasets[0].table.is_none(), "{name}");
    }
    std::fs::write(dir.path().join("notes.txt"), "secret").unwrap();
    std::fs::create_dir_all(dir.path().join("folder.csv")).unwrap();
    for (name, target) in [("notes2", "notes.txt"), ("folder2", "folder.csv")] {
        let bundle = dir.path().join(format!("{name}.sonarithm"));
        craft_linked(&bundle, target);
        let opened = project::open(&bundle, &mut || 1).unwrap();
        assert_eq!(opened.warnings[0].code, "SNR-APP-034", "{name}");
    }
    // A symbolic link to a file that is not data, where the OS lets the test make one.
    std::fs::write(dir.path().join("secret.txt"), "secret").unwrap();
    let link = dir.path().join("sneaky.csv");
    if make_symlink(&dir.path().join("secret.txt"), &link) {
        let bundle = dir.path().join("sneaky.sonarithm");
        craft_linked(&bundle, "sneaky.csv");
        let opened = project::open(&bundle, &mut || 1).unwrap();
        assert_eq!(opened.warnings[0].code, "SNR-APP-034");
        assert!(opened.project.datasets[0].table.is_none());
    }
    // A device.
    #[cfg(unix)]
    {
        let device = dir.path().join("zero.csv");
        if std::os::unix::fs::symlink("/dev/zero", &device).is_ok() {
            let bundle = dir.path().join("device.sonarithm");
            craft_linked(&bundle, "zero.csv");
            let opened = project::open(&bundle, &mut || 1).unwrap();
            assert!(opened.project.datasets[0].table.is_none());
        }
    }
}

fn make_symlink(target: &Path, link: &Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link).is_ok()
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_file(target, link).is_ok()
    }
}

/// A bundle with one spec and one linked dataset pointing at `link`.
fn craft_linked(path: &Path, link: &str) {
    let spec = b"{}".to_vec();
    let mut manifest = manifest("1.0", &[member("specs/main.json", &spec)]);
    manifest["datasets"] = json!([{
        "id": "d1", "name": link, "storage": "linked", "link": link,
        "fingerprint": "0".repeat(64), "rows": 1
    }]);
    craft(
        path,
        &[("specs/main.json", spec, CompressionMethod::Deflated)],
        &manifest,
    );
}

#[test]
fn no_absolute_path_is_ever_written() {
    let dir = TempDir::new("nopaths");
    let mut app = session(dir.path());
    let other = write_csv(dir.path(), "more.csv", "day,temp\n1,1\n");
    ok(
        &mut app,
        &json!({ "command": "dataset_open", "args": { "path": other } }),
    );
    let folder = dir
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    for embed in [true, false] {
        let path = dir.path().join(format!("p{embed}.sonarithm"));
        ok(
            &mut app,
            &json!({ "command": "project_save_as", "args": { "path": path, "embedData": embed } }),
        );
        let bytes = std::fs::read(&path).unwrap();
        let haystack = String::from_utf8_lossy(&bytes);
        assert!(
            !haystack.contains(&folder),
            "the folder's name is in the bundle"
        );
        let opened = project::open(&std::fs::canonicalize(&path).unwrap(), &mut || 1).unwrap();
        let _ = opened;
    }
    // A spec that reads a file by an absolute path cannot be saved.
    let absolute = json!({ "specVersion": "0.1",
        "data": { "source": { "kind": "file", "path": dir.path().join("temps.csv") } },
        "tracks": [] })
    .to_string();
    ok(
        &mut app,
        &json!({ "command": "spec_set", "args": { "text": absolute } }),
    );
    let err = send(
        &mut app,
        &json!({ "command": "project_save_as",
                 "args": { "path": dir.path().join("abs.sonarithm"), "embedData": true } }),
    )
    .unwrap_err();
    assert_eq!(err.code, "SNR-APP-033");
}

#[test]
fn project_paths_are_checked_and_never_echoed() {
    let dir = TempDir::new("projpaths");
    let mut app = session(dir.path());
    for path in [
        json!("relative.sonarithm"),
        json!(dir.path().join("x.zip")),
        json!(dir.path().join("gone").join("x.sonarithm")),
    ] {
        let err = send(
            &mut app,
            &json!({ "command": "project_save_as", "args": { "path": path, "embedData": true } }),
        )
        .unwrap_err();
        assert_eq!(err.code, "SNR-APP-060", "{path}");
    }
    let err = send(&mut app, &json!({ "command": "project_save" })).unwrap_err();
    assert_eq!(err.code, "SNR-APP-030");
    let path = dir.path().join("p.sonarithm");
    ok(
        &mut app,
        &json!({ "command": "project_save_as", "args": { "path": path, "embedData": true } }),
    );
    let recent = ok(&mut app, &json!({ "command": "project_recent" }));
    assert_eq!(
        recent["projects"],
        json!([{ "index": 0, "name": "p.sonarithm" }])
    );
    let reopened = ok(
        &mut app,
        &json!({ "command": "project_open_recent", "args": { "index": 0 } }),
    );
    assert_eq!(reopened["fileName"], "p.sonarithm");
}

/// The manifest of the bundle at `path`, as JSON.
fn manifest_of(path: &Path) -> Value {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut text = String::new();
    std::io::Read::read_to_string(&mut archive.by_name("manifest.json").unwrap(), &mut text)
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

/// RFC-0002 §12: a dataset with a storage this version does not know (the fixture's
/// `future-kind`, with a field of its own) opens as unavailable with `SNR-APP-035`, and
/// saving writes the entry back unchanged, in a 1.1 bundle.
#[test]
fn rfc_0002_12_an_unknown_storage_opens_unavailable_and_is_kept_on_re_save() {
    let dir = TempDir::new("future-kind");
    let spec = spec("d2").into_bytes();
    let mut crafted = manifest("1.1", &[member("specs/main.json", &spec)]);
    let entry = json!({
        "id": "d2", "name": "later.dat", "storage": "future-kind",
        "futureDetail": { "level": 3 }, "fingerprint": "0".repeat(64), "rows": 3
    });
    crafted["datasets"] = json!([entry.clone()]);
    let path = dir.path().join("future.sonarithm");
    craft(
        &path,
        &[("specs/main.json", spec, CompressionMethod::Deflated)],
        &crafted,
    );
    let mut app = self::app(dir.path());
    let opened = ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": path } }),
    );
    let warning = opened["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "SNR-APP-035")
        .unwrap_or_else(|| panic!("{opened}"));
    let message = warning["message"].as_str().unwrap();
    assert!(
        message.contains("`later.dat`") && message.contains("future-kind"),
        "{message}"
    );
    assert_eq!(opened["datasets"][0]["available"], false, "{opened}");
    let saved = dir.path().join("saved.sonarithm");
    ok(
        &mut app,
        &json!({ "command": "project_save_as", "args": { "path": saved, "embedData": true } }),
    );
    let written = manifest_of(&saved);
    // Every save writes 1.2 since RFC-0008, which records each dataset's fingerprint scheme.
    assert_eq!(written["formatVersion"], "1.2");
    assert_eq!(written["datasets"], json!([entry]), "kept byte for byte");
}

/// RFC-0002 §12: a function dataset is saved as its definition (canonical expression,
/// domain, the grid written out), with no data member, in a 1.1 bundle; it opens sampled
/// again and saves again to the same bytes. A project without functions stays 1.0.
#[test]
fn rfc_0002_12_a_function_dataset_round_trips_as_its_definition() {
    let dir = TempDir::new("function-project");
    let mut app = self::app(dir.path());
    ok(
        &mut app,
        &json!({ "command": "function_open", "args": { "expr": "x ^ 3 - 3 * x", "domain": [-3, 3] } }),
    );
    let glide = json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "dataset", "id": "d1" } },
        "tracks": [{ "id": "f", "mark": "glide", "channels": { "pitch": { "field": "y" } } }]
    });
    ok(
        &mut app,
        &json!({ "command": "spec_set", "args": { "text": glide.to_string() } }),
    );
    let path = dir.path().join("cubic.sonarithm");
    ok(
        &mut app,
        &json!({ "command": "project_save_as", "args": { "path": path, "embedData": true } }),
    );
    let manifest = manifest_of(&path);
    assert_eq!(manifest["formatVersion"], "1.2", "RFC-0008 §6");
    let entry = &manifest["datasets"][0];
    assert_eq!(entry["storage"], "function");
    let function = &entry["function"];
    assert_eq!(function["expr"], "x^3 - 3*x", "canonical: {function}");
    assert_eq!(
        function["samples"], 1000,
        "the default grid written out: {function}"
    );
    let domain: Vec<f64> = function["domain"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    assert_eq!(domain, [-3.0, 3.0]);
    assert!(entry.get("path").is_none());
    assert!(
        manifest["members"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| !m["path"].as_str().unwrap().starts_with("data/")),
        "no data member: {manifest}"
    );
    let first = std::fs::read(&path).unwrap();
    let mut app = self::app(dir.path());
    let opened = ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": path } }),
    );
    assert_eq!(opened["datasets"][0]["available"], true, "{opened}");
    assert_eq!(opened["diagnostics"], json!([]), "{opened}");
    ok(&mut app, &json!({ "command": "project_save" }));
    assert_eq!(
        std::fs::read(&path).unwrap(),
        first,
        "saves to the same bytes"
    );
    let report = ok(&mut app, &json!({ "command": "compile" }));
    assert_eq!(report["ok"], true, "{report}");

    let mut plain = session(dir.path());
    let csv_project = dir.path().join("plain.sonarithm");
    ok(
        &mut plain,
        &json!({ "command": "project_save_as", "args": { "path": csv_project, "embedData": true } }),
    );
    // RFC-0008 §6: a project without functions is 1.2 too, since every dataset records
    // its fingerprint scheme (RFC-0002 §12's "1.0 when nothing of 1.1 is used" ends here).
    assert_eq!(manifest_of(&csv_project)["formatVersion"], "1.2");
}

/// RFC-0002 §12, following §13: a function whose samples differ from the saved fingerprint
/// (CURVASONA sampling differently) opens with the new samples and the warning
/// `SNR-APP-093`, as embedded data another build fingerprinted does; the next save records
/// the new fingerprint, so reopening is quiet.
#[test]
fn rfc_0002_12_a_changed_function_fingerprint_opens_with_093_and_is_saved() {
    let dir = TempDir::new("function-fingerprint");
    let spec = spec("d1").into_bytes();
    let mut crafted = manifest("1.1", &[member("specs/main.json", &spec)]);
    crafted["datasets"] = json!([{
        "id": "d1", "name": "f(x) = x^2", "storage": "function",
        "function": { "expr": "x^2", "domain": [-1.0, 1.0], "samples": 11 },
        "fingerprint": "0".repeat(64), "rows": 11
    }]);
    let path = dir.path().join("changed.sonarithm");
    craft(
        &path,
        &[("specs/main.json", spec, CompressionMethod::Deflated)],
        &crafted,
    );
    let opened = project::open(&path, &mut || 1).unwrap();
    assert_eq!(opened.warnings.len(), 1, "{:?}", opened.warnings);
    assert_eq!(opened.warnings[0].code, "SNR-APP-093");
    let message = &opened.warnings[0].message;
    assert!(
        message.contains("`f(x) = x^2`") && message.contains("samples differently"),
        "{message}"
    );
    let dataset = &opened.project.datasets[0];
    assert!(dataset.table.is_some());
    assert!(dataset.function.is_some());
    assert_ne!(
        dataset.fingerprint,
        "0".repeat(64),
        "the new fingerprint is kept"
    );

    let saved = dir.path().join("saved.sonarithm");
    std::fs::write(
        &saved,
        project::write(&opened.project, &saved, true).unwrap(),
    )
    .unwrap();
    assert_eq!(
        manifest_of(&saved)["datasets"][0]["fingerprint"],
        dataset.fingerprint.as_str(),
        "the next save records it"
    );
    let reopened = project::open(&saved, &mut || 1).unwrap();
    assert!(reopened.warnings.is_empty(), "{:?}", reopened.warnings);
}

/// The dataset fingerprints a bundle's manifest records, in manifest order.
fn recorded_fingerprints(path: &Path) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let manifest: Value =
        serde_json::from_reader(archive.by_name("manifest.json").unwrap()).unwrap();
    manifest["datasets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["fingerprint"].as_str().unwrap().to_owned())
        .collect()
}

/// RFC-0002 §13: `tests/fixtures/pre-470` was saved by the build before #470 (arrow 60.0),
/// whose fingerprints differ from this build's for the same data (F-222, F-223). It embeds
/// `d1` and links `d2` (`more.csv`).
#[test]
fn a_project_fingerprinted_by_an_older_build_opens_and_saves_the_new_fingerprint() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pre-470");
    let dir = TempDir::new("pre-470");
    for name in ["pre-470.sonarithm", "more.csv"] {
        std::fs::copy(fixtures.join(name), dir.path().join(name)).unwrap();
    }
    let path = dir.path().join("pre-470.sonarithm");
    let before = recorded_fingerprints(&path);

    let mut app = self::app(dir.path());
    let opened = ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": path } }),
    );
    let warnings: Vec<(&str, &str)> = opened["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| (d["code"].as_str().unwrap(), d["message"].as_str().unwrap()))
        .collect();
    // The embedded dataset opens, with a warning that names it by file name only.
    assert_eq!(opened["datasets"][0]["available"], true, "{opened}");
    assert!(
        warnings
            .iter()
            .any(|(code, message)| *code == "SNR-APP-093" && message.contains("`temps.csv`")),
        "{warnings:?}"
    );
    // The linked one stays unavailable: a 1.0 entry records no hash of a linked file, so
    // the user is pointed to Check and relink (RFC-0008 §6).
    assert_eq!(opened["datasets"][1]["available"], false, "{opened}");
    assert!(
        warnings.iter().any(|(code, message)| *code == "SNR-APP-034"
            && message.contains("`more.csv` was linked by an older SONARITHM build")
            && message.ends_with("Choose Check and relink this file to read it again.")),
        "{warnings:?}"
    );
    let compiled = ok(&mut app, &json!({ "command": "compile" }));
    assert_eq!(compiled["ok"], true, "{compiled}");

    // Saving records the new fingerprint for the embedded data and keeps the linked entry.
    ok(&mut app, &json!({ "command": "project_save" }));
    let after = recorded_fingerprints(&path);
    assert_ne!(after[0], before[0]);
    assert_eq!(after[1], before[1]);
    let reopened = project::open(&std::fs::canonicalize(&path).unwrap(), &mut || 1).unwrap();
    assert!(
        reopened.warnings.iter().all(|w| w.code != "SNR-APP-093"),
        "{:?}",
        reopened.warnings
    );

    // Real damage still refuses: one byte of the Parquet member changed.
    let mut archive =
        zip::ZipArchive::new(std::fs::File::open(fixtures.join("pre-470.sonarithm")).unwrap())
            .unwrap();
    let manifest: Value =
        serde_json::from_reader(archive.by_name("manifest.json").unwrap()).unwrap();
    let mut members: Vec<(String, Vec<u8>, CompressionMethod)> = Vec::new();
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = member
            .name()
            .map(std::borrow::Cow::into_owned)
            .unwrap_or_default();
        if name == "manifest.json" {
            continue;
        }
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut member, &mut bytes).unwrap();
        let method = if name.ends_with(".parquet") {
            let middle = bytes.len() / 2;
            bytes[middle] ^= 1;
            CompressionMethod::Stored
        } else {
            CompressionMethod::Deflated
        };
        members.push((name, bytes, method));
    }
    let members: Vec<(&str, Vec<u8>, CompressionMethod)> = members
        .iter()
        .map(|(name, bytes, method)| (name.as_str(), bytes.clone(), *method))
        .collect();
    let tampered = dir.path().join("tampered.sonarithm");
    craft(&tampered, &members, &manifest);
    assert_eq!(open_code(&tampered), "SNR-APP-032");
}

/// The manifest entry of dataset `id`.
fn entry(path: &Path, id: &str) -> Value {
    manifest_of(path)["datasets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["id"] == id)
        .cloned()
        .unwrap()
}

/// Dataset `id` in a `project` summary.
fn listed(project: &Value, id: &str) -> Value {
    project["datasets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["id"] == id)
        .cloned()
        .unwrap()
}

/// A copy of the pre-#470 fixture in a new folder, opened: `d1` embedded, `d2` a link
/// saved before RFC-0008.
fn older_project(name: &str) -> (TempDir, PathBuf, App) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pre-470");
    let dir = TempDir::new(name);
    for file in ["pre-470.sonarithm", "more.csv"] {
        std::fs::copy(fixtures.join(file), dir.path().join(file)).unwrap();
    }
    let path = dir.path().join("pre-470.sonarithm");
    let mut app = self::app(dir.path());
    ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": path } }),
    );
    (dir, path, app)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

/// RFC-0008 §6, §11: a link saved before RFC-0008 is checked and relinked by the user;
/// the save records the file's size, SHA-256 and scheme-2 fingerprint as format 1.2, and
/// it then reopens without a warning.
#[test]
fn rfc_0008_a_link_from_an_older_build_is_checked_relinked_and_saved() {
    let (dir, path, mut app) = older_project("relink");
    let refused = |app: &mut App, command: &str, id: &str| {
        send(app, &json!({ "command": command, "args": { "id": id } }))
            .unwrap_err()
            .code
    };
    assert_eq!(
        refused(&mut app, "dataset_relink_check", "d1"),
        "SNR-APP-095"
    );
    assert_eq!(refused(&mut app, "dataset_relink", "zz"), "SNR-APP-002");

    // The check reads the file and changes nothing.
    let check = ok(
        &mut app,
        &json!({ "command": "dataset_relink_check", "args": { "id": "d2" } }),
    );
    assert_eq!(
        check,
        json!({ "reply": "relink_check", "name": "more.csv", "rows": 2, "recordedRows": 2,
                "reason": "olderBuild" })
    );
    let relinked = ok(
        &mut app,
        &json!({ "command": "dataset_relink", "args": { "id": "d2" } }),
    );
    assert_eq!(relinked["reply"], "relinked");
    assert_eq!(relinked["dataset"]["id"], "d2");
    assert_eq!(relinked["dataset"]["rows"], 2);
    assert_eq!(relinked["project"]["unsaved"], true);
    let d2 = listed(&relinked["project"], "d2");
    assert_eq!(
        (&d2["available"], &d2["linked"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(refused(&mut app, "dataset_relink", "d2"), "SNR-APP-095");

    ok(&mut app, &json!({ "command": "project_save" }));
    assert_eq!(manifest_of(&path)["formatVersion"], "1.2");
    let linked = entry(&path, "d2");
    let bytes = std::fs::read(dir.path().join("more.csv")).unwrap();
    assert_eq!(linked["fingerprintScheme"], 2);
    assert_eq!(linked["bytes"], bytes.len());
    assert_eq!(linked["sha256"], hex(&Sha256::digest(&bytes)));
    assert_eq!(entry(&path, "d1")["fingerprintScheme"], 2);
    assert!(
        entry(&path, "d1").get("sha256").is_none(),
        "embedded data has members"
    );

    let mut app = self::app(dir.path());
    let opened = ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": path } }),
    );
    assert_eq!(opened["diagnostics"], json!([]), "{opened}");
    assert_eq!(listed(&opened, "d2")["available"], true, "{opened}");
}

/// RFC-0008 §6: after relinking, a file of the same length and row count with other values
/// is refused, and offered for relinking with the reason `changed`.
#[test]
fn rfc_0008_a_same_length_file_with_other_values_is_never_opened_silently() {
    let (dir, path, mut app) = older_project("relink-changed");
    ok(
        &mut app,
        &json!({ "command": "dataset_relink", "args": { "id": "d2" } }),
    );
    ok(&mut app, &json!({ "command": "project_save" }));
    let file = dir.path().join("more.csv");
    let before = std::fs::metadata(&file).unwrap().len();
    std::fs::write(&file, "day,temp\n1,1.0\n2,9.0\n").unwrap();
    assert_eq!(std::fs::metadata(&file).unwrap().len(), before);

    let mut app = self::app(dir.path());
    let opened = ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": path } }),
    );
    assert_eq!(listed(&opened, "d2")["available"], false, "{opened}");
    let warning = &opened["diagnostics"][0];
    assert_eq!(warning["code"], "SNR-APP-034");
    assert_eq!(
        warning["message"],
        "The linked data `more.csv` has changed since the project was saved, so it is unavailable. Choose Check and relink this file to read it again."
    );
    let check = ok(
        &mut app,
        &json!({ "command": "dataset_relink_check", "args": { "id": "d2" } }),
    );
    assert_eq!(check["reason"], "changed");
    assert_eq!(check["rows"], 2);
}

/// `path` with `change` applied to its manifest. The members stay as they are.
fn change_manifest(path: &Path, change: impl FnOnce(&mut Value)) {
    let mut manifest = manifest_of(path);
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut members: Vec<(String, Vec<u8>, CompressionMethod)> = Vec::new();
    for listed in manifest["members"].as_array().unwrap() {
        let name = listed["path"].as_str().unwrap().to_owned();
        let mut member = archive.by_name(&name).unwrap();
        let method = member.compression();
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut member, &mut bytes).unwrap();
        members.push((name, bytes, method));
    }
    drop(archive);
    change(&mut manifest);
    let members: Vec<(&str, Vec<u8>, CompressionMethod)> = members
        .iter()
        .map(|(name, bytes, method)| (name.as_str(), bytes.clone(), *method))
        .collect();
    craft(path, &members, &manifest);
}

/// F-254: a linked file that an earlier version read as numbers and this one keeps as text
/// is unavailable, with the reason, and relinking says it again. Nothing says that the file
/// has changed, because it has not.
#[test]
fn f_254_a_linked_column_that_is_text_now_is_reported_with_the_reason() {
    let dir = TempDir::new("linked-numbers");
    let mut app = self::app(dir.path());
    let csv = write_csv(dir.path(), "log.csv", "day;temp\n1;1,234\n2;950\n");
    ok(
        &mut app,
        &json!({ "command": "dataset_open", "args": { "path": csv } }),
    );
    ok(
        &mut app,
        &json!({ "command": "spec_set", "args": { "text": spec("d1") } }),
    );
    let path = dir.path().join("p.sonarithm");
    ok(
        &mut app,
        &json!({ "command": "project_save_as", "args": { "path": path, "embedData": false } }),
    );
    // As an earlier version recorded it, which read other values from the same bytes.
    change_manifest(&path, |manifest| {
        manifest["datasets"][0]["fingerprint"] = json!("0".repeat(64));
    });

    let sink = Arc::new(sonarithm_app::CollectingSink::new());
    let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
    let mut app = App::new(config, sink.clone()).unwrap();
    let opened = ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": path } }),
    );
    assert_eq!(listed(&opened, "d1")["available"], false, "{opened}");
    let warning = &opened["diagnostics"][0];
    assert_eq!(warning["code"], "SNR-APP-034");
    assert_eq!(
        warning["message"],
        "The linked data `log.csv` has not changed, but no longer matches the project: this version of SONARITHM keeps the numbers in `temp` as text, because values such as 1,234 could be 1234 or 1.234, so it is unavailable. Choose Check and relink this file to read it again."
    );
    let check = ok(
        &mut app,
        &json!({ "command": "dataset_relink_check", "args": { "id": "d1" } }),
    );
    assert_eq!(check["reason"], "readDifferently");
    ok(
        &mut app,
        &json!({ "command": "dataset_relink", "args": { "id": "d1" } }),
    );
    let start = std::time::Instant::now();
    let reason = |event: &sonarithm_app::ipc::Event| {
        matches!(event, sonarithm_app::ipc::Event::Announcement(info)
            if info.speech.starts_with("In log.csv, numbers in temp such as 1,234"))
    };
    while !sink.events().iter().any(reason) {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(5),
            "the reason is said after relinking"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// A linked file that has not changed, but that this version reads differently for another
/// reason (such as F-256), is not reported as changed either.
#[test]
fn a_linked_file_that_is_read_differently_is_not_reported_as_changed() {
    let dir = TempDir::new("linked-reader");
    let mut app = session(dir.path());
    let path = dir.path().join("p.sonarithm");
    ok(
        &mut app,
        &json!({ "command": "project_save_as", "args": { "path": path, "embedData": false } }),
    );
    change_manifest(&path, |manifest| {
        manifest["datasets"][0]["fingerprint"] = json!("0".repeat(64));
    });
    let mut app = self::app(dir.path());
    let opened = ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": path } }),
    );
    assert_eq!(listed(&opened, "d1")["available"], false, "{opened}");
    assert_eq!(
        opened["diagnostics"][0]["message"],
        "The linked data `temps.csv` has not changed, but no longer matches the project, because this version of SONARITHM reads it differently, so it is unavailable. Choose Check and relink this file to read it again."
    );
    let check = |app: &mut App| {
        ok(
            app,
            &json!({ "command": "dataset_relink_check", "args": { "id": "d1" } }),
        )
    };
    let found = check(&mut app);
    assert_eq!(found["reason"], "readDifferently");
    assert_eq!(found["rows"], found["recordedRows"]);
    // The check reads the file as it is now: once its bytes differ, it has changed.
    let file = dir.path().join("temps.csv");
    let mut bytes = std::fs::read(&file).unwrap();
    bytes.push(b'\n');
    std::fs::write(&file, bytes).unwrap();
    assert_eq!(check(&mut app)["reason"], "changed");
}

/// RFC-0008 §14: a linked file that was missing when the project was opened, and is back as
/// it was, is not reported as changed.
#[test]
fn rfc_0008_a_missing_file_that_is_back_unchanged_is_reported_as_unchanged() {
    let dir = TempDir::new("linked-back");
    let mut app = session(dir.path());
    let path = dir.path().join("p.sonarithm");
    ok(
        &mut app,
        &json!({ "command": "project_save_as", "args": { "path": path, "embedData": false } }),
    );
    let (file, away) = (dir.path().join("temps.csv"), dir.path().join("away.csv"));
    std::fs::rename(&file, &away).unwrap();
    let mut app = self::app(dir.path());
    let opened = ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": path } }),
    );
    assert_eq!(listed(&opened, "d1")["available"], false, "{opened}");
    assert_eq!(
        opened["diagnostics"][0]["message"],
        "The linked data `temps.csv` is missing, so it is unavailable."
    );
    std::fs::rename(&away, &file).unwrap();
    let check = ok(
        &mut app,
        &json!({ "command": "dataset_relink_check", "args": { "id": "d1" } }),
    );
    assert_eq!(check["reason"], "unchanged");
    assert_eq!(check["rows"], check["recordedRows"]);
    // Nothing is used until the user confirms.
    let project = ok(&mut app, &json!({ "command": "project_get" }));
    assert_eq!(listed(&project, "d1")["available"], false, "{project}");
    let relinked = ok(
        &mut app,
        &json!({ "command": "dataset_relink", "args": { "id": "d1" } }),
    );
    assert_eq!(listed(&relinked["project"], "d1")["available"], true);
}

/// F-254: embedded data keeps the columns it was saved with. It is never read from a CSV
/// file again, whatever this version makes of that file.
#[test]
fn f_254_an_embedded_column_keeps_its_numbers() {
    let dir = TempDir::new("embedded-numbers");
    let mut app = self::app(dir.path());
    let csv = write_csv(dir.path(), "log.csv", "day;temp\n1;1234\n2;950\n");
    ok(
        &mut app,
        &json!({ "command": "dataset_open", "args": { "path": csv } }),
    );
    ok(
        &mut app,
        &json!({ "command": "spec_set", "args": { "text": spec("d1") } }),
    );
    let path = dir.path().join("p.sonarithm");
    ok(
        &mut app,
        &json!({ "command": "project_save_as", "args": { "path": path, "embedData": true } }),
    );
    write_csv(dir.path(), "log.csv", "day;temp\n1;1,234\n2;950\n");
    let mut app = self::app(dir.path());
    let opened = ok(
        &mut app,
        &json!({ "command": "project_open", "args": { "path": path } }),
    );
    assert_eq!(opened["diagnostics"], json!([]), "{opened}");
    let list = ok(&mut app, &json!({ "command": "dataset_list" }));
    assert_eq!(
        list["datasets"][0]["fields"][1]["dataType"], "Int64",
        "{list}"
    );
}

/// The `project_open` fuzz corpus (`fuzz/corpus/project_open`).
fn fuzz_corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/corpus/project_open")
}

/// The format 1.1 seeds of the fuzz corpus (RFC-0002 §12, testing): a function dataset with
/// a variable, and a `future-kind` storage with a field of its own. Each is written by
/// `project::write`, so it is a bundle this build produces. Returns `(file name, bytes)`.
fn format_1_1_seeds(dir: &Path) -> Vec<(&'static str, Vec<u8>)> {
    let mut app = self::app(dir);
    ok(
        &mut app,
        &json!({ "command": "function_open", "args": {
            "expr": "a * x ^ 2 - 1", "domain": [-2, 2], "samples": 41, "variables": { "a": 0.5 }
        } }),
    );
    let glide = json!({
        "specVersion": "0.4",
        "data": { "source": { "kind": "dataset", "id": "d1" } },
        "tracks": [{ "id": "f", "mark": "glide", "channels": { "pitch": { "field": "y" } } }]
    });
    ok(
        &mut app,
        &json!({ "command": "spec_set", "args": { "text": glide.to_string() } }),
    );
    let function = dir.join("seed-function.sonarithm");
    ok(
        &mut app,
        &json!({ "command": "project_save_as", "args": { "path": function, "embedData": true } }),
    );

    let spec = spec("d1").into_bytes();
    let mut crafted = manifest("1.1", &[member("specs/main.json", &spec)]);
    crafted["datasets"] = json!([{
        "id": "d1", "name": "later.dat", "storage": "future-kind",
        "futureDetail": { "level": 3 }, "fingerprint": "0".repeat(64), "rows": 3
    }]);
    let crafted_path = dir.join("crafted.sonarithm");
    craft(
        &crafted_path,
        &[("specs/main.json", spec, CompressionMethod::Deflated)],
        &crafted,
    );
    let future = dir.join("seed-future-kind.sonarithm");
    let opened = project::open(&crafted_path, &mut || 1).unwrap();
    let bytes = project::write(&opened.project, &future, true).unwrap();
    vec![
        ("seed-function", std::fs::read(&function).unwrap()),
        ("seed-future-kind", bytes),
    ]
}

/// Writes the format 1.1 seeds into the fuzz corpus. Run it after a change to the format:
/// `cargo nextest run -p sonarithm-app --run-ignored only fuzz_seeds_regenerate`.
#[test]
#[ignore = "writes into the source tree; run by hand to regenerate the seeds"]
fn fuzz_seeds_regenerate() {
    let dir = TempDir::new("fuzz-seeds");
    for (name, bytes) in format_1_1_seeds(dir.path()) {
        std::fs::write(fuzz_corpus().join(name), bytes).unwrap();
    }
}

/// Every seed of the `project_open` fuzz corpus holds the fuzz target's property on stable
/// builds too (the target needs nightly): it opens, saves, reopens with the same specs and
/// saves to the same bytes. The format 1.1 seeds open as RFC-0002 §12 says: the function
/// sampled again (at most `SNR-APP-093`, once another build fingerprints it), the
/// `future-kind` entry unavailable with `SNR-APP-035`.
#[test]
fn rfc_0002_12_the_fuzz_seeds_open_and_save_stably() {
    let dir = TempDir::new("fuzz-corpus");
    let mut names: Vec<String> = std::fs::read_dir(fuzz_corpus())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("seed-"))
        .collect();
    names.sort();
    for name in ["seed-function", "seed-future-kind"] {
        assert!(names.iter().any(|n| n == name), "{name} is in the corpus");
    }
    for name in &names {
        let input = dir.path().join(format!("{name}.sonarithm"));
        std::fs::copy(fuzz_corpus().join(name), &input).unwrap();
        let opened = project::open(&input, &mut || 1).unwrap_or_else(|e| panic!("{name}: {e}"));
        let again = dir.path().join(format!("{name}-again.sonarithm"));
        let first = project::write(&opened.project, &again, true).unwrap();
        std::fs::write(&again, &first).unwrap();
        let reopened = project::open(&again, &mut || 1).unwrap();
        assert_eq!(reopened.project.specs, opened.project.specs, "{name}");
        let second = project::write(&reopened.project, &again, true).unwrap();
        assert_eq!(first, second, "{name} saves stably");

        let codes: Vec<&str> = opened.warnings.iter().map(|w| w.code.as_str()).collect();
        let dataset = opened.project.datasets.first();
        match name.as_str() {
            "seed-function" => {
                // 093 only once another build fingerprints the samples differently (an
                // Arrow upgrade, F-222); `fuzz_seeds_regenerate` then refreshes the seed.
                assert!(
                    codes.iter().all(|c| *c == "SNR-APP-093"),
                    "{name}: {codes:?}"
                );
                let dataset = dataset.unwrap();
                assert!(
                    dataset.function.is_some() && dataset.table.is_some(),
                    "{name}"
                );
                assert_eq!(
                    manifest_of(&again)["formatVersion"],
                    "1.2",
                    "{name}: every save writes 1.2 (RFC-0008 §6)"
                );
            }
            "seed-future-kind" => {
                assert_eq!(codes, ["SNR-APP-035"], "{name}");
                assert!(dataset.unwrap().table.is_none(), "{name}");
                assert_eq!(
                    manifest_of(&again)["datasets"][0]["storage"],
                    "future-kind",
                    "{name}"
                );
            }
            _ => {}
        }
    }
}
