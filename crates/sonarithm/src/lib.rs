// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! SONARITHM turns data into structured, navigable sound. This facade is its stable public
//! API: compile a declarative spec plus data into a Score (the canonical sound IR), inspect
//! and describe it, and (from A05's export crate) render it to audio files.
//!
//! ```
//! use sonarithm::{Sonarithm, Spec};
//!
//! let snr = Sonarithm::builder().with_default_engines().build()?;
//! let spec = Spec::from_json_str(r#"{
//!     "specVersion": "0.1",
//!     "name": "Temperatures",
//!     "data": { "source": { "kind": "inline", "values": [
//!         { "day": 1, "temp": 8.5 }, { "day": 2, "temp": 9.25 }, { "day": 3, "temp": 7.0 } ] } },
//!     "substrate": { "time": { "field": "day" } },
//!     "tracks": [{ "id": "temps", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }]
//! }"#)?;
//! let compiled = snr.compile(&spec)?;
//! for d in compiled.diagnostics().iter() {
//!     println!("{d}"); // applied defaults, each with its design-rule ID
//! }
//! println!("{}", compiled.describe()); // L1/L2 text, deterministic
//! # Ok::<(), sonarithm::Error>(())
//! ```
//!
//! A quick start covers the common case, one x and one y field:
//!
//! ```no_run
//! # use sonarithm::Sonarithm;
//! let compiled = Sonarithm::new()
//!     .quick()
//!     .data_file("temps.csv")?
//!     .x("year")
//!     .y("anomaly")
//!     .compile()?;
//! # Ok::<(), sonarithm::Error>(())
//! ```
//!
//! # Stability
//!
//! The types and functions of this crate follow the project's versioning policy
//! (docs/engineering/release-process.md): before 1.0, a minor release may break them, and
//! every break is in the changelog. Types re-exported from the implementation crates
//! (`sonarithm-core`, `-spec`, `-data`) are part of this API where they appear in it; the
//! implementation crates themselves carry no separate promise
//! (docs/architecture/11-bindings-cli-plugins.md §1).
//!
//! # Features
//!
//! | Feature | Default | Effect |
//! |---|---|---|
//! | `fs` | on | Read specs and data files from paths |
//! | `xlsx` | on | XLSX and ODS sources |
//! | `zstd` | on | Zstandard-compressed Parquet and Arrow IPC (builds C code) |
//! | `full` | off | Everything non-copyleft |
//!
//! Without default features the crate builds for `wasm32-unknown-unknown`.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod api;
mod chart;
mod compiled;
mod error;
mod function;
mod instruments;
pub mod lint;
pub mod query;
mod quick;
mod render;
mod spec;
/// Mapping suggestions (C05-T09, FR-132): what the design rules propose for a dataset
/// ([`Sonarithm::suggest`]), each with its rule IDs, its words and a JSON Patch.
pub mod suggest {
    pub use sonarithm_i18n::{I18nError, Localizer, SOURCE_LOCALE};
    pub use sonarithm_numisona::polarity::Polarity;
    pub use sonarithm_numisona::suggest::{
        Choice, Direction, Kind, ListenerCounts, MAX_SERIES, SuggestError, Suggestion, Suggestions,
        Words,
    };
}

