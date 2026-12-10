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
//! built-in presets of the instrument library, whose DSP is the render engine's. C04-T04
//! adds [`soundfont`]: the instruments a spec defines in `instruments` with kind
//! `soundfont`, played through rustysynth from bytes the host reads, with one MIDI channel
//! per note so pitch stays continuous (SDR-10). [`sf2`] writes the tiny `SoundFont` the
//! tests play, because none is bundled (OD-22).
//!
//! Quantized pitches reach the Score, so they are computed with exact IEEE 754 operations
//! only (ADR-0013); `clippy.toml` denies the `std` transcendental functions here. `SoundFont`
//! audio never reaches the Score; rustysynth's own maths may differ across platforms in
//! the lowest bits, so its golden audio is compared with tolerance. The engine
//! never depends on another engine (02 §3 rule 2).

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod codes;
pub mod engine;
pub mod guard;
pub mod instruments;
pub mod live;
pub mod mpe;
pub mod quantize;
pub mod scales;
pub mod sf2;
pub mod soundfont;

pub use engine::{Axonote, ENGINE, is_used_by};
pub use quantize::{Quantize, ResolutionLoss};
pub use scales::{Scale, ScaleError};
pub use soundfont::{SoundFontProvider, SoundFontVoices};
