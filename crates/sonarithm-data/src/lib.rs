// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The SONARITHM data layer: an Arrow-backed `DataBundle`, file sources, type and concept
//! inference, transforms and M4/LTTB downsampling, with provenance carried on every value
//! (docs/architecture/03-data-model.md, ADR-0006).
//!
//! Field semantics live in Arrow field metadata under the `snr.` prefix ([`meta`]), so
//! they survive Parquet and Arrow IPC round trips.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod bundle;
pub mod codes;
pub mod downsample;
pub mod error;
pub mod find;
pub mod fingerprint;
mod infer;
pub mod meta;
pub mod play;
pub mod provenance;
pub mod slots;
pub mod source;
pub mod stream;
pub mod table;
pub mod transform;
pub mod view;

pub use bundle::{
    Annotation, AnnotationKind, BundleId, DataBundle, Format, SourceDescriptor, SourceKind,
};
pub use downsample::{TileCache, XRange, lttb, m4};
pub use error::{DataError, Limit};
pub use fingerprint::{
    FINGERPRINT_SCHEME, bundle_fingerprint, table_fingerprint, table_fingerprint_v1,
};
pub use meta::{Concept, FieldMeta, FieldType, Role, Unit};
pub use play::{default_series, play_positions, play_rows};
pub use provenance::{ProvenanceMix, RowProvenance};
pub use source::{
    CsvKind, CsvLayout, CsvLine, CsvOptions, CsvValue, JsonOptions, Limits, Loaded, ReadOptions,
    read_batches, read_bytes,
};
#[cfg(feature = "xlsx")]
pub use source::{SheetOptions, SheetRef};
#[cfg(feature = "fs")]
pub use source::{read_file, read_parquet_at};
pub use stream::{Appended, Capacity, Snapshot, StreamTable};
pub use table::{DictionaryKeyError, Table, dictionary_keys};
pub use transform::{
    AggregateFn, AggregateOp, BinMethod, NormalizeMethod, ResampleMethod, SmoothMethod, SortOrder,
    Transform, TransformRecord, apply, apply_all,
};
