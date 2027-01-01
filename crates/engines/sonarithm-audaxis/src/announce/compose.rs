// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The announcement composer (08 §4, keyboard-and-navigation §8).
//!
//! An announcement is a list of parts (keyboard §8.1): value, x, series, position, level,
//! tags, provenance and hint. The listener chooses terse or verbose and the order of the
//! parts (A11Y-12). Each part is one catalogue message, and `announce-join` puts parts
//! together, so every announcement is one message as the pseudo-locale check requires.
//!
//! - **Units.** Speech uses spoken unit names (terse or verbose); the display text, for
//!   the log, the readout and braille, uses symbols. Both come from the same value and
//!   precision (DL-P12).
//! - **Provenance.** A value that is not stated plainly (03 §4 rule 3) always carries its
//!   qualifier: the part can be moved but not removed (keyboard §8.1, AGENTS rule 7).
//! - **Series.** The series name is left out when it has not changed since the last
//!   announcement (Zong et al. 2022).
//! - **Hints.** Verbose only, on the first visit to a kind of node.

use std::collections::BTreeSet;

use sonarithm_core::engine::is_rest_label;
use sonarithm_core::ids::{AnalyzerId, RowRange, RowRef, TrackId};
use sonarithm_core::nav::{
    AxisName, NavKind, NavNode, NavNodeId, NavTree, PointNode, Polarity, XType, XValue,
};
use sonarithm_core::provenance::Provenance;
use sonarithm_i18n::{
    Args, DateLength, DatePattern, I18nError, Localizer, Number, NumberOptions, UnitRef, UnitStyle,
};
use sonarithm_spec::sections::LegendPart;

use crate::earcons::EarconId;
use crate::nav::cursor::{Cursor, Edge, Invalid, Move, Outcome, Verb, WhereAmI, XTarget};

/// How much an announcement says (A11Y-12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Verbosity {
    /// The value and little else.
    Terse,
    /// The full description.
    Verbose,
}

/// A part of an announcement (keyboard §8.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    /// The series name, when it changed.
    Series,
    /// The x label, date or category.
    X,
    /// The value with its unit.
    Value,
    /// "195 of 365".
    Position,
    /// The level on a level change, or the segment a step entered.
    Level,
    /// Insights at this node, and "nearest".
    Tags,
    /// The qualifier of a value that is not stated plainly. Always present when it applies.
    Provenance,
    /// A key hint, verbose only, on the first visit to a kind of node.
    Hint,
}

/// The key names hints speak. They follow the keymap, which the listener may change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyNames {
    /// The key that moves into a node (Down).
    pub explore: String,
    /// The key that activates a node (Enter).
    pub activate: String,
}

impl Default for KeyNames {
    fn default() -> Self {
        Self {
            explore: "Down".to_owned(),
            activate: "Enter".to_owned(),
        }
    }
}

/// The listener's announcement settings (A11Y-12; profiles in B03-T08).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Terse or verbose.
    pub verbosity: Verbosity,
    /// The part order at terse.
    pub terse: Vec<Part>,
    /// The part order at verbose.
    pub verbose: Vec<Part>,
    /// The key names hints use.
    pub keys: KeyNames,
}

impl Default for Settings {
    /// Keyboard §8.1 defaults. Terse: value, x, tags, provenance. Verbose: series, x,
    /// value, position, tags, provenance, hint. The level part leads both, so a level
    /// change is heard first.
    fn default() -> Self {
        Self {
            verbosity: Verbosity::Terse,
            terse: vec![
                Part::Level,
                Part::Value,
                Part::X,
                Part::Tags,
                Part::Provenance,
            ],
            verbose: vec![
                Part::Level,
                Part::Series,
                Part::X,
                Part::Value,
                Part::Position,
                Part::Tags,
                Part::Provenance,
                Part::Hint,
            ],
            keys: KeyNames::default(),
        }
    }
}

impl Settings {
    /// The part order for `verbosity`, with the provenance part added at the end if the
    /// listener removed it: it can be moved, never removed.
    #[must_use]
    pub fn order(&self, verbosity: Verbosity) -> Vec<Part> {
        let mut order = match verbosity {
            Verbosity::Terse => self.terse.clone(),
            Verbosity::Verbose => self.verbose.clone(),
        };
        let mut seen = BTreeSet::new();
        order.retain(|part| seen.insert(*part));
        if !order.contains(&Part::Provenance) {
            order.push(Part::Provenance);
        }
        order
    }
}

/// The queue class of an announcement (keyboard §9.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    /// Point, segment, series and lateral moves: only the latest survives.
    Navigation,
    /// Where am I, query answers, descriptions: superseded by the next command.
    Response,
    /// Modes, exports, errors: queued, never superseded by navigation.
    Status,
    /// Stream events: low priority, rate-limited (B06).
    Stream,
    /// The text equivalent of a boundary or invalid-action earcon.
    EarconText,
}

/// How the screen reader should treat it (08 §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Politeness {
    /// Navigation and status.
    Polite,
    /// Errors, device loss and true alarms only.
    Assertive,
}

/// A composed announcement.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Announcement {
    /// The queue class.
    pub class: Class,
    /// Polite or assertive.
    pub politeness: Politeness,
    /// The text to speak, with spoken unit names.
    pub speech: String,
    /// The same announcement with unit symbols, for the log, the readout and braille.
    pub display: String,
    /// The node it describes, for the announcement history (A11Y-24).
    pub node: Option<NavNodeId>,
    /// The earcon that goes with it.
    pub earcon: Option<EarconId>,
    /// Whether it is spoken; terse earcon texts only go to the log (keyboard §9.1).
    pub speak: bool,
    /// Whether it reports an error; errors are never dropped.
    pub error: bool,
}

impl Announcement {
    /// A status announcement from text the app already localized, such as "Export
    /// finished".
    #[must_use]
    pub fn status(speech: impl Into<String>, display: impl Into<String>) -> Self {
        Self {
            class: Class::Status,
            politeness: Politeness::Polite,
            speech: speech.into(),
            display: display.into(),
            node: None,
            earcon: None,
            speak: true,
            error: false,
        }
    }

    /// An error announcement: assertive, and never dropped.
    #[must_use]
    pub fn error(speech: impl Into<String>, display: impl Into<String>) -> Self {
        Self {
            politeness: Politeness::Assertive,
            error: true,
            ..Self::status(speech, display)
        }
    }
}

/// Which context cues the legend says are on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LegendCues {
    /// The tick track (SDR-16).
    pub ticks: bool,
    /// The reference tone (SDR-17).
    pub reference: bool,
}

fn yes(on: bool) -> &'static str {
    if on { "yes" } else { "no" }
}

/// The pieces of one announcement before ordering: a leading name and the parts.
#[derive(Default)]
struct Pieces {
    name: Option<String>,
    series: Option<String>,
    x: Option<String>,
    value: Option<String>,
    position: Option<String>,
    level: Option<String>,
    tags: Vec<String>,
    provenance: Option<String>,
    hint: Option<String>,
}

/// What the parts of one node say, decided once for both renderings.
#[derive(Clone, Copy)]
struct Plan {
    verbosity: Verbosity,
    with_series: bool,
    with_hint: bool,
}

/// What a composer remembers between announcements: the last series named (so an
/// unchanged series is not repeated, keyboard §8.1) and the kinds of node whose hint was
/// given. A host that builds a composer per command keeps this between them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    last_series: Option<NavNodeId>,
    visited: BTreeSet<&'static str>,
}

impl Memory {
    /// Forgets everything, such as after a recompile renumbered the nodes.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// A question of the query menu (keyboard-and-navigation §7), asked of the series under the
/// cursor. The B03 subset (B03-T09); mean, median, mode, standard deviation, sum and count
/// come with ECHOMETRIC's statistics.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Query {
    /// The series' summary: its name, points and range.
    Summary,
    /// Its smallest value and where it is.
    Minimum,
    /// Its largest value and where it is.
    Maximum,
    /// Its value range and span.
    Range,
    /// The value at the point nearest an x.
    ValueAt(XTarget),
    /// A statistic ECHOMETRIC computed over the series' values (C05-T06): mean, median,
    /// mode, standard deviation, sum or count. AUDAXIS only words it.
    Statistic(sonarithm_core::query::StatAnswer),
}

/// An insight in words, for a list ([`Composer::insight_line`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct InsightLine {
    /// What it is, its value and where it is. It ends with `qualifier`, so whoever shows only
    /// the text still says that a value is an estimate (AGENTS rule 7).
    pub text: String,
    /// That it rests on estimates, if it does.
    pub qualifier: Option<String>,
}

/// Composes announcements for one localizer and settings.
#[derive(Debug)]
pub struct Composer<'l> {
    localizer: &'l Localizer,
    settings: Settings,
    last_series: Option<NavNodeId>,
    visited: BTreeSet<&'static str>,
    excluded: BTreeSet<NavNodeId>,
}

