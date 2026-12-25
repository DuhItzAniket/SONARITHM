// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The render manifest, `<name>.render.json` (ADR-0013, 06 §7): everything needed to
//! reproduce and attribute an export.
//!
//! It records the engine and crate versions, the spec version and hash (and optionally the
//! canonical spec itself), the data fingerprint and provenance mix, the seed, sample rate,
//! block size and mode, the output file's hash and loudness, and the OS and architecture.
//! It holds no wall-clock time. **Paths are never absolute** (privacy, ADR-0012): file and
//! data-source names keep only their last component.
//!
//! The JSON Schema is generated from these types (`cargo xtask codegen`, schema at
//! [`MANIFEST_SCHEMA_PATH`]); manifests carry their [`MANIFEST_VERSION`].

use std::collections::BTreeMap;

use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use serde::{Deserialize, Serialize};
use sonarithm_core::{Mode, Sha256Digest};

/// The name of a mode as the spec writes it.
#[must_use]
pub fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Analysis => "analysis",
        Mode::Presentation => "presentation",
        Mode::Monitoring => "monitoring",
    }
}

/// The manifest format version. Bump it on any change to the serialized form.
///
/// Version 2 adds `spec.experimental` (RFC-0006 §4). Version 1 manifests still read: the
/// field is optional and left out when no experiment is on.
///
/// Version 3 adds `data.fingerprintScheme` (RFC-0008 §6), always written. Versions 1 and 2
/// still read, as fingerprint scheme 1.
///
/// Version 4 adds `stems`, the per-bus stem files (C04-T07, 06 §7). From version 4 a
/// manifest records the lowest version that can read it ([`RenderManifest::required_version`]),
/// as a Score does its IR version (RFC-0007 §4): a manifest without stems stays at
/// version 3, so its bytes and hash do not change.
///
/// Version 5 adds `instruments`, the user-supplied instrument files (`SoundFonts`) a render
/// played, each with its relative path and SHA-256 (C04-T04, RFC-0004 §9). A manifest
/// without them keeps the version its other fields need.
pub const MANIFEST_VERSION: u32 = 5;

/// The version of a manifest that lists stems but no instrument files.
pub const MANIFEST_VERSION_STEMS: u32 = 4;

/// The version of a manifest that uses no addition after version 3.
pub const MANIFEST_VERSION_BASE: u32 = 3;

/// Where the generated schema is committed, relative to the workspace root. The version 1
/// to 4 schemas stay as written.
pub const MANIFEST_SCHEMA_PATH: &str = "schemas/sonarithm-render-manifest-5.schema.json";

/// A render manifest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct RenderManifest {
    /// The lowest manifest format version that can read this manifest: 5 with instrument
    /// files, 4 with stems, else 3 (`MANIFEST_VERSION` is 5; 1 to 4 still read).
    pub manifest_version: u32,
    /// The software that rendered.
    pub sonarithm: Software,
    /// The Score that was rendered.
    pub score: ScoreInfo,
    /// The spec it was compiled from.
    pub spec: SpecInfo,
    /// The input data.
    pub data: DataInfo,
    /// Render settings.
    pub render: RenderSettings,
    /// The audio file.
    pub output: OutputInfo,
    /// The cue sidecar, if one was written.
    pub cues: Option<CueInfo>,
    /// One file per bus that has tracks, when stems were exported (C04-T07, manifest
    /// version 4); left out otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stems: Vec<StemInfo>,
    /// The instrument files (`SoundFonts`) the render played, by name, when any (C04-T04,
    /// manifest version 5); left out otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub instruments: Vec<InstrumentFile>,
    /// Where it ran.
    pub platform: Platform,
}

