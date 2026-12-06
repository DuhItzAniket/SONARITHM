// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! C04-T07 acceptance (FR-102, 06 §7): stem export per bus. Stems sum to the master within
//! the golden tolerance (ADR-0013 §2: −90 dBFS peak residual), the manifest lists every
//! stem with its hash, and it holds no absolute path.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests; clippy treats their helpers as non-test code"
)]

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use sonarithm_core::{
    Cents, Db, EngineId, InstrumentRef, Mode, Note, Score, ScoreEvent, ScoreHeader, ScoreTrack,
    Seconds, SpecVersion, Speech, TrackId, TrackRole,
};
use sonarithm_export::manifest::{MANIFEST_VERSION_BASE, json_schema};
use sonarithm_export::{
    AudioFormat, ExportOptions, ManifestInputs, Normalization, WavEncoding, export,
};

/// −90 dBFS, the golden null-test tolerance (ADR-0013 §2).
const TOLERANCE: f64 = 3.162_277_7e-5;

/// A data track, a context track and a speech track; `gain` sets how hard the master
/// limiter works.
fn score(gain: f64) -> Score {
    let mut header = ScoreHeader::new(SpecVersion::V0_1, Mode::Presentation, 7);
    header.duration = Seconds(2.0);
    let mut score = Score::new(header);
    for (id, role, pitch) in [
        ("melody", TrackRole::Data, 0.0),
        ("ticks", TrackRole::Context, -1200.0),
    ] {
        let mut track = ScoreTrack::new(
            TrackId::new(id),
            role,
            EngineId::from_static("numisona"),
            InstrumentRef("mallet".to_owned()),
        );
        track.gain = Db(gain);
        track.events = (0..6_u32)
            .map(|i| {
                ScoreEvent::Note(Note::new(
                    Seconds(0.05 + 0.3 * f64::from(i)),
                    Seconds(0.25),
                    Cents(pitch + 100.0 * f64::from(i)),
                ))
            })
            .collect();
        score.tracks.push(track);
    }
    let mut legend = ScoreTrack::new(
        TrackId::new("legend"),
        TrackRole::Speech,
        EngineId::from_static("audaxis"),
        InstrumentRef("speech".to_owned()),
    );
    legend.events = vec![ScoreEvent::Speech(Speech::new(Seconds(0.0), "Rising"))];
    score.tracks.push(legend);
    score
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sonarithm-stems-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The samples of a WAV file as f64, scaled to [−1, 1].
fn read_wav(path: &Path) -> Vec<f64> {
    let mut reader = hound::WavReader::open(path).unwrap();
    let spec = reader.spec();
    match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .map(|s| f64::from(s.unwrap()))
            .collect(),
        hound::SampleFormat::Int => {
            let scale = f64::from(1_u32 << (spec.bits_per_sample - 1));
            reader
                .samples::<i32>()
                .map(|s| f64::from(s.unwrap()) / scale)
                .collect()
        }
    }
}

/// The largest |Σ stems − master| over every sample of the export named `name`.
fn residual(dir: &Path, name: &str, stems: &[String]) -> f64 {
    let master = read_wav(&dir.join(format!("{name}.wav")));
    let mut sum = vec![0.0_f64; master.len()];
    for file in stems {
        let stem = read_wav(&dir.join(file));
        assert_eq!(stem.len(), master.len(), "{file}");
        for (total, sample) in sum.iter_mut().zip(stem) {
            *total += sample;
        }
    }
    sum.iter()
        .zip(&master)
        .map(|(s, m)| (s - m).abs())
        .fold(0.0, f64::max)
}

fn hex_sha256(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap();
    let hex = Sha256::digest(&bytes)
        .iter()
        .fold(String::new(), |hex, b| hex + &format!("{b:02x}"));
    format!("sha256:{hex}")
}