impl<'l> Composer<'l> {
    /// A composer.
    #[must_use]
    pub fn new(localizer: &'l Localizer, settings: Settings) -> Self {
        Self {
            localizer,
            settings,
            last_series: None,
            visited: BTreeSet::new(),
            excluded: BTreeSet::new(),
        }
    }

    /// A composer that continues from `memory`.
    #[must_use]
    pub fn with_memory(localizer: &'l Localizer, settings: Settings, memory: Memory) -> Self {
        Self {
            last_series: memory.last_series,
            visited: memory.visited,
            ..Self::new(localizer, settings)
        }
    }

    /// What this composer remembers, for [`Composer::with_memory`].
    #[must_use]
    pub fn memory(&self) -> Memory {
        Memory {
            last_series: self.last_series,
            visited: self.visited.clone(),
        }
    }

    /// The settings.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Changes the settings (a verbosity toggle or a new part order).
    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    /// The announcement for a verb's outcome; `cursor` is the cursor after the verb, which
    /// says which series are filtered out.
    ///
    /// # Errors
    ///
    /// An [`I18nError`] if a catalogue message cannot be formatted.
    pub fn outcome(
        &mut self,
        tree: &NavTree,
        cursor: &Cursor,
        outcome: &Outcome,
    ) -> Result<Announcement, I18nError> {
        self.excluded = cursor.excluded().collect();
        let verbosity = self.settings.verbosity;
        match outcome {
            Outcome::Moved(m) => {
                let mut announcement = self.node_with(tree, m.to, Some(m), verbosity)?;
                announcement.earcon = outcome.earcon();
                Ok(announcement)
            }
            Outcome::Boundary { at, edge } => {
                let id = match verbosity {
                    Verbosity::Terse => "announce-boundary",
                    Verbosity::Verbose => "announce-boundary-verbose",
                };
                let text = self.message(id, &Args::new().text("edge", edge_key(*edge)))?;
                Ok(self.earcon_text(text, *at, EarconId::Boundary))
            }
            Outcome::Invalid { at, reason } => {
                let id = match verbosity {
                    Verbosity::Terse => "announce-invalid",
                    Verbosity::Verbose => "announce-invalid-verbose",
                };
                let text = self.message(id, &Args::new().text("reason", reason_key(*reason)))?;
                Ok(self.earcon_text(text, *at, EarconId::Invalid))
            }
            Outcome::Describe { node } => self.describe(tree, *node),
            Outcome::Toggled { series, filter, .. } => {
                let mut announcement = self.node_with(tree, *filter, None, Verbosity::Terse)?;
                announcement.class = Class::Response;
                announcement.node = Some(*series);
                Ok(announcement)
            }
        }
    }

    /// The announcement for arriving at `node` with no move context.
    ///
    /// # Errors
    ///
    /// As [`Composer::outcome`].
    pub fn node(&mut self, tree: &NavTree, node: NavNodeId) -> Result<Announcement, I18nError> {
        self.node_with(tree, node, None, self.settings.verbosity)
    }

    /// The parts of `node` for the braille review line (B03-T10, keyboard §10): in symbol
    /// form, in the listener's terse order (A11Y-12), not joined, so the line can keep or
    /// leave out whole parts ([`crate::braille::review_line`]). The level and hint parts
    /// are left out, the position is added after the value and x when the order lacks it
    /// (keyboard §10 names it), and the provenance part stays, as everywhere.
    ///
    /// # Errors
    ///
    /// As [`Composer::outcome`].
    pub fn review_fields(
        &self,
        tree: &NavTree,
        node: NavNodeId,
    ) -> Result<Vec<crate::braille::ReviewField>, I18nError> {
        let Some(found) = tree.node(node) else {
            return Ok(Vec::new());
        };
        let plan = Plan {
            verbosity: Verbosity::Terse,
            with_series: false,
            with_hint: false,
        };
        let pieces = self.pieces(tree, node, found, None, plan, UnitStyle::Symbol)?;
        let mut order: Vec<Part> = self
            .settings
            .order(Verbosity::Terse)
            .into_iter()
            .filter(|part| !matches!(part, Part::Level | Part::Hint))
            .collect();
        if !order.contains(&Part::Position) {
            let after = order
                .iter()
                .rposition(|part| matches!(part, Part::Value | Part::X))
                .map_or(order.len(), |at| at + 1);
            order.insert(after, Part::Position);
        }
        let mut fields: Vec<crate::braille::ReviewField> = pieces
            .name
            .iter()
            .map(|text| crate::braille::ReviewField {
                part: Part::Series,
                text: text.clone(),
            })
            .collect();
        for part in order {
            let texts: Vec<String> = match part {
                Part::Series => pieces.series.iter().cloned().collect(),
                Part::X => pieces.x.iter().cloned().collect(),
                Part::Value => pieces.value.iter().cloned().collect(),
                Part::Position => pieces.position.iter().cloned().collect(),
                Part::Tags => pieces.tags.clone(),
                Part::Provenance => pieces.provenance.iter().cloned().collect(),
                Part::Level | Part::Hint => Vec::new(),
            };
            fields.extend(
                texts
                    .into_iter()
                    .map(|text| crate::braille::ReviewField { part, text }),
            );
        }
        Ok(fields)
    }

    /// The full verbose description of `node` (Enter on a point), whatever the verbosity.
    ///
    /// # Errors
    ///
    /// As [`Composer::outcome`].
    pub fn describe(&mut self, tree: &NavTree, node: NavNodeId) -> Result<Announcement, I18nError> {
        let plan = Plan {
            verbosity: Verbosity::Verbose,
            with_series: true,
            with_hint: false,
        };
        let mut announcement = self.render(tree, node, None, plan)?;
        announcement.class = Class::Response;
        Ok(announcement)
    }

    /// The current value when playback pauses (A11Y-09, FR-051): "Paused" and the node.
    ///
    /// # Errors
    ///
    /// As [`Composer::outcome`].
    pub fn paused(&mut self, tree: &NavTree, node: NavNodeId) -> Result<Announcement, I18nError> {
        let mut announcement = self.node(tree, node)?;
        let paused = |localizer: &Localizer, rest: &str| {
            localizer.format(
                "announce-join",
                &Args::new()
                    .text("first", localizer.format("announce-paused", &Args::new())?)
                    .text("rest", rest),
            )
        };
        announcement.speech = paused(self.localizer, &announcement.speech)?;
        announcement.display = paused(self.localizer, &announcement.display)?;
        announcement.class = Class::Response;
        Ok(announcement)
    }

    /// Said where a node's own text could not be made: a point is never met with silence
    /// (F-330, A11Y-08). It replaces a text that waits, as the node's own would.
    ///
    /// # Errors
    ///
    /// As [`Composer::outcome`]; only a broken catalogue has them.
    pub fn not_worded(&self, node: Option<NavNodeId>) -> Result<Announcement, I18nError> {
        let text = self.message("announce-not-worded", &Args::new())?;
        Ok(Announcement {
            class: Class::Navigation,
            node,
            ..Announcement::status(text.clone(), text)
        })
    }

    /// The same for the answer to a question ([`Composer::query`]).
    ///
    /// # Errors
    ///
    /// As [`Composer::not_worded`].
    pub fn answer_not_worded(&self) -> Result<Announcement, I18nError> {
        let text = self.message("announce-answer-not-worded", &Args::new())?;
        Ok(Announcement {
            class: Class::Response,
            ..Announcement::status(text.clone(), text)
        })
    }

    /// The same for a line of a list of insights ([`Composer::insight_line`]).
    ///
    /// # Errors
    ///
    /// As [`Composer::not_worded`].
    pub fn insight_not_worded(&self) -> Result<InsightLine, I18nError> {
        Ok(InsightLine {
            text: self.message("announce-insight-not-worded", &Args::new())?,
            qualifier: None,
        })
    }

    /// The same for an alarm ([`Composer::alarm`]), which is never dropped.
    ///
    /// # Errors
    ///
    /// As [`Composer::not_worded`].
    pub fn alarm_not_worded(&self) -> Result<Announcement, I18nError> {
        let text = self.message("announce-alarm-not-worded", &Args::new())?;
        Ok(Announcement {
            earcon: Some(EarconId::Alarm),
            ..Announcement::error(text.clone(), text)
        })
    }

