// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! AXONOTE, SONARITHM's musical engine (docs/architecture/07-engines.md, AXONOTE).
//!
//! C04-T02 brings the [`Quantize`](quantize::Quantize) shaper: in Presentation mode it moves
//! every data pitch to the nearest degree of the spec's `music.quantize` scale
//! ([`scales`], RFC-0004 §7) and reports the resolution that costs, in cents. The
//! [`guard`] refuses to quantize in any other mode, because Analysis mode keeps pitch
//! continuous (SDR-10). Instruments, MIDI and OSC arrive in later C04 tasks; live MIDI ports
//! and OSC sockets will live in `sonarithm-axonote-live`, so this crate stays pure and
//! builds for `wasm32-unknown-unknown`. C04-T03 adds the [`instruments`] catalogue: the
//! built-in presets of the instrument library, whose DSP is the render engine's.
//!
//! Quantized pitches reach the Score, so they are computed with exact IEEE 754 operations
//! only (ADR-0013); `clippy.toml` denies the `std` transcendental functions here. The engine
//! never depends on another engine (02 §3 rule 2).

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod codes;
pub mod engine;
pub mod guard;
pub mod instruments;
pub mod quantize;
pub mod scales;

pub use engine::{Axonote, ENGINE, is_used_by};
pub use quantize::{Quantize, ResolutionLoss};
pub use scales::{Scale, ScaleError};