/// FR-102: in float WAV the stems sum to the master within 1e-6 (about −120 dBFS: f32
/// rounding of the bus sum), normalized and with the master limiter engaged (the stems take
/// the master's gains).
#[test]
fn fr_102_stems_sum_to_the_master_within_1e_6_in_float() {
    for (gain, limited) in [(-12.0, false), (18.0, true)] {
        let dir = scratch(&format!("sum-{gain}"));
        let options = ExportOptions::new(AudioFormat::Wav(WavEncoding::Float32)).with_stems();
        let manifest = export(
            &score(gain),
            &options,
            &ManifestInputs::default(),
            &dir,
            "x",
        )
        .unwrap()
        .manifest;
        assert_eq!(manifest.output.limited_frames > 0, limited, "gain {gain}");
        let files: Vec<String> = manifest.stems.iter().map(|s| s.file.clone()).collect();
        let worst = residual(&dir, "x", &files);
        assert!(worst < 1e-6, "gain {gain}: residual {worst}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// The same within −90 dBFS, the golden tolerance (ADR-0013 §2), in 24-bit PCM, where each
/// file's quantization adds at most half an LSB (about −144 dBFS).
#[test]
fn fr_102_stems_sum_to_the_master_within_minus_90_dbfs_in_24_bit() {
    let dir = scratch("pcm24");
    let options = ExportOptions::new(AudioFormat::Wav(WavEncoding::Pcm24)).with_stems();
    let manifest = export(&score(0.0), &options, &ManifestInputs::default(), &dir, "x")
        .unwrap()
        .manifest;
    let files: Vec<String> = manifest.stems.iter().map(|s| s.file.clone()).collect();
    let worst = residual(&dir, "x", &files);
    assert!(worst < TOLERANCE, "residual {worst}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The manifest lists one stem per bus with tracks (speech has none), each with the hash of
/// its file; it validates against the version 4 schema and holds no absolute path.
#[test]
fn fr_102_the_manifest_lists_every_stem_without_absolute_paths() {
    let dir = scratch("manifest");
    let options = ExportOptions::new(AudioFormat::Flac).with_stems();
    let exported = export(
        &score(0.0),
        &options,
        &ManifestInputs::default(),
        &dir,
        r"C:\Users\someone\out\temps",
    )
    .unwrap();
    let manifest = exported.manifest;
    assert_eq!(manifest.manifest_version, 4);
    let buses: Vec<&str> = manifest.stems.iter().map(|s| s.bus.as_str()).collect();
    assert_eq!(buses, ["data", "context"]);
    for stem in &manifest.stems {
        assert_eq!(stem.file, format!("temps.{}.flac", stem.bus));
        assert_eq!(stem.format, "flac");
        assert_eq!(stem.frames, manifest.output.frames);
        assert_eq!(stem.channels, 2);
        assert_eq!(stem.sha256, hex_sha256(&dir.join(&stem.file)));
    }
    assert!(!dir.join("temps.earcon.flac").exists());

    let text = std::fs::read_to_string(dir.join("temps.render.json")).unwrap();
    let instance: serde_json::Value = serde_json::from_str(&text).unwrap();
    let schema: serde_json::Value = serde_json::from_str(&json_schema()).unwrap();
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    compiler
        .add_resource("urn:sonarithm:render-manifest", schema)
        .unwrap();
    let index = compiler
        .compile("urn:sonarithm:render-manifest", &mut schemas)
        .unwrap();
    if let Err(error) = schemas.validate(&instance, index) {
        panic!("the manifest does not match its schema: {error}");
    }
    // ADR-0012: no absolute path, drive or user directory anywhere.
    for needle in ["Users", "someone", ":\\", "\\\\", "/"] {
        let found = text
            .lines()
            .find(|line| line.contains(needle) && !line.contains("\"sha256:"));
        assert_eq!(found, None, "`{needle}` in the manifest");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Without stems the manifest is unchanged: version 3, no `stems` key, the same bytes as
/// before C04-T07, and the version 3 schema still accepts it.
#[test]
fn without_stems_the_manifest_stays_version_3() {
    let dir = scratch("v3");
    let options = ExportOptions::new(AudioFormat::Wav(WavEncoding::Pcm24));
    let manifest = export(&score(0.0), &options, &ManifestInputs::default(), &dir, "x")
        .unwrap()
        .manifest;
    assert_eq!(manifest.manifest_version, MANIFEST_VERSION_BASE);
    assert_eq!(manifest.stems, []);
    let text = std::fs::read_to_string(dir.join("x.render.json")).unwrap();
    assert!(!text.contains("\"stems\""));
    assert!(!dir.join("x.data.wav").exists());
    let instance: serde_json::Value = serde_json::from_str(&text).unwrap();
    let v3: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../schemas/sonarithm-render-manifest-3.schema.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    compiler.add_resource("urn:v3", v3).unwrap();
    let index = compiler.compile("urn:v3", &mut schemas).unwrap();
    assert!(schemas.validate(&instance, index).is_ok());
    let _ = std::fs::remove_dir_all(dir);
}

/// SDR-01, ADR-0013: stems are deterministic, and normalization uses the master's gain.
#[test]
fn stems_are_deterministic_and_share_the_master_gain() {
    let (a, b) = (scratch("det-a"), scratch("det-b"));
    let options = ExportOptions::new(AudioFormat::Wav(WavEncoding::Pcm24)).with_stems();
    let first = export(&score(-12.0), &options, &ManifestInputs::default(), &a, "x")
        .unwrap()
        .manifest;
    let second = export(&score(-12.0), &options, &ManifestInputs::default(), &b, "x")
        .unwrap()
        .manifest;
    assert_eq!(first, second);
    assert!(first.output.gain_db > 0.0, "the quiet Score was raised");
    let mut preserve = options.clone();
    preserve.normalization = Normalization::Preserve;
    let kept = export(
        &score(-12.0),
        &preserve,
        &ManifestInputs::default(),
        &a,
        "kept",
    )
    .unwrap()
    .manifest;
    // The data stem got the master's gain: its loudness moved by the same amount.
    let raised = first.stems[0].integrated_lufs.unwrap() - kept.stems[0].integrated_lufs.unwrap();
    assert!(
        (raised - first.output.gain_db).abs() < 0.05,
        "{raised} vs {}",
        first.output.gain_db
    );
    let _ = (std::fs::remove_dir_all(a), std::fs::remove_dir_all(b));
}

/// The coordinator's reader condition for manifest version 4: a stored version 3 manifest
/// (written before C04-T07) still validates against the version 3 schema, reads with this
/// build's reader, keeps its version and has no stems, and writes back byte for byte.
#[test]
fn a_stored_version_3_manifest_still_reads() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/v3.render.json");
    let text = std::fs::read_to_string(fixture)
        .unwrap()
        .replace("\r\n", "\n");
    let instance: serde_json::Value = serde_json::from_str(&text).unwrap();
    let v3: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../schemas/sonarithm-render-manifest-3.schema.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    compiler.add_resource("urn:v3-stored", v3).unwrap();
    let index = compiler.compile("urn:v3-stored", &mut schemas).unwrap();
    assert!(schemas.validate(&instance, index).is_ok());
    let read: sonarithm_export::RenderManifest = serde_json::from_str(&text).unwrap();
    assert_eq!(read.manifest_version, 3);
    assert_eq!(read.stems, []);
    assert_eq!(read.required_version(), MANIFEST_VERSION_BASE);
    assert_eq!(read.to_json().unwrap(), text);
}

const SHA: &str = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// C04-T04: an export that played instrument files lists them (manifest version 5) with
/// relative paths and hashes; it validates against the version 5 schema.
#[test]
fn version_5_lists_instrument_files_without_absolute_paths() {
    let dir = scratch("v5");
    let options = ExportOptions::new(AudioFormat::Wav(WavEncoding::Pcm24)).with_stems();
    let mut inputs = ManifestInputs::default();
    inputs.instruments = vec![
        sonarithm_export::InstrumentFile::new("piano", r"sounds\piano.sf2", SHA),
        sonarithm_export::InstrumentFile::new("organ", r"C:\Users\someone\organ.sf2", SHA),
    ];
    let manifest = export(&score(0.0), &options, &inputs, &dir, "x")
        .unwrap()
        .manifest;
    assert_eq!(manifest.manifest_version, 5);
    let files: Vec<&str> = manifest
        .instruments
        .iter()
        .map(|i| i.file.as_str())
        .collect();
    assert_eq!(files, ["sounds/piano.sf2", "organ.sf2"]);
    let text = std::fs::read_to_string(dir.join("x.render.json")).unwrap();
    assert!(!text.contains("someone") && !text.contains("Users"));
    let instance: serde_json::Value = serde_json::from_str(&text).unwrap();
    let schema: serde_json::Value = serde_json::from_str(&json_schema()).unwrap();
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    compiler.add_resource("urn:v5", schema).unwrap();
    let index = compiler.compile("urn:v5", &mut schemas).unwrap();
    assert!(schemas.validate(&instance, index).is_ok());
    let _ = std::fs::remove_dir_all(dir);
}

/// The lowest readable version: instruments need 5, stems alone 4, neither 3.
#[test]
fn the_manifest_version_is_the_lowest_that_reads_it() {
    let dir = scratch("versions");
    let plain = ExportOptions::new(AudioFormat::Wav(WavEncoding::Pcm24));
    let mut inputs = ManifestInputs::default();
    let version = |options: &ExportOptions, inputs: &ManifestInputs, name: &str| {
        export(&score(0.0), options, inputs, &dir, name)
            .unwrap()
            .manifest
            .manifest_version
    };
    assert_eq!(version(&plain, &inputs, "a"), 3);
    assert_eq!(version(&plain.clone().with_stems(), &inputs, "b"), 4);
    inputs.instruments = vec![sonarithm_export::InstrumentFile::new(
        "piano",
        "piano.sf2",
        SHA,
    )];
    assert_eq!(version(&plain, &inputs, "c"), 5);
    let _ = std::fs::remove_dir_all(dir);
}

/// ADR-0012 (maintenance review): a relative path that climbs out of the spec's folder can
/// name a user's directories, so it keeps only its file name, as an absolute path does.
#[test]
fn an_instrument_path_with_dot_dot_keeps_only_its_file_name() {
    let file = sonarithm_export::InstrumentFile::new("gm", "../../Users/someone/Music/gm.sf2", SHA);
    assert_eq!(file.file, "gm.sf2");
    let kept = sonarithm_export::InstrumentFile::new("gm", "sounds/gm.sf2", SHA);
    assert_eq!(kept.file, "sounds/gm.sf2");
}