    /// The text of a configured alarm (`E-ALARM`; keyboard §11, 08 §4): "Alarm: outlier,
    /// humidity, 95 percent, estimated". The insight of `detector` that starts at `row` on
    /// the series of `track` says what happened, in which series and at which value, with
    /// its unit and, for an estimate, its qualifier (AGENTS rule 7). The series is always
    /// named, whatever the listener's part order, because an alarm interrupts. `None` when
    /// `tree` has no such insight.
    ///
    /// It is assertive and an error for the queue, so it is spoken during playback and never
    /// dropped. It names no node: the tree of a live window is not the one being explored.
    ///
    /// # Errors
    ///
    /// As [`Composer::outcome`].
    pub fn alarm(
        &self,
        tree: &NavTree,
        detector: &AnalyzerId,
        track: Option<&TrackId>,
        row: RowRef,
    ) -> Result<Option<Announcement>, I18nError> {
        let series_at = |target: Option<NavNodeId>| {
            let id = target.and_then(|target| series_of(tree, target))?;
            match tree.node(id).map(|node| (&node.kind, &node.label)) {
                Some((NavKind::Series(series), label)) => Some((&series.track, label.as_deref())),
                _ => None,
            }
        };
        let found = tree.iter().find_map(|(id, node)| match &node.kind {
            NavKind::Insight(insight)
                if insight.analyzer == *detector
                    && insight.rows.table == row.table
                    && insight.rows.start == row.row =>
            {
                let series = series_at(insight.target);
                let same = track.is_none() || series.map(|(id, _)| id) == track;
                same.then_some((id, node, series.and_then(|(_, label)| label)))
            }
            _ => None,
        });
        let Some((id, node, series)) = found else {
            return Ok(None);
        };
        let plan = Plan {
            verbosity: self.settings.verbosity,
            with_series: false,
            with_hint: false,
        };
        let label = node
            .label
            .as_deref()
            .map(|label| self.insight_label(detector.as_str(), label))
            .transpose()?;
        let series = series.map(|label| self.text(label)).transpose()?;
        let text = |units| -> Result<String, I18nError> {
            let pieces = self.pieces(tree, id, node, None, plan, units)?;
            let parts: Vec<String> = [
                label.clone(),
                series.clone(),
                pieces.value,
                pieces.provenance,
            ]
            .into_iter()
            .flatten()
            .collect();
            self.message(
                "earcon-alarm",
                &Args::new().text("condition", self.join(&parts)?),
            )
        };
        let speech = match self.settings.verbosity {
            Verbosity::Terse => text(UnitStyle::Terse)?,
            Verbosity::Verbose => text(UnitStyle::Verbose)?,
        };
        let mut announcement = Announcement::error(speech, text(UnitStyle::Symbol)?);
        announcement.earcon = Some(EarconId::Alarm);
        Ok(Some(announcement))
    }

    /// The insight `node` as a line of a list (A11Y-24, C05-T11): what it is, its value, where
    /// it is, and whether it rests on estimates, verbose whatever the setting. It names no
    /// series and no place in a group, which the list shows itself. `None` for another node.
    ///
    /// # Errors
    ///
    /// As [`Composer::outcome`].
    pub fn insight_line(
        &self,
        tree: &NavTree,
        node: NavNodeId,
    ) -> Result<Option<InsightLine>, I18nError> {
        let Some((found, insight)) = tree.node(node).and_then(|found| match &found.kind {
            NavKind::Insight(insight) => Some((found, insight)),
            _ => None,
        }) else {
            return Ok(None);
        };
        let plan = Plan {
            verbosity: Verbosity::Verbose,
            with_series: false,
            with_hint: false,
        };
        let pieces = self.pieces(tree, node, found, None, plan, UnitStyle::Symbol)?;
        let label = found
            .label
            .as_deref()
            .map(|label| self.insight_label(insight.analyzer.as_str(), label))
            .transpose()?;
        let parts: Vec<String> = [label, pieces.value, pieces.x, pieces.provenance.clone()]
            .into_iter()
            .flatten()
            .collect();
        Ok(Some(InsightLine {
            text: self.join(&parts)?,
            qualifier: pieces.provenance,
        }))
    }

    /// The spoken legend (SDR-18, sound-design §7.3), verbose whatever the setting: the
    /// title, the x range, each series' value range with its unit, the pitch mapping with
    /// its polarity, the mode and the context cues that are on. `parts` are the spec's
    /// `context.legend.parts`; the mode and the cues are always said.
    ///
    /// # Errors
    ///
    /// As [`Composer::outcome`].
    pub fn legend(
        &self,
        tree: &NavTree,
        parts: &[LegendPart],
        mode: &str,
        cues: LegendCues,
    ) -> Result<Announcement, I18nError> {
        let mut speech = Vec::new();
        let mut display = Vec::new();
        for (units, out) in [
            (UnitStyle::Verbose, &mut speech),
            (UnitStyle::Symbol, &mut display),
        ] {
            *out = self.legend_parts(tree, parts, units)?;
            out.push(self.message("announce-legend-mode", &Args::new().text("mode", mode))?);
            out.push(
                self.message(
                    "announce-legend-cues",
                    &Args::new()
                        .text("ticks", yes(cues.ticks))
                        .text("reference", yes(cues.reference)),
                )?,
            );
        }
        Ok(Announcement {
            class: Class::Response,
            politeness: Politeness::Polite,
            speech: self.join(&speech)?,
            display: self.join(&display)?,
            node: Some(tree.root()),
            earcon: None,
            speak: true,
            error: false,
        })
    }

    fn legend_parts(
        &self,
        tree: &NavTree,
        parts: &[LegendPart],
        units: UnitStyle,
    ) -> Result<Vec<String>, I18nError> {
        let mut out = Vec::new();
        let has = |part: LegendPart| parts.contains(&part);
        if has(LegendPart::Title)
            && let Some(NavKind::Dataset(dataset)) = tree.node(tree.root()).map(|n| &n.kind)
            && let Some(title) = &dataset.title
        {
            out.push(self.text(title)?);
        }
        if has(LegendPart::XRange)
            && let Some(axes) = tree.landmark("axes")
            && let Some(&x_axis) = tree.children(axes).first()
            && let Some(node) = tree.node(x_axis)
            && let NavKind::Axis(axis) = &node.kind
            && let (Some(label), Some(range)) = (node.label.as_deref(), axis.range)
        {
            let from = self.x_label(tree, Some(&XValue::Number(range.min)), true)?;
            let to = self.x_label(tree, Some(&XValue::Number(range.max)), true)?;
            if let (Some(from), Some(to)) = (from, to) {
                out.push(
                    self.message(
                        "announce-legend-x",
                        &Args::new()
                            .text("field", label)
                            .text("range", self.range(from, to, false)?),
                    )?,
                );
            }
        }
        for series in tree.series() {
            let Some(node) = tree.node(series) else {
                continue;
            };
            let NavKind::Series(info) = &node.kind else {
                continue;
            };
            let label = node.label.clone().unwrap_or_default();
            if has(LegendPart::YRange)
                && let Some(range) = info.range
            {
                let unit = if has(LegendPart::Units) {
                    info.unit.as_deref().map(|text| UnitRef {
                        text,
                        ucum: info.ucum.as_deref(),
                    })
                } else {
                    None
                };
                let from = self.quantity(range.min, unit, units)?;
                let to = self.quantity(range.max, unit, units)?;
                out.push(
                    self.message(
                        "announce-legend-y",
                        &Args::new()
                            .text("series", label.as_str())
                            .text("range", self.range(from, to, false)?),
                    )?,
                );
            }
            if has(LegendPart::Polarity)
                && let Some(pitch) = info.pitch_hz
            {
                let hz = |v: f64| Number::with_options(v, NumberOptions::fixed(0));
                let polarity = match info.polarity {
                    Some(Polarity::Positive) => "positive",
                    Some(Polarity::Negative) => "negative",
                    None => "other",
                };
                out.push(
                    self.message(
                        "announce-legend-mapping",
                        &Args::new()
                            .number_with("low", hz(pitch.min))
                            .number_with("high", hz(pitch.max))
                            .text("polarity", polarity),
                    )?,
                );
            }
        }
        Ok(out)
    }