/// One stem: a bus's part of the master, in its own file (C04-T07, 06 §7). It was rendered
/// with the master's bus, master and limiter gains and its normalization gain (`output`'s
/// `gainDb` and `limitedFrames` apply), so the stems sum to the master.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct StemInfo {
    /// The bus: `data`, `context`, `earcon` or `monitor`.
    pub bus: String,
    /// The file name, with no directory.
    pub file: String,
    /// `wav` or `flac`, as the master.
    pub format: String,
    /// Bits per sample.
    pub bits_per_sample: u16,
    /// Channels.
    pub channels: u16,
    /// Frames per channel, as the master.
    pub frames: u64,
    /// SHA-256 of the file's bytes.
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub sha256: String,
    /// Integrated loudness in LUFS (EBU R128), or `None` for silence.
    pub integrated_lufs: Option<f64>,
    /// True peak in dBTP.
    pub true_peak_dbtp: f64,
}

/// Versions of the software.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct Software {
    /// The SONARITHM version (of `sonarithm-export`, which shares the workspace version).
    pub version: String,
    /// The git commit of the build, when the caller knows it.
    pub git: Option<String>,
    /// The engines that contributed, with their versions, from the Score header (context
    /// providers only when they added a track; shapers whenever they ran; 05 §4, #434).
    pub engines: BTreeMap<String, String>,
}

/// The rendered Score.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct ScoreInfo {
    /// The Score IR version.
    pub ir_version: u32,
    /// SHA-256 of the canonical Score, `sha256:` and 64 hex digits (05 §4.3).
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub hash: String,
}

/// The spec.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct SpecInfo {
    /// The spec language version, such as `0.1`.
    pub version: String,
    /// SHA-256 of the RFC 8785 canonical spec with defaults applied.
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub hash: String,
    /// The canonical spec itself, when embedded.
    pub embedded: Option<serde_json::Value>,
    /// The experimental switches that were on (RFC-0006), sorted; left out when none was
    /// (manifest version 2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub experimental: Vec<String>,
}

/// The input data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct DataInfo {
    /// SHA-256 fingerprint of the data (03 §2).
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub fingerprint: String,
    /// The scheme that computed `fingerprint` (RFC-0008 §6): 2 for the value-based
    /// fingerprint. A manifest of version 1 or 2 has none, and reads as scheme 1.
    #[serde(default = "fingerprint_scheme_1")]
    #[schemars(range(min = 1))]
    pub fingerprint_scheme: u32,
    /// Where it came from, without any directory.
    pub source: Option<DataSource>,
    /// The share of values in each provenance class (03 §4), for example `exact: 1.0`.
    pub provenance: BTreeMap<String, f64>,
}

const fn fingerprint_scheme_1() -> u32 {
    sonarithm_core::score::FINGERPRINT_SCHEME_1
}

/// A data source: its kind and a name with no directory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct DataSource {
    /// The source kind, such as `file`.
    pub kind: String,
    /// The name, with any directory removed.
    pub name: String,
}

impl DataSource {
    /// A source of `kind` named `name`. Any directory in `name` is dropped, so an absolute
    /// path never reaches the manifest.
    #[must_use]
    pub fn new(kind: impl Into<String>, name: &str) -> Self {
        Self {
            kind: kind.into(),
            name: file_name(name),
        }
    }
}

/// Render settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct RenderSettings {
    /// Frames per second.
    pub sample_rate: u32,
    /// The offline block size in frames.
    pub block_size: u32,
    /// The Score seed (SDR-02).
    pub seed: u64,
    /// The mode (SDR-36): `analysis`, `presentation` or `monitoring`.
    pub mode: String,
    /// The length in seconds.
    pub duration_s: f64,
    /// The ISO 226:2023 loudness level used for compensation (SDR-24), or `None` if off.
    pub loudness_compensation_phon: Option<f64>,
}

/// The audio file and its measured loudness.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct OutputInfo {
    /// The file name, with no directory.
    pub file: String,
    /// `wav` or `flac`.
    pub format: String,
    /// Bits per sample.
    pub bits_per_sample: u16,
    /// Channels.
    pub channels: u16,
    /// Frames per channel.
    pub frames: u64,
    /// SHA-256 of the file's bytes.
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub sha256: String,
    /// Integrated loudness in LUFS (EBU R128), or `None` for silence.
    pub integrated_lufs: Option<f64>,
    /// True peak in dBTP.
    pub true_peak_dbtp: f64,
    /// The static gain applied for loudness normalization, in dB (sound-design §6.3).
    pub gain_db: f64,
    /// Frames during which the master limiter reduced the level.
    pub limited_frames: u64,
}

