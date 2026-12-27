// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! How much computing a search may take, and where it stopped (F-316).
//!
//! Work is counted, not timed, so a function gives the same result on every machine and in
//! every run (ADR-0013). One unit is one node of an expression ([`Expr::work`]), about 4 ns on
//! HW-01: a count of evaluations would not do, because one evaluation costs from 50 ns to
//! more than 100 µs within the limits of an expression.
//!
//! Every search goes from left to right and stops at one place ([`Stop`]). What it found up to
//! there is complete, and nothing is said about the rest but that it was not searched.

use crate::expr::Expr;

/// Why a search stopped before the end of the domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Reason {
    /// The list is full: there is more after it, which is not listed.
    ListFull,
    /// The work was used up: nobody has looked at the rest.
    WorkUsed,
}

/// Where a search stopped: it is complete before `x`, and when the list is full, at `x` too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// Where the rest begins.
    pub x: f64,
    /// Why it stopped there.
    pub reason: Reason,
}

impl Stop {
    /// The earlier of two stops.
    pub(crate) fn earlier(a: Option<Self>, b: Option<Self>) -> Option<Self> {
        match (a, b) {
            (Some(a), Some(b)) => Some(if b.x < a.x { b } else { a }),
            (a, b) => a.or(b),
        }
    }
}

/// Counts work against a limit.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Meter {
    used: u64,
    max: u64,
}

impl Meter {
    pub(crate) const fn new(max: u64) -> Self {
        Self { used: 0, max }
    }

    /// The same count against another limit.
    pub(crate) const fn up_to(self, max: u64) -> Self {
        Self { max, ..self }
    }

    pub(crate) const fn used(&self) -> u64 {
        self.used
    }

    /// Takes `work`, or nothing when less than that is left.
    pub(crate) fn spend(&mut self, work: u64) -> Option<()> {
        let used = self.used.saturating_add(work);
        if used > self.max {
            return None;
        }
        self.used = used;
        Some(())
    }

    /// Gives back `work` that was taken and not used.
    pub(crate) fn refund(&mut self, work: u64) {
        self.used = self.used.saturating_sub(work);
    }

    /// `expr` at `x`; `None` when the work is used up, which says nothing about the value.
    pub(crate) fn eval(&mut self, expr: &Expr, x: f64) -> Option<f64> {
        self.spend(expr.work())?;
        Some(expr.eval(x))
    }
}

/// How many of `points` can each take `each` units out of `work`.
pub(crate) fn affordable(points: usize, each: u64, work: u64) -> usize {
    usize::try_from(work / each.max(1)).map_or(points, |most| most.min(points))
}

/// `points` times `each`, as work.
pub(crate) fn total(points: usize, each: u64) -> u64 {
    u64::try_from(points)
        .unwrap_or(u64::MAX)
        .saturating_mul(each)
}