    /// The answer to a query (keyboard §7), about the series under `cursor` (or the first
    /// series when the cursor is in none). It is a response: announced, written to the log,
    /// and it never moves the cursor; the targets are found on a copy of it. A question with
    /// no answer says a short reason, spoken in terse mode too: the person asked, and silence
    /// would leave them waiting.
    ///
    /// # Errors
    ///
    /// As [`Composer::outcome`].
    pub fn query(
        &mut self,
        tree: &NavTree,
        cursor: &Cursor,
        query: &Query,
    ) -> Result<Announcement, I18nError> {
        let Some(series) = cursor.query_series(tree) else {
            let reason = if tree.series().next().is_none() {
                reason_key(Invalid::NoValues)
            } else {
                "all-excluded"
            };
            return self.refused_query(cursor, reason);
        };
        if *query == Query::Summary {
            return self.describe(tree, series);
        }
        if let Query::Statistic(answer) = query {
            return self.statistic(tree, series, answer);
        }
        // The targets come from the cursor's own verbs, run on a copy in this series. The
        // cursor remembers its series on the dataset, an axis or a filter too, where those
        // verbs do not work, so what counts is the node it stands on.
        let mut probe = cursor.clone();
        if series_of(tree, probe.node()) != Some(series) {
            let Some(first) = first_point(tree, series).and_then(|p| Cursor::at(tree, p)) else {
                return self.invalid_query(cursor, Invalid::NoValues);
            };
            probe = first;
            probe.set_excluded(cursor.excluded());
        }
        let verb = match query {
            Query::Minimum => Some(Verb::Minimum),
            Query::Maximum => Some(Verb::Maximum),
            Query::ValueAt(x) => Some(Verb::GoTo(x.clone())),
            _ => None,
        };
        let target = match verb.map(|verb| probe.apply(tree, &verb)) {
            Some(Outcome::Moved(m)) => Some(m.to),
            // Already on the extreme or the nearest point: the cursor's own node.
            Some(Outcome::Boundary { at, .. }) => Some(at),
            Some(Outcome::Invalid { reason, .. }) => return self.invalid_query(cursor, reason),
            _ => None,
        };
        let name = tree
            .node(series)
            .and_then(|node| node.label.as_deref())
            .map(|label| self.text(label))
            .transpose()?
            .unwrap_or_default();
        let verbose = self.settings.verbosity == Verbosity::Verbose;
        let mut out = Vec::with_capacity(2);
        for units in [UnitStyle::Verbose, UnitStyle::Symbol] {
            let text = match (query, target) {
                (Query::Range, _) => match self.range_answer(tree, series, &name, units)? {
                    // A range over estimated points says how many are estimates, as the
                    // series' own announcement does (03 §4, A11Y-02).
                    Some(text) => match self.estimates(tree, series, verbose, true)? {
                        Some(qualifier) => self.join(&[text, qualifier])?,
                        None => text,
                    },
                    None => return self.invalid_query(cursor, Invalid::NoValues),
                },
                (_, Some(point)) => {
                    let Some(NavKind::Point(p)) = tree.node(point).map(|n| &n.kind) else {
                        return self.invalid_query(cursor, Invalid::NotHere);
                    };
                    let value = self.point_value(tree, point, p.value, units)?;
                    let x = match self.x_label(tree, p.x.as_ref(), true)? {
                        Some(x) => x,
                        None => self.message(
                            "announce-position",
                            &Args::new()
                                .number("index", count(p.index + 1))
                                .number("total", count(len64(tree.points(series).len()))),
                        )?,
                    };
                    let id = match query {
                        Query::Minimum => "announce-query-minimum",
                        Query::Maximum => "announce-query-maximum",
                        _ => "announce-query-value-at",
                    };
                    let answer = self.message(
                        id,
                        &Args::new()
                            .text("series", name.as_str())
                            .text("value", value)
                            .text("x", x),
                    )?;
                    // An estimate is never stated as exact (03 §4, A11Y-02): the point's
                    // qualifier follows its value, as in a navigation announcement.
                    match self.provenance(p.provenance, verbose)? {
                        Some(qualifier) => self.join(&[answer, qualifier])?,
                        None => answer,
                    }
                }
                _ => return self.invalid_query(cursor, Invalid::NotHere),
            };
            out.push(text);
        }
        let display = out.pop().unwrap_or_default();
        let speech = out.pop().unwrap_or_default();
        Ok(Announcement {
            class: Class::Response,
            politeness: Politeness::Polite,
            speech,
            display,
            node: target.or(Some(series)),
            earcon: None,
            speak: true,
            error: false,
        })
    }

    /// A statistic's answer (keyboard §7): "Mean of Temperature, 365 points: 15.2 °C", in the
    /// series' units, with how many of the values are estimates when any are (AGENTS rule 7).
    /// An unavailable statistic says why: no values, not meaningful for continuous values, no
    /// value repeats, too few values, values that do not add up, or a result too large. A
    /// count says how many are missing, also when all of them are. A spread of dates or
    /// instants is a duration; a mode names at most three ties, then how many more.
    fn statistic(
        &self,
        tree: &NavTree,
        series: NavNodeId,
        answer: &sonarithm_core::query::StatAnswer,
    ) -> Result<Announcement, I18nError> {
        use sonarithm_core::query::{Statistic, Unavailable};
        let name = tree
            .node(series)
            .and_then(|node| node.label.as_deref())
            .map(|label| self.text(label))
            .transpose()?
            .unwrap_or_default();
        let point = first_point(tree, series).unwrap_or(series);
        let key = match answer.statistic {
            Statistic::Mean => "mean",
            Statistic::Median => "median",
            Statistic::Mode => "mode",
            Statistic::StandardDeviation => "standard-deviation",
            Statistic::Sum => "sum",
            _ => "count",
        };
        let points = self.message(
            "announce-points",
            &Args::new().number("count", count(answer.count)),
        )?;
        let mut out = Vec::with_capacity(2);
        for units in [UnitStyle::Verbose, UnitStyle::Symbol] {
            let base = Args::new().text("series", name.as_str());
            let text = if answer.statistic == Statistic::Count {
                if answer.count == 0 {
                    self.message(
                        "announce-query-count-none",
                        &base.number("missing", count(answer.missing)),
                    )?
                } else if answer.missing > 0 {
                    self.message(
                        "announce-query-count-missing",
                        &base
                            .text("points", points.as_str())
                            .number("missing", count(answer.missing)),
                    )?
                } else {
                    self.message(
                        "announce-query-count",
                        &base.text("points", points.as_str()),
                    )?
                }
            } else if let Some(value) = answer.value {
                let value = self.statistic_value(tree, point, answer, value, units)?;
                if answer.statistic == Statistic::Mode && !answer.ties.is_empty() {
                    self.mode_ties(tree, point, answer, base.text("value", value), units)?
                } else {
                    self.message(
                        &format!("announce-query-{key}"),
                        &base.text("points", points.as_str()).text("value", value),
                    )?
                }
            } else {
                let reason = match answer.unavailable {
                    Some(Unavailable::NotMeaningful) => "not-meaningful",
                    Some(Unavailable::NoRepeat) => "no-repeat",
                    Some(Unavailable::TooFew) => "too-few",
                    Some(Unavailable::NotAdditive) => "not-additive",
                    Some(Unavailable::NonFinite) => "non-finite",
                    _ => "no-values",
                };
                self.message(
                    "announce-query-unavailable",
                    &base.text("statistic", key).text("reason", reason),
                )?
            };
            // An answer over estimates says how many (03 §4, A11Y-02).
            let text = if answer.estimated > 0 && answer.value.is_some() {
                let qualifier = self.message(
                    "announce-query-estimated",
                    &Args::new().number("estimated", count(answer.estimated)),
                )?;
                self.join(&[text, qualifier])?
            } else {
                text
            };
            out.push(text);
        }
        let display = out.pop().unwrap_or_default();
        let speech = out.pop().unwrap_or_default();
        Ok(Announcement {
            class: Class::Response,
            politeness: Politeness::Polite,
            speech,
            display,
            node: Some(series),
            earcon: None,
            speak: true,
            error: false,
        })
    }

    /// A mode with ties: the first [`MODE_TIES_SPOKEN`] named, the rest counted.
    fn mode_ties(
        &self,
        tree: &NavTree,
        point: NavNodeId,
        answer: &sonarithm_core::query::StatAnswer,
        base: Args,
        units: UnitStyle,
    ) -> Result<String, I18nError> {
        let ties = answer
            .ties
            .iter()
            .take(MODE_TIES_SPOKEN)
            .map(|tie| self.point_value(tree, point, Some(*tie), units))
            .collect::<Result<Vec<_>, _>>()?;
        let others = answer.ties.len().saturating_sub(MODE_TIES_SPOKEN);
        let base = base.text("ties", ties.join(", "));
        if others > 0 {
            self.message(
                "announce-query-mode-ties-more",
                &base.number("others", count(others as u64)),
            )
        } else {
            self.message("announce-query-mode-ties", &base)
        }
    }

    /// A statistic's value in the series' unit, or, for a spread of dates or instants, as a
    /// duration.
    fn statistic_value(
        &self,
        tree: &NavTree,
        point: NavNodeId,
        answer: &sonarithm_core::query::StatAnswer,
        value: f64,
        units: UnitStyle,
    ) -> Result<String, I18nError> {
        use sonarithm_core::query::{Measure, Statistic};
        match answer.measure {
            Measure::Days if answer.statistic == Statistic::StandardDeviation => {
                self.duration(value * 86_400.0, units)
            }
            Measure::Seconds if answer.statistic == Statistic::StandardDeviation => {
                self.duration(value, units)
            }
            _ => self.point_value(tree, point, Some(value), units),
        }
    }

    /// `seconds` as a duration in the largest unit it fills: days, hours, minutes or seconds
    /// ("14 days", "3.5 hours").
    fn duration(&self, seconds: f64, units: UnitStyle) -> Result<String, I18nError> {
        let (value, ucum) = match seconds.abs() {
            s if s >= 86_400.0 => (seconds / 86_400.0, "d"),
            s if s >= 3_600.0 => (seconds / 3_600.0, "h"),
            s if s >= 60.0 => (seconds / 60.0, "min"),
            _ => (seconds, "s"),
        };
        let unit = UnitRef {
            text: ucum,
            ucum: Some(ucum),
        };
        self.quantity(value, Some(unit), units)
    }