/// An instrument file a render played (C04-T04): a `SoundFont` from the spec's
/// `instruments`. Its bytes enter the determinism tuple through their hash (ADR-0013).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct InstrumentFile {
    /// The name tracks use (the key in `instruments`).
    pub name: String,
    /// The file, relative to the spec; never absolute (ADR-0012).
    pub file: String,
    /// SHA-256 of the file's bytes.
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub sha256: String,
}

impl InstrumentFile {
    /// The file `path` of instrument `name`, whose bytes have the SHA-256 `sha256`
    /// (`sha256:` and 64 hex digits). A relative path is kept as written, with `/`
    /// separators; anything that looks absolute (a leading `/` or `\`, a drive) or climbs
    /// out of the spec's folder (a `..` segment) keeps only its last component, so no user
    /// directory reaches the manifest (ADR-0012).
    #[must_use]
    pub fn new(name: impl Into<String>, path: &str, sha256: impl Into<String>) -> Self {
        let relative = path.replace('\\', "/");
        // A `..` segment can climb into a user's folders (`../../Users/<name>/…`), so it is
        // treated like an absolute path.
        let absolute = relative.starts_with('/')
            || relative.contains(':')
            || relative.split('/').any(|segment| segment == "..");
        Self {
            name: name.into(),
            file: if absolute { file_name(path) } else { relative },
            sha256: sha256.into(),
        }
    }
}

/// The WebVTT cue sidecar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct CueInfo {
    /// The file name, with no directory.
    pub file: String,
    /// The number of cues.
    pub count: u32,
}

/// The OS and CPU architecture of the build.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct Platform {
    /// `windows`, `linux`, `macos`, …
    pub os: String,
    /// `x86_64`, `aarch64`, …
    pub arch: String,
}

impl Platform {
    /// The platform this code was compiled for (compile-time constants, not environment
    /// reads).
    #[must_use]
    pub fn current() -> Self {
        Self {
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
        }
    }
}

/// `sha256:` followed by the digest's hex digits.
#[must_use]
pub fn sha256_text(digest: &Sha256Digest) -> String {
    format!("sha256:{digest}")
}

/// The last component of `name`, after any `/`, `\` or drive `:`, so no directory, drive
/// or user name is kept.
#[must_use]
pub fn file_name(name: &str) -> String {
    name.rsplit(['/', '\\', ':'])
        .next()
        .unwrap_or_default()
        .to_owned()
}

impl RenderManifest {
    /// The lowest manifest version that can read this manifest: [`MANIFEST_VERSION`] when
    /// it lists instrument files, [`MANIFEST_VERSION_STEMS`] when it lists stems, else
    /// [`MANIFEST_VERSION_BASE`].
    #[must_use]
    pub fn required_version(&self) -> u32 {
        if !self.instruments.is_empty() {
            MANIFEST_VERSION
        } else if !self.stems.is_empty() {
            MANIFEST_VERSION_STEMS
        } else {
            MANIFEST_VERSION_BASE
        }
    }

    /// The manifest as pretty-printed JSON with a trailing newline.
    ///
    /// # Errors
    ///
    /// A `serde_json` error if a value cannot be written, such as a non-finite number.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        Ok(text)
    }
}

/// The JSON Schema (draft 2020-12) of [`RenderManifest`], pretty-printed with a trailing
/// newline. `cargo xtask codegen` writes it to [`MANIFEST_SCHEMA_PATH`].
#[must_use]
pub fn json_schema() -> String {
    let generator = SchemaSettings::draft2020_12().into_generator();
    let mut schema = generator.into_root_schema_for::<RenderManifest>();
    schema.insert(
        "$comment".to_owned(),
        "Generated by `cargo xtask codegen` from the sonarithm-export types; do not edit.".into(),
    );
    let mut text = serde_json::to_string_pretty(&schema).unwrap_or_default();
    text.push('\n');
    text
}
