// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The rule-based mapping suggester (C05-T09, FR-132; 10 §4): what the design rules propose
//! for a dataset and a spec, each suggestion with the rules it rests on. No model takes part,
//! and nothing changes by itself: a suggestion is a JSON Patch (RFC 6902) that a host applies
//! when a person says so, as one undoable edit.
//!
//! It lives in NUMISONA, although C05 is ECHOMETRIC's phase: the rules it applies are
//! NUMISONA's, and so are the concept table with its listener counts, the listener's polarity
//! profile and the timbres. Engines never depend on each other (AGENTS rule 4), so anywhere
//! else the concept table would have to be copied first.
//!
//! | Suggestion | When | Rules |
//! |---|---|---|
//! | [`Kind::PlayAsPitch`] | a field with numbers that no track plays | SDR-07, SDR-09, and the concept's rule for the direction |
//! | [`Kind::ChooseDirection`] | a pitch field whose concept listeners disagree on, with `polarity: auto` | SDR-14 and the concept's rule |
//! | [`Kind::SplitCategories`] | one track that mixes 2 to 4 categories | SDR-25, SDR-26 |
//! | [`Kind::RepeatAsDuration`] | a tone for each category (bars), with no second channel | A11Y-13 |
//!
//! **What it leaves out.** What the defaults do anyway (the x field along time, the pitch
//! range, a clear concept's direction) is no suggestion. Identifiers, row numbers used as the
//! x axis, dates, years, weights and error bounds are not offered as pitch: the data layer
//! gives them another type or role (03 §3.1, §3.4), or the spec does. No other guess is made:
//! fields come in the table's order, and none is called better than another.
//!
//! **A patch is safe to apply late.** It starts by testing the part of the spec that it
//! changes, so a spec that changed there in the meantime refuses it.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Value, json};
use sonarithm_core::diagnostic::Diagnostics;
use sonarithm_core::ids::RuleId;
use sonarithm_core::query::Measure;
use sonarithm_data::slots::{self, FieldKind};
use sonarithm_data::{DataBundle, FieldType, Role, Table, view};
use sonarithm_i18n::{Args, I18nError, Localizer, Number};
use sonarithm_spec::data::{FieldType as SpecType, Role as SpecRole};
use sonarithm_spec::track::{Domain, DomainKeyword, Polarity as SpecPolarity, ScaleType};
use sonarithm_spec::{Mark, Spec, TrackSpec};

use crate::encode::{DEFAULT_INSTRUMENT, TIMBRE_PALETTE};
use crate::polarity::{ConceptTable, ConceptTableError, Polarity, PolarityProfile, Votes};

/// The most series suggested to play at once: SDR-26's "at most 3-4" (INFER), so whatever
/// adds a further series is experimental.
pub const MAX_SERIES: usize = 4;

/// The outermost stereo positions of split categories (INFER): those of the gallery's
/// three-region example (DS-003).
pub const SPLIT_PAN: f64 = 0.6;

/// What the listener hears as the direction of a field, and why.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Direction {
    /// The field's concept, if it has one.
    pub concept: Option<String>,
    /// The direction the default takes; `None` when listeners disagree on the concept, so
    /// the suggestion has an option for each.
    pub polarity: Option<Polarity>,
    /// Listeners who heard higher values as higher, lower, or neither, where a study
    /// counted them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub votes: Option<ListenerCounts>,
    /// The rules that give the direction, or that leave it open.
    pub rules: Vec<RuleId>,
}

/// How many listeners of a study heard which direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ListenerCounts {
    /// Higher values sounded higher.
    pub positive: u32,
    /// Neither.
    pub none: u32,
    /// Higher values sounded lower.
    pub negative: u32,
}

impl From<Votes> for ListenerCounts {
    fn from(votes: Votes) -> Self {
        Self {
            positive: votes.positive,
            none: votes.none,
            negative: votes.negative,
        }
    }
}