    /// "Range of Temperature: 3.1 to 28.7 °C, span 25.6 °C", or `None` for a series with no
    /// values.
    fn range_answer(
        &self,
        tree: &NavTree,
        series: NavNodeId,
        name: &str,
        units: UnitStyle,
    ) -> Result<Option<String>, I18nError> {
        let Some(NavKind::Series(node)) = tree.node(series).map(|n| &n.kind) else {
            return Ok(None);
        };
        let Some(range) = node.range else {
            return Ok(None);
        };
        let point = first_point(tree, series).unwrap_or(series);
        let value = |v: f64| self.point_value(tree, point, Some(v), units);
        self.message(
            "announce-query-range",
            &Args::new()
                .text("series", name)
                .text("from", value(range.min)?)
                .text("to", value(range.max)?)
                .text("span", value(range.max - range.min)?),
        )
        .map(Some)
    }

    fn invalid_query(&self, cursor: &Cursor, reason: Invalid) -> Result<Announcement, I18nError> {
        self.refused_query(cursor, reason_key(reason))
    }

    /// A question that has no answer: a response like any answer, so it is spoken at both
    /// verbosities, unlike a move that goes nowhere, whose earcon says enough.
    fn refused_query(&self, cursor: &Cursor, reason: &str) -> Result<Announcement, I18nError> {
        let id = match self.settings.verbosity {
            Verbosity::Verbose => "announce-invalid-verbose",
            Verbosity::Terse => "announce-invalid",
        };
        let text = self.message(id, &Args::new().text("reason", reason))?;
        Ok(Announcement {
            class: Class::Response,
            speak: true,
            ..self.earcon_text(text, cursor.node(), EarconId::Invalid)
        })
    }

    /// The "where am I" report (keyboard §6, A11Y-07), verbose whatever the setting: every
    /// level of the path with its position, then the neighbours and the excluded series.
    ///
    /// # Errors
    ///
    /// As [`Composer::outcome`].
    pub fn where_am_i(
        &mut self,
        tree: &NavTree,
        report: &WhereAmI,
    ) -> Result<Announcement, I18nError> {
        let mut speech = Vec::new();
        let mut display = Vec::new();
        for step in &report.path {
            let Some(node) = tree.node(step.node) else {
                continue;
            };
            for (units, out) in [
                (UnitStyle::Verbose, &mut speech),
                (UnitStyle::Symbol, &mut display),
            ] {
                let name = self.name_of(tree, step.node, node, units)?;
                let position = (step.node != tree.root())
                    .then(|| {
                        self.message(
                            "announce-position-verbose",
                            &Args::new()
                                .text("kind", node.kind.name())
                                .number("index", count(step.position))
                                .number("total", count(step.of)),
                        )
                    })
                    .transpose()?;
                let pieces: Vec<String> = [name, position].into_iter().flatten().collect();
                if !pieces.is_empty() {
                    out.push(self.join(&pieces)?);
                }
                if let NavKind::Point(point) = &node.kind {
                    out.push(self.point_value(tree, step.node, point.value, units)?);
                }
            }
        }
        for (neighbour, id) in [
            (report.previous, "announce-previous"),
            (report.next, "announce-next"),
        ] {
            if let Some(n) = neighbour
                && let Some(NavKind::Point(p)) = tree.node(n).map(|node| &node.kind)
            {
                speech.push(self.message(
                    id,
                    &Args::new().text(
                        "text",
                        self.point_value(tree, n, p.value, UnitStyle::Verbose)?,
                    ),
                )?);
                display.push(self.message(
                    id,
                    &Args::new().text(
                        "text",
                        self.point_value(tree, n, p.value, UnitStyle::Symbol)?,
                    ),
                )?);
            }
        }
        let excluded = self.message(
            "announce-excluded",
            &Args::new().number("count", count(report.excluded.len() as u64)),
        )?;
        speech.push(excluded.clone());
        display.push(excluded);
        Ok(Announcement {
            class: Class::Response,
            politeness: Politeness::Polite,
            speech: self.join(&speech)?,
            display: self.join(&display)?,
            node: report.path.last().map(|s| s.node),
            earcon: None,
            speak: true,
            error: false,
        })
    }

    fn node_with(
        &mut self,
        tree: &NavTree,
        node: NavNodeId,
        mv: Option<&Move>,
        verbosity: Verbosity,
    ) -> Result<Announcement, I18nError> {
        let series = series_of(tree, node);
        let kind = tree.node(node).map_or("dataset", |n| n.kind.name());
        let plan = Plan {
            verbosity,
            with_series: series.is_some() && series != self.last_series,
            with_hint: verbosity == Verbosity::Verbose && !self.visited.contains(kind),
        };
        let announcement = self.render(tree, node, mv, plan)?;
        self.last_series = series.or(self.last_series);
        self.visited.insert(kind);
        Ok(announcement)
    }

    /// Renders `node` twice, with spoken units and with symbols.
    fn render(
        &self,
        tree: &NavTree,
        node: NavNodeId,
        mv: Option<&Move>,
        plan: Plan,
    ) -> Result<Announcement, I18nError> {
        let spoken = match plan.verbosity {
            Verbosity::Terse => UnitStyle::Terse,
            Verbosity::Verbose => UnitStyle::Verbose,
        };
        let speech = self.compose(tree, node, mv, plan, spoken)?;
        let display = self.compose(tree, node, mv, plan, UnitStyle::Symbol)?;
        Ok(Announcement {
            class: Class::Navigation,
            politeness: Politeness::Polite,
            speech,
            display,
            node: Some(node),
            earcon: None,
            speak: true,
            error: false,
        })
    }

