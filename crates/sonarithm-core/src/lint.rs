// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The lint pass ([ADR-0032](../../../docs/decisions/0032-the-lint-pass.md)): a [`Linter`]
//! reads the finished compile and reports diagnostics. It never changes the Score, and
//! nothing about it is recorded in the Score, so a Score and its hash are the same with or
//! without lint.
//!
//! The compiler builds a [`LintConfig`] from the spec's `lint` (RFC-0004 §4), so engines
//! never see the spec's own type, and hands each linter the Score after every shaper, the
//! analyzers' annotations and the facts its rules read: per track its mark and channel
//! mappings ([`TrackFacts`]), per mapped field its concept, polarity and values
//! ([`FieldFacts`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::diagnostic::{Severity, SpecPointer};
use crate::engine::{Annotation, CompileContext, CompileError, MarkKind};
use crate::ids::{RuleId, TrackId};
use crate::score::Score;

/// A lint pass (ADR-0032): it reads the finished compile and reports diagnostics through
/// `cx`. It never changes the Score, and nothing about it is recorded in the Score.
pub trait Linter: Send + Sync {
    /// Reports the diagnostics of every rule this linter owns, at their effective levels.
    ///
    /// # Errors
    ///
    /// A [`CompileError`] when the compile is cancelled or over budget.
    fn lint(&self, input: &LintInput<'_>, cx: &mut CompileContext) -> Result<(), CompileError>;
}

/// What a linter reads (ADR-0032).
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct LintInput<'a> {
    /// The Score after every shaper.
    pub score: &'a Score,
    /// The spec's `lint`, resolved.
    pub config: &'a LintConfig,
    /// Every analyzer's annotations.
    pub annotations: &'a [Annotation],
    /// Per track: its mark and channel mappings.
    pub tracks: &'a [TrackFacts],
    /// Per mapped field: its concept, polarity and values.
    pub fields: &'a [FieldFacts],
    /// The value of a static reference tone (`context.reference.kind: static-value`), when
    /// the spec asks for one: from the Score alone, a dynamic reference over a series that
    /// only rises looks the same.
    pub static_reference: Option<f64>,
}

impl<'a> LintInput<'a> {
    /// The input for `score` and the facts.
    #[must_use]
    pub const fn new(
        score: &'a Score,
        config: &'a LintConfig,
        annotations: &'a [Annotation],
        tracks: &'a [TrackFacts],
        fields: &'a [FieldFacts],
    ) -> Self {
        Self {
            score,
            config,
            annotations,
            tracks,
            fields,
            static_reference: None,
        }
    }

    /// The same input for a spec that asks for a static reference tone at `value`.
    #[must_use]
    pub const fn with_static_reference(mut self, value: Option<f64>) -> Self {
        self.static_reference = value;
        self
    }

    /// The facts of the field `name`, if a track maps it.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&'a FieldFacts> {
        self.fields.iter().find(|field| field.name == name)
    }
}

/// A lint rule's level (RFC-0004 §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LintLevel {
    /// The rule does not run; it is reported once as `info`.
    Off,
    /// Reported as information.
    Info,
    /// Reported as a warning.
    Warning,
    /// Reported as an error, which stops the compile.
    Error,
}

impl LintLevel {
    /// The diagnostic severity of this level, or `None` for [`Self::Off`].
    #[must_use]
    pub const fn severity(self) -> Option<Severity> {
        match self {
            Self::Off => None,
            Self::Info => Some(Severity::Info),
            Self::Warning => Some(Severity::Warning),
            Self::Error => Some(Severity::Error),
        }
    }
}

/// A rule turned off for the whole spec or one track, with the reason (RFC-0004 §4).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LintSuppression {
    /// The rule.
    pub rule: RuleId,
    /// The track it is off for, or `None` for every track.
    pub track: Option<TrackId>,
    /// Why.
    pub reason: String,
    /// Where the suppression is in the spec.
    pub at: SpecPointer,
}

impl LintSuppression {
    /// A suppression of `rule` for `track` (every track for `None`).
    #[must_use]
    pub fn new(rule: RuleId, track: Option<TrackId>, reason: String, at: SpecPointer) -> Self {
        Self {
            rule,
            track,
            reason,
            at,
        }
    }
}

/// The spec's `lint`, resolved by the compiler (ADR-0032).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct LintConfig {
    /// The levels the spec sets, by rule.
    pub levels: BTreeMap<RuleId, LintLevel>,
    /// The suppressions, in spec order.
    pub suppressions: Vec<LintSuppression>,
    /// Whether the experimental (`INFER`) rules run.
    pub experimental: bool,
}

impl LintConfig {
    /// The level of `rule`: the spec's, else `default`, the rule's own. An experimental
    /// rule the spec does not name is off unless `experimental` is set (ADR-0032).
    #[must_use]
    pub fn level(&self, rule: &RuleId, default: LintLevel, experimental: bool) -> LintLevel {
        match self.levels.get(rule) {
            Some(&level) => level,
            None if experimental && !self.experimental => LintLevel::Off,
            None => default,
        }
    }