pub use api::{Builder, Datasets, Sonarithm};
#[cfg(feature = "fs")]
pub use chart::read_chart;
pub use chart::{Chart, read_chart_bytes, summary_diagnostic, summary_sentence};
pub use compiled::{Compiled, DiagnosticCounts, Summary, TrackSummary};
pub use error::Error;
pub use function::{
    CriticalPoint, ExpressionCheck, FUNCTION_DURATION_S, Function, check_expression,
    function_analysis, function_spec, read_function, read_function_with_ids,
};
pub use instruments::{PreparedInstruments, prepare_instruments, prepare_instruments_in};
pub use quick::{QUICK_DATASET, Quick};
pub use render::{
    AudioFormat, Normalization, RenderManifest, RenderOptions, Rendered, WavEncoding,
};
/// AXONOTE's musical choices, for a host that offers them (C04-T09): the instrument library
/// and the scales of `music.quantize` with what each costs.
pub mod music {
    pub use sonarithm_axonote::instruments::{DEFAULT, Evidence, Preset, library};
    pub use sonarithm_axonote::scales::{Scale, ScaleCost, ScaleError};
    pub use sonarithm_spec::v02::MODES;
}
pub use sonarithm_curvasona::FunctionSpec;
/// The audification speed-up calculator (SDR-31): k, the duration T/k and the audible band
/// of a series, and the seismic preset.
pub use sonarithm_curvasona::audify::{
    Readout as AudifyReadout, SEISMIC_K, Spacing as AudifySpacing, Speedup,
    calculate as audify_speedup, readout as audify_readout,
    unplayable_spacing as audify_unplayable_spacing,
};
/// Descriptions (C05-T05): the text of [`Compiled::describe`], and the facts it is worded
/// from ([`Compiled::facts`]), whose format is experimental.
pub use sonarithm_echometric::describe::{
    Description, Fact, FactKind, FactList, Level, Qualifier, Quantity, QuantityKind, UnitName,
};
pub use sonarithm_plotsona::{
    Budgets, ChartData, ChartType, ClassCounts, CorrectionRecord, CorrectionSet, ExtractOptions,
    ExtractionReport, Point, Series, SeriesReport, XValue,
};

/// A raster chart before it is read (C02-T10, ADR-0017 "Raster calibration"): inspect the
/// image, and check a calibration as it is entered, without extracting.
pub mod raster {
    pub use sonarithm_plotsona::raster::preview::{
        AxisFit, CalibrationCheck, ColourMask, MAX_VALUES, PixelMap, RasterInfo, ReadValue,
        anchor_area, anchors_outside, check, inspect, inspect_image, iso_from_ms, pixel_of,
        series_past,
    };
    pub use sonarithm_plotsona::raster::{PixelRect, Raster};
}
pub use spec::{Migration, Spec};

pub use sonarithm_core::engine::{CancelToken, EngineManifest};
pub use sonarithm_core::score::{Mode, SpecVersion, TrackRole};
pub use sonarithm_core::{Diagnostic, Diagnostics, Score, Severity};
#[cfg(feature = "fs")]
pub use sonarithm_data::read_file;
pub use sonarithm_data::{
    Capacity, DataBundle, DataError, Format, ReadOptions, Snapshot, StreamTable, Table,
    read_batches, read_bytes,
};
pub use sonarithm_numisona::polarity::PolarityProfile;
/// The design rules the spec's `lint` governs (RFC-0004 §4): the lint pass's and the ones
/// still reported by their engines (SDR-14 by NUMISONA, and by AUDAXIS a reference tone of
/// SDR-17 that was left out, ADR-0032).
pub use sonarithm_spec::v02::LINT_RULES;

pub use sonarithm_spec::{Mark, SPEC_VERSION};

/// Diagnostics as `miette` reports, with spans in the spec text and help from the code
/// registry, for command-line and editor front ends (12 §1). miette's narratable handler
/// renders them as plain text for screen readers.
pub use sonarithm_spec::report::{SpecReport, reports};

/// The Score IR types (05 §4): tracks, events, markers and the header.
pub use sonarithm_core::score;
/// Unit newtypes used in the Score: `Seconds`, `Cents`, `Hz`, `Db`, `Pan`.
pub use sonarithm_core::units;

/// The SONARITHM version of this build, such as `0.1.0-alpha`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The JSON Schemas SONARITHM publishes (`sonarithm schema --kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SchemaKind {
    /// The spec schema of the current version (`schemas/sonarithm-spec-0.4.schema.json`).
    Spec,
}

impl SchemaKind {
    /// Every kind, in order.
    pub const ALL: [Self; 1] = [Self::Spec];

    /// The kind's name on the command line, such as `spec`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Spec => "spec",
        }
    }
}

/// The JSON Schema of `kind`, as published in `schemas/`.
///
/// ```
/// let schema = sonarithm::schema(sonarithm::SchemaKind::Spec);
/// assert!(schema.contains("specVersion"));
/// ```
#[must_use]
pub fn schema(kind: SchemaKind) -> String {
    match kind {
        SchemaKind::Spec => sonarithm_spec::json_schema(),
    }
}