    fn compose(
        &self,
        tree: &NavTree,
        id: NavNodeId,
        mv: Option<&Move>,
        plan: Plan,
        units: UnitStyle,
    ) -> Result<String, I18nError> {
        let Some(node) = tree.node(id) else {
            return Ok(String::new());
        };
        let pieces = self.pieces(tree, id, node, mv, plan, units)?;
        let mut parts: Vec<String> = pieces.name.into_iter().collect();
        for part in self.settings.order(plan.verbosity) {
            match part {
                Part::Series => parts.extend(pieces.series.clone()),
                Part::X => parts.extend(pieces.x.clone()),
                Part::Value => parts.extend(pieces.value.clone()),
                Part::Position => parts.extend(pieces.position.clone()),
                Part::Level => parts.extend(pieces.level.clone()),
                Part::Tags => parts.extend(pieces.tags.iter().cloned()),
                Part::Provenance => parts.extend(pieces.provenance.clone()),
                Part::Hint => parts.extend(pieces.hint.clone()),
            }
        }
        self.join(&parts)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one arm per node kind, each a few lines"
    )]
    fn pieces(
        &self,
        tree: &NavTree,
        id: NavNodeId,
        node: &NavNode,
        mv: Option<&Move>,
        plan: Plan,
        units: UnitStyle,
    ) -> Result<Pieces, I18nError> {
        let verbose = plan.verbosity == Verbosity::Verbose;
        let mut pieces = Pieces::default();
        if plan.with_series
            && let Some(series) = series_of(tree, id).filter(|&s| s != id)
        {
            pieces.series = tree
                .node(series)
                .and_then(|n| n.label.clone())
                .map(|label| self.text(&label))
                .transpose()?;
        }
        if let Some(m) = mv {
            if let Some(segment) = m.new_segment {
                pieces.level = self.x_span(tree, segment, verbose)?;
            } else if m.level_changed && names_level(&node.kind, verbose) {
                pieces.level = Some(self.message(
                    "announce-level",
                    &Args::new().text("kind", node.kind.name()),
                )?);
            }
            if m.nearest {
                pieces
                    .tags
                    .push(self.message("announce-nearest", &Args::new())?);
            }
        }
        let (index, total) = position(tree, id);
        let position_id = if verbose {
            "announce-position-verbose"
        } else {
            "announce-position"
        };
        let position_part = self.message(
            position_id,
            &Args::new()
                .text("kind", node.kind.name())
                .number("index", count(index))
                .number("total", count(total)),
        )?;
        let hint = |key_id: &str, key: &str| -> Result<Option<String>, I18nError> {
            if plan.with_hint {
                Ok(Some(self.message(key_id, &Args::new().text("key", key))?))
            } else {
                Ok(None)
            }
        };
        let keys = &self.settings.keys;
        match &node.kind {
            NavKind::Point(point) => {
                pieces.x = self.x_label(tree, point.x.as_ref(), verbose)?;
                pieces.value = Some(self.point_value(tree, id, point.value, units)?);
                pieces.position = Some(position_part);
                pieces.tags.extend(self.insight_tags(tree, id)?);
                pieces.provenance = self.provenance(point.provenance, verbose)?;
            }
            NavKind::Segment(segment) => {
                pieces.x = self.x_span(tree, id, verbose)?;
                pieces.value = Some(self.points_and_range(
                    tree,
                    id,
                    segment.points,
                    segment.range,
                    units,
                    verbose,
                )?);
                pieces.position = Some(position_part);
                pieces.provenance = self.estimates(tree, id, verbose, false)?;
                pieces.hint = hint("announce-hint-points", &keys.explore)?;
            }
            NavKind::Series(series) => {
                pieces.name = node.label.as_deref().map(|l| self.text(l)).transpose()?;
                pieces.series = None;
                pieces.x = self.x_span(tree, id, verbose)?;
                pieces.value = Some(self.points_and_range(
                    tree,
                    id,
                    series.points,
                    series.range,
                    units,
                    verbose,
                )?);
                pieces.position = Some(position_part);
                pieces.provenance = self.estimates(tree, id, verbose, true)?;
                if self.excluded.contains(&id) {
                    pieces.tags.push(self.inclusion(id)?);
                }
                pieces.hint = hint("announce-hint-explore", &keys.explore)?;
            }
            NavKind::Dataset(dataset) => {
                pieces.name = dataset.title.as_deref().map(|t| self.text(t)).transpose()?;
                let series = self.message(
                    "announce-series-count",
                    &Args::new().number("count", f64::from(dataset.series)),
                )?;
                let points = self.message(
                    "announce-points",
                    &Args::new().number("count", count(dataset.points)),
                )?;
                pieces.value = Some(self.join(&[series, points])?);
                pieces.hint = hint("announce-hint-explore", &keys.explore)?;
            }
            NavKind::Axes => {
                pieces.name = Some(self.message("announce-axes", &Args::new())?);
            }
            NavKind::Axis(axis) => {
                let which = self.message(
                    "announce-axis",
                    &Args::new().text("axis", if axis.axis == AxisName::X { "x" } else { "y" }),
                )?;
                let label = node.label.as_deref().map(|l| self.text(l)).transpose()?;
                pieces.name = Some(
                    self.join(
                        &[Some(which), label]
                            .into_iter()
                            .flatten()
                            .collect::<Vec<_>>(),
                    )?,
                );
                pieces.value = match (axis.range, axis.axis) {
                    (Some(range), AxisName::Y) => {
                        let unit = axis.unit.as_deref().map(|text| UnitRef {
                            text,
                            ucum: axis.ucum.as_deref(),
                        });
                        Some(self.range(
                            self.quantity(range.min, unit, units)?,
                            self.quantity(range.max, unit, units)?,
                            false,
                        )?)
                    }
                    (Some(range), AxisName::X) => {
                        let from = self.x_label(tree, Some(&XValue::Number(range.min)), verbose)?;
                        let to = self.x_label(tree, Some(&XValue::Number(range.max)), verbose)?;
                        match (from, to) {
                            (Some(from), Some(to)) => Some(self.range(from, to, false)?),
                            _ => None,
                        }
                    }
                    _ => None,
                };
            }
            NavKind::Insights => {
                let insights: Vec<NavNodeId> = tree
                    .children(id)
                    .iter()
                    .flat_map(|&group| tree.children(group))
                    .copied()
                    .collect();
                // The place where one group ends says nothing about the others.
                pieces.name = Some(if tree.children(id).len() > 1 {
                    self.insight_total(tree, &insights)?
                } else {
                    self.insight_count(tree, &insights, verbose)?
                });
            }
            NavKind::InsightGroup(_) => {
                pieces.name = node.label.as_deref().map(|l| self.text(l)).transpose()?;
                pieces.value = Some(self.insight_count(tree, tree.children(id), verbose)?);
            }
            NavKind::Insight(insight) => {
                let word = self.message("announce-insight", &Args::new())?;
                let label = node
                    .label
                    .as_deref()
                    .map(|l| self.insight_label(insight.analyzer.as_str(), l))
                    .transpose()?;
                pieces.name = Some(
                    self.join(
                        &[Some(word), label]
                            .into_iter()
                            .flatten()
                            .collect::<Vec<_>>(),
                    )?,
                );
                if let Some(target) = insight.target
                    && let Some(NavKind::Point(point)) = tree.node(target).map(|n| &n.kind)
                {
                    // A period is a count of points, not a value in the series' unit. The rest
                    // that is not listed has a place and no value.
                    let rest = is_rest(node.label.as_deref());
                    pieces.value = (!rest).then_some(match insight.value {
                        Some(lag) if insight.analyzer.as_str() == "periodicity" => self.message(
                            "announce-insight-period",
                            &Args::new().number("count", lag),
                        )?,
                        value => self.point_value(tree, target, value.or(point.value), units)?,
                    });
                    pieces.x = self.x_label(tree, point.x.as_ref(), verbose)?;
                    // An insight on estimates says so (AGENTS rule 7, A11Y-23; #506 review):
                    // one row as the point itself does, several (a trend segment) as a
                    // segment does, over every point it covers.
                    let covered = insight_points(tree, target, insight.rows);
                    pieces.provenance = if rest {
                        None
                    } else if covered.len() > 1 {
                        self.estimates_among(tree, &covered, verbose, false)?
                    } else {
                        self.provenance(point.provenance, verbose)?
                    };
                }
                let rest = is_rest(node.label.as_deref());
                if rest && let Some(place) = insight.value.map(XValue::Number) {
                    pieces.x = self.x_label(tree, Some(&place), verbose)?;
                }
                pieces.position = (!rest).then_some(position_part);
                pieces.hint = hint("announce-hint-insight", &keys.activate)?;
            }
            NavKind::Filters => {
                pieces.name = Some(self.message("announce-filters", &Args::new())?);
            }
            NavKind::Filter(filter) => {
                pieces.name = node.label.as_deref().map(|l| self.text(l)).transpose()?;
                pieces.value = Some(self.inclusion(filter.series)?);
            }
            _ => {}
        }
        Ok(pieces)
    }

    /// How many insights there are, and up to where they are listed when the list ends before
    /// the data does (F-316).
    fn insight_count(
        &self,
        tree: &NavTree,
        insights: &[NavNodeId],
        verbose: bool,
    ) -> Result<String, I18nError> {
        let mut found = 0_u64;
        let mut rest = None;
        for node in insights.iter().filter_map(|&id| tree.node(id)) {
            match &node.kind {
                NavKind::Insight(insight) if is_rest(node.label.as_deref()) => {
                    rest = Some(insight.value);
                }
                _ => found += 1,
            }
        }
        // The place itself, and not a point near it, which a filter can take away.
        let to = match rest.flatten().map(XValue::Number) {
            Some(place) => self.x_label(tree, Some(&place), verbose)?,
            None => None,
        };
        let args = Args::new().number("count", count(found));
        match to {
            Some(to) => self.message("announce-insight-count-cut", &args.text("to", to)),
            None if rest.is_some() => self.message("announce-insight-count-part", &args),
            None => self.message("announce-insight-count", &args),
        }
    }

    /// How many insights there are in several groups, and whether that is all of them.
    fn insight_total(&self, tree: &NavTree, insights: &[NavNodeId]) -> Result<String, I18nError> {
        let rests = insights
            .iter()
            .filter(|&&id| is_rest_node(tree, id))
            .count();
        let args = Args::new().number("count", count((insights.len() - rests) as u64));
        self.message(
            if rests == 0 {
                "announce-insight-count"
            } else {
                "announce-insight-count-part"
            },
            &args,
        )
    }

    /// "included" or "excluded" for a series.
    fn inclusion(&self, series: NavNodeId) -> Result<String, I18nError> {
        let included = if self.excluded.contains(&series) {
            "no"
        } else {
            "yes"
        };
        self.message(
            "announce-filter-state",
            &Args::new().text("included", included),
        )
    }

    /// "Insight" tags for the insights whose point this is.
    fn insight_tags(&self, tree: &NavTree, id: NavNodeId) -> Result<Vec<String>, I18nError> {
        tree.iter()
            .filter_map(|(_, node)| match &node.kind {
                NavKind::Insight(insight) if insight.target == Some(id) => node
                    .label
                    .as_deref()
                    .map(|label| (insight.analyzer.as_str(), label)),
                _ => None,
            })
            .map(|(analyzer, label)| self.insight_label(analyzer, label))
            .collect()
    }

    /// An insight's label: the catalogue's `insight-<analyzer>-<label>` when it has one
    /// (CURVASONA's critical points, function.ftl), else the label as written, as data
    /// (F-191). The ID uses the analyzer and the label with spaces as hyphens.
    fn insight_label(&self, analyzer: &str, label: &str) -> Result<String, I18nError> {
        let id = format!(
            "insight-{}-{}",
            analyzer.replace(' ', "-"),
            label.replace(' ', "-")
        );
        if self.localizer.has_message(&id) {
            self.message(&id, &Args::new())
        } else {
            self.text(label)
        }
    }

    fn provenance(
        &self,
        provenance: Provenance,
        verbose: bool,
    ) -> Result<Option<String>, I18nError> {
        if provenance.class.states_plainly() {
            return Ok(None);
        }
        let class = class_key(provenance);
        if !verbose {
            return self
                .message(
                    "announce-provenance-terse",
                    &Args::new().text("class", class),
                )
                .map(Some);
        }
        let qualifier = self.message("announce-provenance", &Args::new().text("class", class))?;
        match provenance.confidence {
            Some(confidence) => self
                .message(
                    "announce-provenance-confidence",
                    &Args::new().text("qualifier", qualifier).number_with(
                        "confidence",
                        Number::with_options(f64::from(confidence.get()), NumberOptions::fixed(2)),
                    ),
                )
                .map(Some),
            None => Ok(Some(qualifier)),
        }
    }

    /// The estimates among the points under a series or segment (C02-T09, 03 §4 rule 3),
    /// so a group of estimates never sounds exact. Terse: "estimated" or "partly
    /// estimated". Verbose: "36 of 36 points estimated from a chart image, median confidence
    /// 0.82", and for a series (`stretch`) where it is least certain, relative to the series:
    /// "lowest confidence around March, median 0.41". `None` when every point is stated
    /// plainly.
    fn estimates(
        &self,
        tree: &NavTree,
        id: NavNodeId,
        verbose: bool,
        stretch: bool,
    ) -> Result<Option<String>, I18nError> {
        self.estimates_among(tree, &points_under(tree, id), verbose, stretch)
    }

    /// [`Self::estimates`] over any set of points, such as those an insight covers.
    fn estimates_among(
        &self,
        tree: &NavTree,
        points: &[&PointNode],
        verbose: bool,
        stretch: bool,
    ) -> Result<Option<String>, I18nError> {
        let estimated: Vec<&PointNode> = points
            .iter()
            .copied()
            .filter(|p| !p.provenance.class.states_plainly())
            .collect();
        if estimated.is_empty() {
            return Ok(None);
        }
        let share = if estimated.len() == points.len() {
            "all"
        } else {
            "some"
        };
        if !verbose {
            return self
                .message(
                    "announce-estimated-terse",
                    &Args::new().text("share", share),
                )
                .map(Some);
        }
        let first = class_key(estimated[0].provenance);
        let class = if estimated.iter().all(|p| class_key(p.provenance) == first) {
            first
        } else {
            "other"
        };
        let qualifier = self.message("announce-provenance", &Args::new().text("class", class))?;
        let mut text = self.message(
            "announce-estimated",
            &Args::new()
                .number("estimated", count(len64(estimated.len())))
                .number("total", count(len64(points.len())))
                .text("qualifier", qualifier),
        )?;
        let rated: Vec<(&PointNode, f32)> = estimated
            .iter()
            .filter_map(|p| p.provenance.confidence.map(|c| (*p, c.get())))
            .collect();
        let confidences: Vec<f32> = rated.iter().map(|(_, c)| *c).collect();
        let fixed = |c: f32| Number::with_options(f64::from(c), NumberOptions::fixed(2));
        if let Some(median) = sonarithm_core::provenance::median(&confidences) {
            text = self.message(
                "announce-estimated-confidence",
                &Args::new()
                    .text("mix", text)
                    .number_with("confidence", fixed(median)),
            )?;
        }
        if stretch
            && let Some(low) = sonarithm_core::lowest_confidence_stretch(&confidences)
            && let Some((point, _)) = rated.get(low.middle())
            && let Some(x) = self.x_label(tree, point.x.as_ref(), verbose)?
        {
            let lowest = self.message(
                "announce-lowest-confidence",
                &Args::new()
                    .text("x", x)
                    .number_with("confidence", fixed(low.median)),
            )?;
            text = self.join(&[text, lowest])?;
        }
        Ok(Some(text))
    }

    /// A point's value with its series unit, or "no value".
    fn point_value(
        &self,
        tree: &NavTree,
        point: NavNodeId,
        value: Option<f64>,
        units: UnitStyle,
    ) -> Result<String, I18nError> {
        let Some(value) = value else {
            return self.message("announce-missing", &Args::new());
        };
        let series = series_of(tree, point).and_then(|s| tree.node(s));
        let unit = series.and_then(|n| match &n.kind {
            NavKind::Series(s) => s.unit.as_deref().map(|text| UnitRef {
                text,
                ucum: s.ucum.as_deref(),
            }),
            _ => None,
        });
        self.quantity(value, unit, units)
    }

    fn quantity(
        &self,
        value: f64,
        unit: Option<UnitRef<'_>>,
        units: UnitStyle,
    ) -> Result<String, I18nError> {
        self.localizer.quantity(Number::new(value), unit, units)
    }

    /// "10 points. Range 3.1 to 28.7 degrees Celsius".
    fn points_and_range(
        &self,
        tree: &NavTree,
        id: NavNodeId,
        points: u64,
        range: Option<sonarithm_core::nav::ValueRange>,
        units: UnitStyle,
        verbose: bool,
    ) -> Result<String, I18nError> {
        let count_part = self.message(
            "announce-points",
            &Args::new().number("count", count(points)),
        )?;
        let Some(range) = range else {
            return Ok(count_part);
        };
        let from = self.point_value(
            tree,
            first_point(tree, id).unwrap_or(id),
            Some(range.min),
            units,
        )?;
        let to = self.point_value(
            tree,
            first_point(tree, id).unwrap_or(id),
            Some(range.max),
            units,
        )?;
        let range_part = self.range(from, to, verbose)?;
        self.join(&[count_part, range_part])
    }

    fn range(&self, from: String, to: String, verbose: bool) -> Result<String, I18nError> {
        let id = if verbose {
            "announce-range-verbose"
        } else {
            "announce-range"
        };
        self.message(id, &Args::new().text("from", from).text("to", to))
    }

    /// The x extent of a node as "from to to", or one label when it is a single position.
    fn x_span(
        &self,
        tree: &NavTree,
        id: NavNodeId,
        verbose: bool,
    ) -> Result<Option<String>, I18nError> {
        let points = match tree.node(id).map(|n| &n.kind) {
            Some(NavKind::Series(_)) => tree.points(id),
            _ => tree.children(id).to_vec(),
        };
        let x_of = |n: Option<&NavNodeId>| -> Option<XValue> {
            match tree.node(*n?).map(|node| &node.kind) {
                Some(NavKind::Point(p)) => p.x.clone(),
                _ => None,
            }
        };
        let (Some(first), Some(last)) = (x_of(points.first()), x_of(points.last())) else {
            return Ok(None);
        };
        let from = self.x_label(tree, Some(&first), verbose)?;
        if first == last {
            return Ok(from);
        }
        let to = self.x_label(tree, Some(&last), verbose)?;
        match (from, to) {
            (Some(from), Some(to)) => self.range(from, to, false).map(Some),
            _ => Ok(None),
        }
    }

    /// An x value formatted for its axis type.
    fn x_label(
        &self,
        tree: &NavTree,
        x: Option<&XValue>,
        verbose: bool,
    ) -> Result<Option<String>, I18nError> {
        let Some(x) = x else {
            return Ok(None);
        };
        let number = match x {
            XValue::Category(label) => return self.text(label).map(Some),
            XValue::Number(n) => *n,
        };
        let length = if verbose {
            DateLength::Long
        } else {
            DateLength::Medium
        };
        let pattern = if verbose {
            DatePattern::YearMonthDay
        } else {
            DatePattern::MonthDay
        };
        let text = match x_type(tree) {
            XType::Year => self.localizer.number(Number::with_options(
                number,
                NumberOptions::default().without_grouping(),
            ))?,
            XType::Date => self.date(days_floor(number), pattern, length)?,
            XType::Timestamp => {
                let days = (number / 86_400.0).floor();
                let date = self.date(days_floor(days), pattern, length)?;
                let seconds = number - days * 86_400.0;
                let field = |v: f64| {
                    Number::with_options(
                        v,
                        NumberOptions {
                            min_integer: Some(2),
                            max_fraction: Some(0),
                            ..NumberOptions::default()
                        },
                    )
                };
                let time = self.message(
                    "announce-time",
                    &Args::new()
                        .number_with("hours", field((seconds / 3600.0).floor()))
                        .number_with("minutes", field(((seconds % 3600.0) / 60.0).floor()))
                        .number_with("seconds", field((seconds % 60.0).floor())),
                )?;
                self.message(
                    "announce-date-time",
                    &Args::new().text("date", date).text("time", time),
                )?
            }
            _ => self.localizer.number(Number::new(number))?,
        };
        Ok(Some(text))
    }

    fn date(
        &self,
        days: i64,
        pattern: DatePattern,
        length: DateLength,
    ) -> Result<String, I18nError> {
        self.localizer.day(days, pattern, length)
    }

    /// Where a point or a segment is, when x is a date or an instant: the text "where am I"
    /// says, for views that show the cursor's place. `None` for other nodes and other x
    /// values, whose own text needs no calendar.
    ///
    /// # Errors
    ///
    /// As [`Composer::outcome`].
    pub fn calendar_place(
        &self,
        tree: &NavTree,
        id: NavNodeId,
    ) -> Result<Option<String>, I18nError> {
        if !matches!(x_type(tree), XType::Date | XType::Timestamp) {
            return Ok(None);
        }
        match tree.node(id).map(|node| &node.kind) {
            Some(NavKind::Point(point)) => self.x_label(tree, point.x.as_ref(), true),
            Some(NavKind::Segment(_)) => self.x_span(tree, id, true),
            _ => Ok(None),
        }
    }

    /// The name of a node for "where am I": its label, or the dataset title.
    fn name_of(
        &self,
        tree: &NavTree,
        id: NavNodeId,
        node: &NavNode,
        units: UnitStyle,
    ) -> Result<Option<String>, I18nError> {
        match &node.kind {
            NavKind::Dataset(d) => d.title.as_deref().map(|t| self.text(t)).transpose(),
            NavKind::Point(p) => self.x_label(tree, p.x.as_ref(), true),
            NavKind::Segment(_) => self.x_span(tree, id, true),
            _ => {
                let _ = units;
                node.label.as_deref().map(|l| self.text(l)).transpose()
            }
        }
    }

    fn earcon_text(&self, text: String, at: NavNodeId, earcon: EarconId) -> Announcement {
        Announcement {
            class: Class::EarconText,
            politeness: Politeness::Polite,
            display: text.clone(),
            speech: text,
            node: Some(at),
            earcon: Some(earcon),
            // keyboard §9.1: spoken in verbose; in terse the earcon alone plays and the text
            // goes to the log.
            speak: self.settings.verbosity == Verbosity::Verbose,
            error: false,
        }
    }

    fn text(&self, text: &str) -> Result<String, I18nError> {
        self.message("announce-text", &Args::new().text("text", text))
    }

    fn message(&self, id: &str, args: &Args) -> Result<String, I18nError> {
        self.localizer.format(id, args)
    }

    /// Joins parts right to left, so the result is one message.
    fn join(&self, parts: &[String]) -> Result<String, I18nError> {
        let Some((last, rest)) = parts.split_last() else {
            return Ok(String::new());
        };
        rest.iter().rev().try_fold(last.clone(), |tail, head| {
            self.message(
                "announce-join",
                &Args::new().text("first", head.as_str()).text("rest", tail),
            )
        })
    }
}