/// What is suggested, with the facts it rests on. `label` is what a person calls the field.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Kind {
    /// Play a field with numbers as the pitch of a new track.
    PlayAsPitch {
        /// The field.
        field: String,
        /// Its label.
        label: String,
        /// The label of the field along time, when there is one.
        x: Option<String>,
        /// Its direction.
        direction: Direction,
        /// Whether it is a further series beside the tracks there are.
        further: bool,
    },
    /// Say which way a track's pitch goes.
    ChooseDirection {
        /// The track.
        track: String,
        /// Its pitch field.
        field: String,
        /// The field's label.
        label: String,
        /// Its direction.
        direction: Direction,
    },
    /// Give each category of a field a track of its own.
    SplitCategories {
        /// The track that mixes them.
        track: String,
        /// The field with the categories.
        field: String,
        /// Its label.
        label: String,
        /// The categories, in order of appearance.
        categories: Vec<String>,
    },
    /// Repeat a track's pitch field as the length of its tones.
    RepeatAsDuration {
        /// The track.
        track: String,
        /// Its pitch field.
        field: String,
        /// The field's label.
        label: String,
    },
}

/// One way to follow a suggestion.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Choice {
    /// The direction it takes, when the suggestion asks for one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub polarity: Option<Polarity>,
    /// The change, as a JSON Patch (RFC 6902) on the spec the suggestion was made for.
    pub patch: Value,
}

/// A suggestion. It always cites a rule.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Suggestion {
    /// What is suggested.
    #[serde(flatten)]
    pub what: Kind,
    /// The design rules it rests on, never empty.
    pub rules: Vec<RuleId>,
    /// Whether one of them is an inference (`INFER`).
    pub experimental: bool,
    /// The ways to follow it: one, or one for each direction where the rules do not decide.
    pub options: Vec<Choice>,
}

/// The suggestions for a spec, in a fixed order: directions, categories, tone lengths, then
/// fields in the table's order. The order says nothing about importance.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Suggestions {
    /// The suggestions.
    pub list: Vec<Suggestion>,
    /// How many more fields with numbers no track plays, left out because more than
    /// [`MAX_SERIES`] series would play at once.
    pub left_out: usize,
}

/// A suggestion in words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Words {
    /// What it would do, such as "Play Rainfall as pitch".
    pub title: String,
    /// Why, one sentence each, with the rule IDs.
    pub reasons: Vec<String>,
    /// What each of [`Suggestion::options`] does; the title when there is only one.
    pub options: Vec<String>,
}

impl Suggestion {
    fn new(what: Kind, rules: Vec<RuleId>, options: Vec<Choice>) -> Self {
        // SDR-26 is the one rule here that is an inference.
        let experimental = rules.iter().any(|rule| rule.as_str() == "SDR-26");
        Self {
            what,
            rules,
            experimental,
            options,
        }
    }

    /// The suggestion in words, from the message catalogue (`suggest.ftl`).
    ///
    /// # Errors
    ///
    /// The catalogue's error, which a complete catalogue never gives.
    pub fn words(&self, localizer: &Localizer) -> Result<Words, I18nError> {
        let field = match &self.what {
            Kind::PlayAsPitch { label, .. }
            | Kind::ChooseDirection { label, .. }
            | Kind::SplitCategories { label, .. }
            | Kind::RepeatAsDuration { label, .. } => label.as_str(),
        };
        let base = || Args::new().text("field", field);
        let say = |id: &str, args: &Args| localizer.format(id, args);
        let mut reasons = Vec::new();
        let title = match &self.what {
            Kind::PlayAsPitch {
                x,
                direction,
                further,
                ..
            } => {
                reasons.push(say("suggest-play-reason", &base())?);
                if let Some(x) = x {
                    reasons.push(say(
                        "suggest-play-along",
                        &Args::new().text("x", x.as_str()),
                    )?);
                }
                match direction.polarity {
                    Some(polarity) => reasons.push(say(
                        "suggest-play-direction",
                        &Args::new()
                            .text("polarity", polarity.name())
                            .text("rules", cited(&direction.rules)),
                    )?),
                    None => reasons.extend(disagreement(direction, &base(), localizer)?),
                }
                if *further {
                    reasons.push(say("suggest-play-further", &Args::new())?);
                }
                say("suggest-play-title", &base())?
            }
            Kind::ChooseDirection { direction, .. } => {
                reasons.extend(disagreement(direction, &base(), localizer)?);
                say("suggest-direction-title", &base())?
            }
            Kind::SplitCategories { categories, .. } => {
                #[expect(clippy::cast_precision_loss, reason = "at most MAX_SERIES categories")]
                let count = Number::new(categories.len() as f64);
                reasons.push(say(
                    "suggest-split-reason",
                    &base().number_with("count", count),
                )?);
                reasons.push(say("suggest-split-carriers", &Args::new())?);
                reasons.push(say("suggest-split-scale", &Args::new())?);
                say("suggest-split-title", &base())?
            }
            Kind::RepeatAsDuration { .. } => {
                reasons.push(say("suggest-duration-reason", &base())?);
                say("suggest-duration-title", &base())?
            }
        };
        if self.experimental {
            reasons.push(say("suggest-experimental", &Args::new())?);
        }
        let options = self
            .options
            .iter()
            .map(|option| match option.polarity {
                Some(polarity) => say(
                    "suggest-option",
                    &Args::new().text("polarity", polarity.name()),
                ),
                None => Ok(title.clone()),
            })
            .collect::<Result<_, _>>()?;
        Ok(Words {
            title,
            reasons,
            options,
        })
    }
}