    /// The suppression of `rule` for `track`, if one applies: one for that track, else one
    /// for every track.
    #[must_use]
    pub fn suppression(&self, rule: &RuleId, track: Option<&TrackId>) -> Option<&LintSuppression> {
        let of_rule = || self.suppressions.iter().filter(|s| &s.rule == rule);
        of_rule()
            .find(|s| s.track.is_some() && s.track.as_ref() == track)
            .or_else(|| of_rule().find(|s| s.track.is_none()))
    }
}

/// What lint knows of one track (ADR-0032).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TrackFacts {
    /// The track.
    pub id: TrackId,
    /// Its mark.
    pub mark: MarkKind,
    /// Each channel that maps a field, by channel name (`pitch`, `pan`, …), to the field.
    pub channels: BTreeMap<String, String>,
    /// Where the track is in the spec.
    pub at: SpecPointer,
}

impl TrackFacts {
    /// The facts of a track with no channel mapped yet.
    #[must_use]
    pub fn new(id: TrackId, mark: MarkKind, at: SpecPointer) -> Self {
        Self {
            id,
            mark,
            channels: BTreeMap::new(),
            at,
        }
    }

    /// The field `channel` maps, if any.
    #[must_use]
    pub fn field_of(&self, channel: &str) -> Option<&str> {
        self.channels.get(channel).map(String::as_str)
    }
}

/// Where a field's polarity comes from (ADR-0032).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PolaritySource {
    /// `polarity: "auto"` (the default): from the field's concept, else positive.
    Auto,
    /// Set in the spec.
    Spec,
}

/// Where a field's concept comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConceptSource {
    /// Declared in the spec's `data.fields`.
    Spec,
    /// Read from the data's own field metadata.
    Data,
}

/// What lint knows of one mapped field (ADR-0032).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FieldFacts {
    /// The field.
    pub name: String,
    /// Its concept, if any, and where it comes from.
    pub concept: Option<(String, ConceptSource)>,
    /// Where its pitch polarity comes from, for a field a pitch channel maps.
    pub polarity: Option<PolaritySource>,
    /// Its values by table row, `None` where missing or not numeric; shared, not copied.
    /// Built only for a field a rule reads (a pitch field); empty otherwise.
    pub values: Arc<[Option<f64>]>,
    /// How many distinct categories it has, for a categorical field.
    pub categories: Option<usize>,
    /// Its category label by table row, for a categorical field a rule reads (a timbre
    /// field); shared, not copied.
    pub labels: Option<Arc<[Option<String>]>>,
}

impl FieldFacts {
    /// The facts of field `name` with `values`.
    #[must_use]
    pub fn new(name: impl Into<String>, values: Arc<[Option<f64>]>) -> Self {
        Self {
            name: name.into(),
            concept: None,
            polarity: None,
            values,
            categories: None,
            labels: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(id: &'static str) -> RuleId {
        RuleId::from_static(id)
    }

    #[test]
    fn a_level_is_the_specs_else_the_rules_and_experimental_rules_wait_for_the_flag() {
        let mut config = LintConfig::default();
        config.levels.insert(rule("SDR-19"), LintLevel::Error);
        assert_eq!(
            config.level(&rule("SDR-19"), LintLevel::Warning, false),
            LintLevel::Error
        );
        assert_eq!(
            config.level(&rule("SDR-23"), LintLevel::Warning, false),
            LintLevel::Warning
        );
        assert_eq!(
            config.level(&rule("SDR-26"), LintLevel::Warning, true),
            LintLevel::Off,
            "an experimental rule is off by default"
        );
        config.experimental = true;
        assert_eq!(
            config.level(&rule("SDR-26"), LintLevel::Warning, true),
            LintLevel::Warning
        );
    }

    #[test]
    fn a_track_suppression_wins_over_a_spec_wide_one() {
        let at = SpecPointer::root();
        let config = LintConfig {
            suppressions: vec![
                LintSuppression::new(rule("SDR-19"), None, "all".to_owned(), at.clone()),
                LintSuppression::new(rule("SDR-19"), Some(TrackId::new("a")), "a".to_owned(), at),
            ],
            ..LintConfig::default()
        };
        let reason = |track: Option<TrackId>| {
            config
                .suppression(&rule("SDR-19"), track.as_ref())
                .map(|s| s.reason.clone())
        };
        assert_eq!(reason(Some(TrackId::new("a"))).as_deref(), Some("a"));
        assert_eq!(reason(Some(TrackId::new("b"))).as_deref(), Some("all"));
        assert_eq!(reason(None).as_deref(), Some("all"));
        assert_eq!(config.suppression(&rule("SDR-23"), None), None);
    }
}
