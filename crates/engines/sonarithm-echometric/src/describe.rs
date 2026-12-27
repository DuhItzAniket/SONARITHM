// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Deterministic L1 and L2 descriptions (C05-T05; A11Y-01, A11Y-02, FR-081; 10 §4), in the
//! levels of Lundgard & Satyanarayan (2021): L1 says what the sonification encodes and how,
//! L2 the statistics and trends of its data.
//!
//! The work has two steps. [`facts()`] computes a [`FactList`] from the spec, the Score, the
//! data and the annotations; [`Writer::describe`] words that list with the Fluent catalogue.
//! The writer sees nothing but the list, so a description cannot state a number that is not
//! a fact. In phase D04 a language model may phrase the same list, and every number it
//! writes is checked against it. There is no L3 text here, and L4 (interpretation) has no
//! representation at all (A11Y-02).
//!
//! A number is stated plainly only when the values behind it are `exact`, `vector` or
//! `user_edited` (03 §4 rule 3, AGENTS rule 7); otherwise its fact carries a [`Qualifier`],
//! which the writer always words.

mod facts;
mod gather;
mod text;

pub use facts::{
    FORMAT, Fact, FactKind, FactList, Level, Qualifier, Quantity, QuantityKind, UnitName,
};
pub use gather::{Described, LISTED, facts};
pub use text::{Description, Writer};