/// `first` and `more` as rules, each once, in this order.
fn unique(first: &str, more: &[&str]) -> Vec<RuleId> {
    let mut rules: Vec<RuleId> = Vec::new();
    for id in std::iter::once(&first).chain(more) {
        let rule = RuleId::new((*id).to_owned());
        if !rules.contains(&rule) {
            rules.push(rule);
        }
    }
    rules
}

/// Rule IDs as a sentence cites them: "SDR-14, SDR-11".
fn cited(rules: &[RuleId]) -> String {
    let ids: Vec<&str> = rules.iter().map(RuleId::as_str).collect();
    ids.join(", ")
}

/// Why a direction is the listener's to choose, with the study's counts.
fn disagreement(
    direction: &Direction,
    base: &Args,
    localizer: &Localizer,
) -> Result<Vec<String>, I18nError> {
    let concept = direction.concept.as_deref().unwrap_or_default();
    let args = base
        .clone()
        .text("concept", concept)
        .text("rules", cited(&direction.rules));
    let counts = match direction.votes {
        Some(votes) => localizer.format(
            "suggest-direction-votes",
            &Args::new()
                .number("votesUp", f64::from(votes.positive))
                .number("votesDown", f64::from(votes.negative))
                .number("votesNone", f64::from(votes.none)),
        )?,
        None => localizer.format("suggest-direction-unstudied", &Args::new())?,
    };
    Ok(vec![
        localizer.format("suggest-direction-reason", &args)?,
        counts,
    ])
}

impl Suggestions {
    /// What to say about the list as a whole: that its order means nothing, and how many
    /// fields it leaves out.
    ///
    /// # Errors
    ///
    /// As [`Suggestion::words`].
    pub fn notes(&self, localizer: &Localizer) -> Result<Vec<String>, I18nError> {
        let mut notes = Vec::new();
        let fields = self
            .list
            .iter()
            .filter(|s| matches!(s.what, Kind::PlayAsPitch { .. }))
            .count();
        if fields > 1 || (fields > 0 && self.left_out > 0) {
            notes.push(localizer.format("suggest-order", &Args::new())?);
        }
        if self.left_out > 0 {
            #[expect(clippy::cast_precision_loss, reason = "column counts are small")]
            let args = Args::new()
                .number("count", self.left_out as f64)
                .number("limit", MAX_SERIES as f64);
            notes.push(localizer.format("suggest-left-out", &args)?);
        }
        Ok(notes)
    }
}

/// The suggestions for `spec`, as written, over `data` (its source, with the spec's
/// `transform` applied) for a listener with `profile`. `spec` may still lack tracks.
///
/// A spec with a `template` gets none: its design is the template's.
///
/// # Errors
///
/// [`SuggestError`] when `spec` is not a spec.
pub fn suggest(
    spec: &Value,
    data: &DataBundle,
    profile: &PolarityProfile,
) -> Result<Suggestions, SuggestError> {
    let parsed = sonarithm_spec::parse::parse_value(spec.clone()).map_err(SuggestError::Spec)?;
    let concepts = ConceptTable::builtin()?;
    let (Some(table), None) = (data.primary(), &parsed.template) else {
        return Ok(Suggestions::default());
    };
    let look = Look {
        written: spec,
        spec: &parsed,
        table,
        concepts,
        profile,
    };
    let mut out = Suggestions::default();
    for (index, track) in parsed.tracks.iter().enumerate() {
        out.list.extend(look.direction_of(index, track));
    }
    out.list.extend(look.split());
    for (index, track) in parsed.tracks.iter().enumerate() {
        out.list.extend(look.duration_of(index, track));
    }
    let unplayed = look.unplayed();
    let room = MAX_SERIES.saturating_sub(parsed.tracks.len());
    out.left_out = unplayed.len().saturating_sub(room);
    let further = !parsed.tracks.is_empty();
    for field in unplayed.into_iter().take(room) {
        out.list.push(look.play(&field, further));
    }
    Ok(out)
}

