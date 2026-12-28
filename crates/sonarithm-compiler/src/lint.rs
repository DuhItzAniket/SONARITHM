// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What the compiler hands the lint pass ([ADR-0032](../../../docs/decisions/0032-the-lint-pass.md)):
//! the spec's `lint` resolved into a [`LintConfig`], and the facts of every track and mapped
//! field. Nothing here touches the Score.

use std::collections::BTreeMap;

use sonarithm_core::diagnostic::SpecPointer;
use sonarithm_core::engine::MarkKind;
use sonarithm_core::ids::{RuleId, TrackId};
use sonarithm_core::lint::{
    ConceptSource, FieldFacts, LintConfig, LintLevel, LintSuppression, PolaritySource, TrackFacts,
};
use sonarithm_spec::Spec;
use sonarithm_spec::sections::ReferenceKind;
use sonarithm_spec::track::{ChannelName, Polarity};
use sonarithm_spec::v02::LintLevel as SpecLevel;

use crate::pipeline::CompilerData;

/// The spec's `lint` as the core type linters read.
pub(crate) fn config(spec: &Spec) -> LintConfig {
    let mut config = LintConfig::default();
    let Some(lint) = spec.lint.as_ref() else {
        return config;
    };
    for (rule, level) in lint.rules.iter().flatten() {
        let level = match level {
            SpecLevel::Off => LintLevel::Off,
            SpecLevel::Info => LintLevel::Info,
            SpecLevel::Warning => LintLevel::Warning,
            SpecLevel::Error => LintLevel::Error,
        };
        config.levels.insert(RuleId::new(rule.clone()), level);
    }
    let at = SpecPointer::root().key("lint").key("suppress");
    for (index, suppression) in lint.suppress.iter().flatten().enumerate() {
        config.suppressions.push(LintSuppression::new(
            RuleId::new(suppression.rule.clone()),
            suppression.track.clone().map(TrackId::new),
            suppression.reason.clone(),
            at.index(index),
        ));
    }
    config.experimental = lint.experimental.unwrap_or(false);
    config
}

/// The value of the static reference tone the spec asks for, if it does (SDR-17).
pub(crate) fn static_reference(spec: &Spec) -> Option<f64> {
    let reference = spec.context.as_ref()?.reference.as_ref()?;
    (reference.kind == ReferenceKind::StaticValue)
        .then_some(reference.value)
        .flatten()
}

/// Each track's mark and the channels that map a field.
pub(crate) fn tracks(spec: &Spec) -> Vec<TrackFacts> {
    spec.tracks
        .iter()
        .enumerate()
        .map(|(index, track)| {
            let at = SpecPointer::root().key("tracks").index(index);
            let mut facts = TrackFacts::new(
                TrackId::new(track.id.clone()),
                MarkKind::from(track.mark),
                at,
            );
            for (name, channel) in track.channels.present() {
                if let Some(field) = &channel.field {
                    facts.channels.insert(name.key().to_owned(), field.clone());
                }
            }
            facts
        })
        .collect()
}

/// The facts of every field a track maps, once each, in field-name order. The costly ones
/// are built only for the fields a rule reads, so a compile does not copy every column:
/// values for a pitch field (SDR-21), labels for a timbre field (A11Y-14's repeating
/// timbres). The facts come from the primary table only, as the encoders read it.
pub(crate) fn fields<D: CompilerData>(spec: &Spec, data: &D) -> Vec<FieldFacts> {
    // A field's pitch polarity: `Spec` when any track sets it explicitly, else `Auto`.
    let mut polarity: BTreeMap<&str, PolaritySource> = BTreeMap::new();
    let mut timbre: Vec<&str> = Vec::new();
    let mut names: Vec<&str> = Vec::new();
    for track in &spec.tracks {
        for (name, channel) in track.channels.present() {
            let Some(field) = channel.field.as_deref() else {
                continue;
            };
            if !names.contains(&field) {
                names.push(field);
            }
            if name == ChannelName::Timbre && !timbre.contains(&field) {
                timbre.push(field);
            }
            if name == ChannelName::Pitch {
                let source = match channel.polarity {
                    None | Some(Polarity::Auto) => PolaritySource::Auto,
                    Some(_) => PolaritySource::Spec,
                };
                let entry = polarity.entry(field).or_insert(source);
                if source == PolaritySource::Spec {
                    *entry = PolaritySource::Spec;
                }
            }
        }
    }
    names.sort_unstable();
    names
        .into_iter()
        .map(|name| {
            let values = if polarity.contains_key(name) {
                data.field_numbers(name)
                    .unwrap_or_else(|| Vec::new().into())
            } else {
                Vec::new().into()
            };
            let mut facts = FieldFacts::new(name, values);
            let declared = spec
                .data
                .fields
                .get(name)
                .and_then(|field| field.concept.clone());
            facts.concept = match declared {
                Some(concept) => Some((concept, ConceptSource::Spec)),
                None => data
                    .field_concept(name)
                    .map(|concept| (concept, ConceptSource::Data)),
            };
            facts.polarity = polarity.get(name).copied();
            if timbre.contains(&name) {
                facts.labels = data.category_labels(name);
                facts.categories = facts.labels.as_ref().map(|labels| {
                    labels
                        .iter()
                        .flatten()
                        .collect::<std::collections::BTreeSet<_>>()
                        .len()
                });
            }
            facts
        })
        .collect()
}