/// Whether an insight's label says that the rest of the data was not listed or not searched.
fn is_rest(label: Option<&str>) -> bool {
    label.is_some_and(is_rest_label)
}

/// Whether `id` is the insight that stands for the rest of the data.
fn is_rest_node(tree: &NavTree, id: NavNodeId) -> bool {
    tree.node(id).is_some_and(|node| {
        matches!(node.kind, NavKind::Insight(_)) && is_rest(node.label.as_deref())
    })
}

/// Whether a level change names the new level. The names of axes, insights and the filter
/// group already say it, and at verbose so does the position ("Point 3 of 20").
fn names_level(kind: &NavKind, verbose: bool) -> bool {
    match kind {
        NavKind::Dataset(_) | NavKind::InsightGroup(_) | NavKind::Filter(_) => true,
        NavKind::Series(_) | NavKind::Segment(_) | NavKind::Point(_) => !verbose,
        _ => false,
    }
}

/// The points an insight covers: those of its target's series whose rows are in its range
/// (the series plays them in its own order, so the range is in table order, RFC-0009 §1).
fn insight_points(tree: &NavTree, target: NavNodeId, rows: RowRange) -> Vec<&PointNode> {
    // One row is the target's own; the series need not be searched for it.
    if rows.end.saturating_sub(rows.start) == 1
        && let Some(NavKind::Point(point)) = tree.node(target).map(|n| &n.kind)
    {
        return vec![point];
    }
    let mut series = Some(target);
    while let Some(id) = series {
        if matches!(tree.node(id).map(|n| &n.kind), Some(NavKind::Series(_))) {
            break;
        }
        series = tree.parent(id);
    }
    let Some(series) = series else {
        return Vec::new();
    };
    // The range's ends are the insight's first and last rows. In the series' play order, the
    // insight covers the points from one to the other, not every row between them in table
    // order: a filtered or out-of-order series plays other rows in that span (cross-lane
    // review of local/integration).
    let points = points_under(tree, series);
    let at = |row: u64| {
        points.iter().position(|p| {
            p.row.table == rows.table && p.row.generation == rows.generation && p.row.row == row
        })
    };
    let last_row = rows.end.saturating_sub(1);
    match (at(rows.start), at(last_row)) {
        (Some(a), Some(b)) => points
            .get(a.min(b)..=a.max(b))
            .map(<[_]>::to_vec)
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The series containing `node`.
/// The points under `node`, in tree order (a series' segments' points in turn).
fn points_under(tree: &NavTree, node: NavNodeId) -> Vec<&PointNode> {
    let mut out = Vec::new();
    let mut stack = vec![node];
    while let Some(id) = stack.pop() {
        match tree.node(id).map(|n| &n.kind) {
            Some(NavKind::Point(point)) => out.push(point),
            Some(_) => stack.extend(tree.children(id).iter().rev().copied()),
            None => {}
        }
    }
    out
}

fn len64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

fn series_of(tree: &NavTree, node: NavNodeId) -> Option<NavNodeId> {
    let mut current = Some(node);
    while let Some(id) = current {
        if matches!(tree.node(id).map(|n| &n.kind), Some(NavKind::Series(_))) {
            return Some(id);
        }
        current = tree.parent(id);
    }
    None
}

fn first_point(tree: &NavTree, node: NavNodeId) -> Option<NavNodeId> {
    series_of(tree, node).and_then(|s| tree.points(s).first().copied())
}

/// The position of a node among its peers, from 1: series among series, points among the
/// series' points, other nodes among their siblings.
fn position(tree: &NavTree, id: NavNodeId) -> (u64, u64) {
    let peers: Vec<NavNodeId> = match tree.node(id).map(|n| &n.kind) {
        Some(NavKind::Series(_)) => tree.series().collect(),
        Some(NavKind::Point(_)) => series_of(tree, id)
            .map(|s| tree.points(s))
            .unwrap_or_default(),
        _ => tree
            .parent(id)
            .map(|p| tree.children(p).to_vec())
            .unwrap_or_default()
            .into_iter()
            // The rest that is not listed is no insight, so it is not counted.
            .filter(|&peer| !is_rest_node(tree, peer))
            .collect(),
    };
    let index = peers.iter().position(|&p| p == id).unwrap_or(0);
    (index as u64 + 1, (peers.len() as u64).max(1))
}

/// The x type of the tree's x axis.
fn x_type(tree: &NavTree) -> XType {
    tree.landmark("axes")
        .and_then(|axes| {
            tree.children(axes)
                .iter()
                .find_map(|&id| match tree.node(id).map(|n| &n.kind) {
                    Some(NavKind::Axis(axis)) if axis.axis == AxisName::X => Some(axis.values),
                    _ => None,
                })
        })
        .unwrap_or(XType::Number)
}

/// How many of a mode's tied values are named; the rest are counted (C05-T06 review: a big
/// discrete field can tie hundreds of values).
const MODE_TIES_SPOKEN: usize = 3;

#[expect(
    clippy::cast_precision_loss,
    reason = "counts and positions stay far below 2^53"
)]
fn count(n: u64) -> f64 {
    n as f64
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "day numbers of real dates fit in i64; NaN becomes 0"
)]
fn days_floor(days: f64) -> i64 {
    days.floor() as i64
}

fn edge_key(edge: Edge) -> &'static str {
    match edge {
        Edge::First => "first",
        Edge::Last => "last",
        Edge::Top => "top",
        Edge::Bottom => "bottom",
    }
}

fn reason_key(reason: Invalid) -> &'static str {
    match reason {
        Invalid::OneSeries => "one-series",
        Invalid::NotInSeries => "not-in-series",
        Invalid::NoValues => "no-values",
        Invalid::NoInsights => "no-insights",
        Invalid::NotFound => "not-found",
        Invalid::NoLandmark => "no-landmark",
        _ => "other",
    }
}

fn class_key(provenance: Provenance) -> &'static str {
    use sonarithm_core::provenance::ProvenanceClass as C;
    match provenance.class {
        C::Derived => "derived",
        C::Synthetic => "synthetic",
        C::CvEstimate => "cv_estimate",
        C::MlEstimate => "ml_estimate",
        C::CloudEstimate => "cloud_estimate",
        _ => "other",
    }
}