/// Why there can be no suggestions.
#[derive(Clone, Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SuggestError {
    /// The value is not a spec.
    #[error("the spec cannot be read")]
    Spec(Diagnostics),
    /// The built-in concept table is broken, which its tests rule out.
    #[error(transparent)]
    Concepts(#[from] ConceptTableError),
}

/// What a suggestion is made from.
struct Look<'a> {
    written: &'a Value,
    spec: &'a Spec,
    table: &'a Table,
    concepts: &'a ConceptTable,
    profile: &'a PolarityProfile,
}

impl Look<'_> {
    fn fields(&self) -> impl Iterator<Item = String> {
        self.table
            .schema()
            .fields()
            .iter()
            .map(|field| field.name().clone())
            .filter(|name| !name.starts_with("__snr_"))
            .collect::<Vec<_>>()
            .into_iter()
    }

    /// The field's type: the spec's, else the data's own (03 §3.1).
    fn ftype(&self, field: &str) -> Option<FieldType> {
        let declared = self.spec.data.fields.get(field).and_then(|f| f.field_type);
        match declared {
            Some(SpecType::Quantitative) => Some(FieldType::Quantitative),
            Some(SpecType::Temporal) => Some(FieldType::Temporal),
            Some(SpecType::Ordinal) => Some(FieldType::Ordinal),
            Some(SpecType::Nominal) => Some(FieldType::Nominal),
            _ => self.table.field_meta(field).ok().and_then(|m| m.ftype),
        }
    }

    /// The field's role: the spec's, else the data's own (03 §3.4).
    fn role(&self, field: &str) -> Option<Role> {
        let declared = self.spec.data.fields.get(field).and_then(|f| f.role);
        match declared {
            Some(SpecRole::X) => Some(Role::X),
            Some(SpecRole::Y) => Some(Role::Y),
            Some(SpecRole::Series) => Some(Role::Series),
            Some(SpecRole::Category) => Some(Role::Category),
            Some(SpecRole::Label) => Some(Role::Label),
            Some(SpecRole::Id) => Some(Role::Id),
            Some(SpecRole::Time) => Some(Role::Time),
            Some(SpecRole::Weight) => Some(Role::Weight),
            Some(SpecRole::Lower) => Some(Role::Lower),
            Some(SpecRole::Upper) => Some(Role::Upper),
            _ => self.table.field_meta(field).ok().and_then(|m| m.role),
        }
    }

    /// What a person calls the field.
    fn label(&self, field: &str) -> String {
        let declared = self.spec.data.fields.get(field);
        declared
            .and_then(|f| f.label.clone())
            .or_else(|| self.table.field_meta(field).ok().and_then(|m| m.label))
            .unwrap_or_else(|| field.to_owned())
    }

    /// The field along time: the substrate's, else the one with the role x.
    fn time(&self) -> Option<String> {
        let time = self.spec.substrate.as_ref().and_then(|s| s.time.as_ref());
        time.and_then(|t| t.field.clone())
            .or_else(|| self.fields().find(|f| self.role(f) == Some(Role::X)))
    }

    /// Whether the field holds measured values: numbers that are not a date or a year, an
    /// axis, an identifier, a weight or an error bound.
    fn is_measured(&self, field: &str) -> bool {
        let numbers = match self.ftype(field) {
            Some(FieldType::Quantitative) => true,
            Some(_) => false,
            None => {
                slots::field_kind(self.table, field) == Some(FieldKind::Number)
                    && view::value_kind(self.table, field, None)
                        .is_some_and(|kind| kind.measure == Measure::Amount)
            }
        };
        numbers
            && matches!(self.role(field), None | Some(Role::Y))
            && self.time().as_deref() != Some(field)
    }

    /// The smallest and the largest number of a field.
    fn extent(&self, field: &str) -> Option<[f64; 2]> {
        let numbers = view::field_numbers(self.table, field)?;
        let known = || numbers.iter().flatten().copied();
        Some([known().reduce(f64::min)?, known().reduce(f64::max)?])
    }

    /// The fields with measured values that no track maps, in the table's order. A field
    /// whose values are all the same has nothing to hear.
    fn unplayed(&self) -> Vec<String> {
        let mut played: BTreeSet<String> = self
            .spec
            .tracks
            .iter()
            .flat_map(|track| track.channels.present())
            .filter_map(|(_, channel)| channel.field.clone())
            .collect();
        if self.spec.tracks.iter().any(|t| t.mark == Mark::Audify) {
            played.extend(sonarithm_data::default_series(
                self.table,
                self.time().as_deref(),
            ));
        }
        self.fields()
            .filter(|field| !played.contains(field) && self.is_measured(field))
            .filter(|field| self.extent(field).is_some_and(|[low, high]| high > low))
            .collect()
    }

    /// The direction `polarity: auto` gives the field, with the rules behind it.
    fn direction(&self, field: &str) -> Direction {
        let concept = self
            .spec
            .data
            .fields
            .get(field)
            .and_then(|f| f.concept.clone())
            .or_else(|| {
                let meta = self.table.field_meta(field).ok()?;
                meta.concept.map(|concept| concept.to_string())
            });
        let row = concept.as_deref().and_then(|c| self.concepts.get(c));
        let profile = concept.as_ref().and_then(|c| self.profile.concepts.get(c));
        let flipped = self.profile.flipped_fields.contains(field);
        let (polarity, votes, rules) = match (profile, row) {
            // The listener's own choice comes first (SDR-15).
            (Some(&polarity), _) => (Some(polarity), None, vec!["SDR-15".to_owned()]),
            (None, Some(row)) if row.flagged && !flipped => {
                // The row may name SDR-14 itself; a rule is cited once.
                let own = row.rules.iter().filter(|rule| *rule != "SDR-14").cloned();
                let rules = std::iter::once("SDR-14".to_owned()).chain(own).collect();
                (None, row.votes, rules)
            }
            (None, Some(row)) => (Some(row.default_polarity()), None, row.rules.clone()),
            (None, None) => (Some(Polarity::Positive), None, vec!["SDR-12".to_owned()]),
        };
        let polarity = polarity.map(|p| if flipped { p.flipped() } else { p });
        // A direction nobody expects of a concept is not said to be the concept's.
        let concept = concept.filter(|_| row.is_some());
        Direction {
            concept,
            polarity,
            votes: votes.map(ListenerCounts::from),
            rules: rules.into_iter().map(RuleId::new).collect(),
        }
    }

    /// SDR-07, SDR-09: a field that no track plays, as the pitch of a new track.
    fn play(&self, field: &str, further: bool) -> Suggestion {
        let direction = self.direction(field);
        let mut rules = vec!["SDR-09"];
        rules.extend(direction.rules.iter().map(RuleId::as_str));
        let id = self.free_id(&sonarithm_spec::track_id(field));
        let option = |polarity: Option<Polarity>| {
            let mut channel = json!({ "field": field });
            if let Some(polarity) = polarity {
                channel["polarity"] = json!(polarity.name());
            }
            let track = json!({ "id": id, "mark": "tone", "channels": { "pitch": channel } });
            let patch = if self.written.get("tracks").is_some() {
                self.patch(&["tracks"], "add", "/tracks/-", &track)
            } else {
                self.patch(&[], "add", "/tracks", &json!([track]))
            };
            Choice { polarity, patch }
        };
        let options = match direction.polarity {
            Some(_) => vec![option(None)],
            None => BOTH.map(|polarity| option(Some(polarity))).to_vec(),
        };
        if further {
            rules.push("SDR-26");
        }
        let x = self.time().map(|x| self.label(&x));
        if x.is_some() {
            rules.push("A11Y-13");
        }
        let rules = unique("SDR-07", &rules);
        Suggestion::new(
            Kind::PlayAsPitch {
                field: field.to_owned(),
                label: self.label(field),
                x,
                direction,
                further,
            },
            rules,
            options,
        )
    }

    /// `id`, or `id-2`, `id-3`, … when a track has it.
    fn free_id(&self, id: &str) -> String {
        let taken = |id: &str| self.spec.tracks.iter().any(|t| t.id == id);
        if !taken(id) {
            return id.to_owned();
        }
        // One name more than there are tracks, so one is free.
        (2..=self.spec.tracks.len() + 1)
            .map(|k| format!("{id}-{k}"))
            .find(|id| !taken(id))
            .unwrap_or_else(|| id.to_owned())
    }

    /// SDR-14: the direction of a pitch field whose concept listeners disagree on.
    fn direction_of(&self, index: usize, track: &TrackSpec) -> Option<Suggestion> {
        let pitch = track.channels.pitch.as_ref()?;
        let field = pitch.field.as_deref()?;
        if !matches!(pitch.polarity, None | Some(SpecPolarity::Auto)) {
            return None;
        }
        let direction = self.direction(field);
        if direction.polarity.is_some() {
            return None;
        }
        let at = index.to_string();
        let options = BOTH
            .map(|polarity| Choice {
                polarity: Some(polarity),
                patch: self.patch(
                    &["tracks", &at, "channels", "pitch"],
                    "add",
                    &format!("/tracks/{index}/channels/pitch/polarity"),
                    &json!(polarity.name()),
                ),
            })
            .to_vec();
        // SDR-14 and the concept's own rules.
        let rules = direction.rules.clone();
        Some(Suggestion::new(
            Kind::ChooseDirection {
                track: track.id.clone(),
                field: field.to_owned(),
                label: self.label(field),
                direction,
            },
            rules,
            options,
        ))
    }

    /// SDR-25, SDR-26, A11Y-14: one track that mixes the categories of a field along time
    /// becomes one track each. Timbre alone would leave out whoever cannot tell the timbres
    /// apart, so each category is a series of its own, with its own place.
    fn split(&self) -> Option<Suggestion> {
        let [track] = self.spec.tracks.as_slice() else {
            return None;
        };
        let pitch = track.channels.pitch.as_ref()?;
        let value = pitch.field.as_deref()?;
        let plain = matches!(track.mark, Mark::Tone | Mark::Glide)
            && track.filter.is_none()
            && track.channels.timbre.is_none()
            && track.channels.pan.is_none();
        let time = self.time()?;
        if !plain || !self.is_measured(value) {
            return None;
        }
        let (field, categories) = self.fields().find_map(|field| {
            let nominal = self.ftype(&field) == Some(FieldType::Nominal)
                && matches!(
                    self.role(&field),
                    None | Some(Role::Series | Role::Category)
                );
            if field == time || !nominal || !is_name(&field) {
                return None;
            }
            self.categories(&field).map(|found| (field, found))
        })?;
        let domain = self.shared_domain(pitch, value)?;
        let written = self.written.pointer("/tracks/0")?;
        let own = track.instrument.as_deref().unwrap_or(DEFAULT_INSTRUMENT);
        let timbres = std::iter::once(own).chain(TIMBRE_PALETTE.into_iter().filter(|p| *p != own));
        let mut ids = BTreeSet::new();
        let mut tracks = Vec::new();
        for (k, (category, timbre)) in categories.iter().zip(timbres).enumerate() {
            let id = sonarithm_spec::track_id(category);
            if !ids.insert(id.clone()) {
                return None;
            }
            let mut one = written.clone();
            one["id"] = json!(id);
            one["instrument"] = json!(timbre);
            one["filter"] = json!({ "expr": format!("{field} == \"{category}\"") });
            one["channels"]["pitch"]["scale"]["domain"] = json!(domain);
            one["channels"]["pan"] = json!({ "value": place(k, categories.len()) });
            tracks.push(one);
        }
        if tracks.len() < categories.len() {
            return None;
        }
        let label = self.label(&field);
        Some(Suggestion::new(
            Kind::SplitCategories {
                track: track.id.clone(),
                field,
                label,
                categories,
            },
            unique("SDR-25", &["SDR-26", "A11Y-14"]),
            vec![Choice {
                polarity: None,
                patch: self.patch(&["tracks"], "replace", "/tracks", &json!(tracks)),
            }],
        ))
    }

    /// The categories of `field` in order of appearance, when there are 2 to
    /// [`MAX_SERIES`], each with at least 2 rows (a series needs two points) and a name that
    /// a filter can quote.
    fn categories(&self, field: &str) -> Option<Vec<String>> {
        let labels = view::category_labels(self.table, field)?;
        let mut order: Vec<String> = Vec::new();
        let mut rows: BTreeMap<String, usize> = BTreeMap::new();
        for label in labels.into_iter().flatten() {
            if !rows.contains_key(&label) {
                order.push(label.clone());
                if order.len() > MAX_SERIES {
                    return None;
                }
            }
            *rows.entry(label).or_default() += 1;
        }
        let quotable = |label: &String| {
            !label
                .chars()
                .any(|c| c == '"' || c == '\\' || c.is_control())
        };
        (order.len() >= 2 && rows.values().all(|&n| n >= 2) && order.iter().all(quotable))
            .then_some(order)
    }

    /// The one pitch domain for every category: a track's own domain would be its own rows',
    /// and the same value would then have another pitch in each. `None` for a scale kind that
    /// has no `[min, max]`.
    fn shared_domain(&self, pitch: &sonarithm_spec::Channel, field: &str) -> Option<[f64; 2]> {
        let [low, high] = self.extent(field).filter(|[low, high]| high > low)?;
        let kind = pitch.scale.as_ref().and_then(|scale| scale.scale_type);
        if matches!(
            kind,
            Some(ScaleType::Quantile | ScaleType::Band | ScaleType::Ordinal)
        ) {
            return None;
        }
        match pitch.scale.as_ref().and_then(|scale| scale.domain.as_ref()) {
            None | Some(Domain::Keyword(DomainKeyword::Auto)) => Some([low, high]),
            Some(Domain::Keyword(DomainKeyword::ZeroBased)) => Some([low.min(0.0), high.max(0.0)]),
            Some(Domain::Range(range)) => Some(*range),
        }
    }

    /// A11Y-13: a tone for each category (no field along time, rows named by a category or a
    /// label), whose pitch field is not repeated in another channel.
    fn duration_of(&self, index: usize, track: &TrackSpec) -> Option<Suggestion> {
        let field = track.channels.pitch.as_ref()?.field.as_deref()?;
        let bars = track.mark == Mark::Tone
            && track.redundant.is_empty()
            && track.channels.duration.is_none()
            && track.channels.taps.is_none()
            && self.time().is_none()
            && self
                .fields()
                .any(|f| matches!(self.role(&f), Some(Role::Category | Role::Label)));
        if !bars {
            return None;
        }
        let at = index.to_string();
        Some(Suggestion::new(
            Kind::RepeatAsDuration {
                track: track.id.clone(),
                field: field.to_owned(),
                label: self.label(field),
            },
            unique("A11Y-13", &[]),
            vec![Choice {
                polarity: None,
                patch: self.patch(
                    &["tracks", &at],
                    "add",
                    &format!("/tracks/{index}/redundant"),
                    &json!(["duration"]),
                ),
            }],
        ))
    }

    /// A patch with one operation, after a test that the part of the spec at `guard` is
    /// still what it was.
    fn patch(&self, guard: &[&str], op: &str, path: &str, value: &Value) -> Value {
        let mut at = String::new();
        for token in guard {
            at.push('/');
            at.push_str(token);
        }
        let before = self.written.pointer(&at).cloned().unwrap_or(Value::Null);
        json!([
            { "op": "test", "path": at, "value": before },
            { "op": op, "path": path, "value": value },
        ])
    }
}

/// Both directions, in a fixed order that favours neither.
const BOTH: [Polarity; 2] = [Polarity::Positive, Polarity::Negative];

/// Whether a filter expression can name the field as it is.
fn is_name(field: &str) -> bool {
    let mut chars = field.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The place of category `k` of `count`, evenly from left to right.
fn place(k: usize, count: usize) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "at most MAX_SERIES categories")]
    let share = k as f64 / (count - 1).max(1) as f64;
    // Hundredths, so the spec a person reads has no rounding noise.
    ((2.0 * share - 1.0) * SPLIT_PAN * 100.0).round() / 100.0
}
