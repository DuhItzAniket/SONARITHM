// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The perceptual lint (C05-T07, [ADR-0032](../../../../docs/decisions/0032-the-lint-pass.md)):
//! rules that read the finished compile and say where a mapping works against the listener.
//! They moved here from NUMISONA's encoder, which reported them while it encoded
//! (`SNR-ENG-012`, `049`, `051`, `052`, `053` and `054`, now retired), with the same meaning
//! and severity. NUMISONA still computes everything that changes the Score, so Scores do not
//! change; only where the diagnostics come from does.
//!
//! Each rule is reported at its effective level ([`LintConfig::level`]). A rule that is off,
//! or suppressed for a track, is reported once per rule and scope as information instead
//! (RFC-0004 §4).
//!
//! Three rules are experimental (`INFER`, C05-T08): SDR-26, too many series at once, SDR-28,
//! tones too close together, and SDR-39, a long session ([`together`]). They run only when the spec sets
//! `lint.experimental` or names them in `lint.rules`, they are reported as information, and
//! every message says that the rule is experimental.
//!
//! A11Y-14's guard over the finished Score and SDR-17's static reference came from AUDAXIS
//! (`SNR-ENG-100`, `101`, `102` and `104`, retired by issue #500).
//!
//! Two reports stay where they are (ADR-0032 amendments): SDR-14's flagged concept
//! (`SNR-ENG-021`) needs the profile-resolved polarity and the concept votes that exist only
//! inside NUMISONA, and a reference tone that was left out (`SNR-ENG-105`) is no judgement of
//! a design: AUDAXIS could not build what the spec asked for, and says why.

use std::collections::BTreeSet;

use sonarithm_core::codes::CodeInfo;
use sonarithm_core::diagnostic::{Diagnostic, SpecPointer};
use sonarithm_core::engine::{CompileContext, CompileError};
use sonarithm_core::ids::{RuleId, TrackId};
use sonarithm_core::lint::{LintConfig, LintInput, LintLevel, Linter, TrackFacts};
use sonarithm_core::score::{Mode, Score, ScoreEvent, ScoreTrack, TrackRole};

use crate::codes;
use crate::detect::{Series, extrema};

mod alone;
pub mod fix;
pub mod together;

use alone::Carriers;

/// Tones faster than this per second are linted (SDR-19).
pub const MAX_POINTS_PER_SECOND: f64 = 8.0;

/// More trend reversals than the studied stimuli had are linted (SDR-21).
pub const STUDIED_REVERSALS: usize = 3;

/// The rules that are inferences (`INFER`), which no study with listeners has tested on
/// data: off unless the spec asks for them (RFC-0004 §4, ADR-0032).
pub const EXPERIMENTAL_RULES: [&str; 3] = ["SDR-26", "SDR-28", "SDR-39"];

/// ECHOMETRIC's linter.
#[derive(Clone, Copy, Debug, Default)]
pub struct PerceptualLint;

/// One finding of a rule, before its level and suppressions apply.
struct Finding {
    code: &'static CodeInfo,
    rule: &'static str,
    track: Option<TrackId>,
    message: String,
    at: SpecPointer,
}

impl Linter for PerceptualLint {
    fn lint(&self, input: &LintInput<'_>, cx: &mut CompileContext) -> Result<(), CompileError> {
        let mut findings = Vec::new();
        for facts in input.tracks {
            let track = input.score.tracks.iter().find(|t| t.id == facts.id);
            pace(facts, track, &mut findings);
            volatility(input, facts, track, &mut findings);
            loudness(facts, &mut findings);
            let carriers = track
                .filter(|track| track.role == TrackRole::Data)
                .map(Carriers::of)
                .unwrap_or_default();
            spatial(input.score, facts, carriers, &mut findings);
            alone(facts, carriers, &mut findings);
            timbres(input, facts, track, &mut findings);
        }
        static_reference(input, &mut findings);
        if asked_for(input.config, "SDR-26") {
            streams(input.score, &mut findings);
        }
        if asked_for(input.config, "SDR-28") {
            spacing(input, cx, &mut findings)?;
        }
        if asked_for(input.config, "SDR-39") {
            comfort(input.score, cx, &mut findings)?;
        }
        report(input.config, findings, cx);
        cx.check_cancelled()
    }
}

/// Whether the spec turned the experimental `rule` on, or named it at all: a rule named
/// `off` still runs, so the note that it is off appears where it would have spoken, as for
/// every other rule.
fn asked_for(config: &LintConfig, rule: &'static str) -> bool {
    config.experimental || config.levels.contains_key(&RuleId::from_static(rule))
}

/// Reports each finding at its rule's level; an off or suppressed rule once per rule and
/// scope, as information.
fn report(config: &LintConfig, findings: Vec<Finding>, cx: &mut CompileContext) {
    let mut quiet: BTreeSet<(String, Option<TrackId>)> = BTreeSet::new();
    for finding in findings {
        let rule = RuleId::from_static(finding.rule);
        let default = match finding.code.severity {
            sonarithm_core::diagnostic::Severity::Info => LintLevel::Info,
            sonarithm_core::diagnostic::Severity::Warning => LintLevel::Warning,
            sonarithm_core::diagnostic::Severity::Error => LintLevel::Error,
        };
        let experimental = EXPERIMENTAL_RULES.contains(&finding.rule);
        let level = config.level(&rule, default, experimental);
        let suppression = config.suppression(&rule, finding.track.as_ref());
        let Some(severity) = level.severity().filter(|_| suppression.is_none()) else {
            let scope = suppression.and_then(|s| s.track.clone());
            if quiet.insert((finding.rule.to_owned(), scope.clone())) {
                let why = match suppression {
                    Some(s) => format!("suppressed ({})", s.reason),
                    None => "turned off".to_owned(),
                };
                let scope =
                    scope.map_or_else(|| "the spec".to_owned(), |track| format!("track `{track}`"));
                let mut diagnostic = Diagnostic::new(
                    &codes::LINT_RULE_QUIET,
                    format!("Lint rule {} is {why} for {scope}.", finding.rule),
                );
                diagnostic.rules = vec![rule];
                cx.report(diagnostic);
            }
            continue;
        };
        let mut message = finding.message;
        if experimental {
            message.push_str(
                " This rule is experimental: it is an inference, not tested with listeners on data.",
            );
        }
        let mut diagnostic = Diagnostic::new(finding.code, message).at(finding.at);
        diagnostic.severity = severity;
        cx.report(diagnostic);
    }
}

/// A data track's notes in onset order.
fn notes(track: Option<&ScoreTrack>) -> Vec<&sonarithm_core::score::Note> {
    let mut notes: Vec<_> = track
        .filter(|t| t.role == TrackRole::Data)
        .into_iter()
        .flat_map(|t| &t.events)
        .filter_map(|event| match event {
            ScoreEvent::Note(note) => Some(note),
            _ => None,
        })
        .collect();
    notes.sort_by(|a, b| a.t.0.total_cmp(&b.t.0));
    notes
}

/// SDR-19: discrete tones faster than about 8 per second (was `SNR-ENG-049`).
fn pace(facts: &TrackFacts, track: Option<&ScoreTrack>, out: &mut Vec<Finding>) {
    let notes = notes(track);
    let (Some(first), Some(last)) = (notes.first(), notes.last()) else {
        return;
    };
    let span = last.t.0 - first.t.0;
    if notes.len() < 2 || span <= 0.0 {
        return;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "note counts stay far below 2^52"
    )]
    let rate = (notes.len() - 1) as f64 / span;
    if rate > MAX_POINTS_PER_SECOND {
        out.push(Finding {
            code: &codes::LINT_PACE,
            rule: "SDR-19",
            track: Some(facts.id.clone()),
            message: format!(
                "Track `{}`: the tones come at {rate:.1} per second, above the about 8 per second where estimates degrade (SDR-19). Slow the pace, or use `glide` (SDR-20).",
                facts.id
            ),
            at: SpecPointer::root().key("substrate").key("time").key("pace"),
        });
    }
}

/// SDR-21: the pitch field reverses direction more often than the studied stimuli did (was
/// `SNR-ENG-012`). By default the reversals are counted as NUMISONA counted them, as sign
/// changes between successive non-zero steps of the values the notes play, so the move
/// changes no finding. With `lint.experimental`, they are counted with `extrema`'s
/// hysteresis instead, which ignores wiggles inside its band. The study's 0 to 3 reversals
/// were designed trend reversals, not noise (F-110), but no evidence sets the band's size,
/// so that count is INFER (rule 5; F-084).
fn volatility(
    input: &LintInput<'_>,
    facts: &TrackFacts,
    track: Option<&ScoreTrack>,
    out: &mut Vec<Finding>,
) {
    let Some(field) = facts.field_of("pitch") else {
        return;
    };
    let Some(values) = input.field(field).map(|f| &f.values) else {
        return;
    };
    let played = notes(track).into_iter().filter_map(|note| {
        let row = note.src?.row;
        let value = values.get(usize::try_from(row).ok()?).copied().flatten()?;
        Some((row, Some(value)))
    });
    let series = Series::new(played);
    let reversals = if input.config.experimental {
        extrema::turns(&series, extrema::HYSTERESIS).len()
    } else {
        sign_changes(series.values())
    };
    if reversals > STUDIED_REVERSALS {
        let onsets = notes(track);
        let span = match (onsets.first(), onsets.last()) {
            (Some(first), Some(last)) => last.t.0 - first.t.0,
            _ => 0.0,
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "reversal counts stay far below 2^52"
        )]
        let rate = if span > 0.0 {
            reversals as f64 / span
        } else {
            0.0
        };
        out.push(Finding {
            code: &codes::LINT_VOLATILE,
            rule: "SDR-21",
            track: Some(facts.id.clone()),
            message: format!(
                "Track `{}`: field `{field}` reverses direction {reversals} times ({rate:.1} per second), more than the up to {STUDIED_REVERSALS} reversals studied; trend reversals hurt estimates more than density does (SDR-21). Add a `smooth` transform or slow the pace if the trend matters.",
                facts.id
            ),
            at: facts.at.key("channels").key("pitch").key("field"),
        });
    }
}

/// SDR-23: loudness carries a field (was `SNR-ENG-051`).
fn loudness(facts: &TrackFacts, out: &mut Vec<Finding>) {
    if let Some(field) = facts.field_of("loudness") {
        out.push(Finding {
            code: &codes::LINT_LOUDNESS,
            rule: "SDR-23",
            track: Some(facts.id.clone()),
            message: format!(
                "Track `{}`: loudness carries field `{field}`. Loudness distorts pitch judgments and must never be the primary channel for precise values (SDR-23).",
                facts.id
            ),
            at: facts.at.key("channels").key("loudness"),
        });
    }
}

/// A11Y-14 and SDR-27: pan must not be the only carrier of a field (was `SNR-ENG-052`), and
/// in Analysis mode it should not repeat the pitch field (was `SNR-ENG-053`).
///
/// A track along which nothing but pan varies (was AUDAXIS's `SNR-ENG-100`) loses all of its
/// information, so that is said in place of the finding about the field.
fn spatial(score: &Score, facts: &TrackFacts, carriers: Carriers, out: &mut Vec<Finding>) {
    if carriers.pan_alone() {
        out.push(Finding {
            code: &codes::LINT_PAN_ONLY,
            rule: "A11Y-14",
            track: Some(facts.id.clone()),
            message: format!(
                "Along track `{}` only the stereo position changes; in mono, with NVDA's sound split or with one ear, the track carries no information (A11Y-14).",
                facts.id
            ),
            at: facts.at.clone(),
        });
    }
    let Some(pan) = facts.field_of("pan") else {
        return;
    };
    let at = facts.at.key("channels").key("pan");
    let carried = facts
        .channels
        .iter()
        .any(|(channel, field)| channel != "pan" && field == pan);
    if !carried && !carriers.pan_alone() {
        out.push(Finding {
            code: &codes::LINT_PAN_ONLY,
            rule: "A11Y-14",
            track: Some(facts.id.clone()),
            message: format!(
                "Track `{}`: field `{pan}` is carried by pan alone, which mono output, NVDA sound split and one-sided hearing lose (A11Y-14). Map it to another channel as well.",
                facts.id
            ),
            at: at.clone(),
        });
    }
    if score.header.mode == Mode::Analysis && facts.field_of("pitch") == Some(pan) {
        out.push(Finding {
            code: &codes::LINT_PAN_REPEATS_PITCH,
            rule: "SDR-27",
            track: Some(facts.id.clone()),
            message: format!(
                "Track `{}`: field `{pan}` drives both pitch and pan. Analysis mode avoids redundant spatial encodings, which hurt the reproduction of simple functions (SDR-27).",
                facts.id
            ),
            at,
        });
    }
}

/// A11Y-14: only the timbre varies along the track (was AUDAXIS's `SNR-ENG-101`), or its
/// pitches leave the expanded SDR-08 range (was `SNR-ENG-102`).
fn alone(facts: &TrackFacts, carriers: Carriers, out: &mut Vec<Finding>) {
    if carriers.timbre_alone() {
        out.push(Finding {
            code: &codes::LINT_TIMBRE_ONLY,
            rule: "A11Y-14",
            track: Some(facts.id.clone()),
            message: format!(
                "Along track `{}` only the timbre changes; listeners who cannot tell the timbres apart get no information (A11Y-14).",
                facts.id
            ),
            at: facts.at.clone(),
        });
    }
    if let Some((low, high)) = carriers.beyond_range() {
        out.push(Finding {
            code: &codes::LINT_PITCH_EXTREME,
            rule: "A11Y-14",
            track: Some(facts.id.clone()),
            message: format!(
                "Track `{}` plays {low:.0} to {high:.0} Hz, outside {} to {} Hz (SDR-08); pitches out there are lost with high-frequency hearing loss or small speakers (A11Y-14).",
                facts.id,
                alone::LOWEST_HZ,
                alone::HIGHEST_HZ
            ),
            at: facts.at.clone(),
        });
    }
}

/// SDR-17: the spec asks for a static reference tone (was AUDAXIS's `SNR-ENG-104`). A
/// reference that cannot be built is still AUDAXIS's to report (`SNR-ENG-105`): only it
/// knows why.
fn static_reference(input: &LintInput<'_>, out: &mut Vec<Finding>) {
    if let Some(value) = input.static_reference {
        out.push(Finding {
            code: &codes::LINT_STATIC_REFERENCE,
            rule: "SDR-17",
            track: None,
            message: format!(
                "A static reference tone at {value} was asked for; the dynamic-extreme reference helped listeners and a static one did not (SDR-17)."
            ),
            at: SpecPointer::root()
                .key("context")
                .key("reference")
                .key("kind"),
        });
    }
}

/// A11Y-14 and SDR-25: the categories the track plays outnumber the distinct timbres its
/// notes have, so timbres repeat (was `SNR-ENG-054`). Both are counted over the notes the
/// track plays, so a filter that keeps a few categories is not reported.
fn timbres(
    input: &LintInput<'_>,
    facts: &TrackFacts,
    track: Option<&ScoreTrack>,
    out: &mut Vec<Finding>,
) {
    let Some(field) = facts.field_of("timbre") else {
        return;
    };
    let Some(labels) = input.field(field).and_then(|f| f.labels.as_ref()) else {
        return;
    };
    let played = notes(track);
    let categories = played
        .iter()
        .filter_map(|note| {
            let row = usize::try_from(note.src?.row).ok()?;
            labels.get(row)?.as_deref()
        })
        .collect::<BTreeSet<&str>>()
        .len();
    // A note without a preset plays the track's own instrument: that is a timbre too.
    let own = track.map_or("", |t| t.instrument.0.as_str());
    let timbres: BTreeSet<&str> = played
        .iter()
        .map(|note| note.timbre.preset.as_ref().map_or(own, |p| p.0.as_str()))
        .collect();
    if !timbres.is_empty() && categories > timbres.len() {
        out.push(Finding {
            code: &codes::LINT_TIMBRES_REPEAT,
            rule: "A11Y-14",
            track: Some(facts.id.clone()),
            message: format!(
                "Track `{}`: field `{field}` has {categories} categories but only {} timbres exist, so timbres repeat. Timbre must not be the only carrier of a category (A11Y-14); split the track or speak the categories.",
                facts.id,
                timbres.len()
            ),
            at: facts.at.key("channels").key("timbre"),
        });
    }
}

/// SDR-26 (INFER): more data series play at once than the 3 to 4 a listener is expected to
/// follow.
fn streams(score: &Score, out: &mut Vec<Finding>) {
    let crowd = together::crowd(score);
    if crowd.tracks > together::MAX_STREAMS {
        out.push(Finding {
            code: &codes::LINT_STREAMS,
            rule: "SDR-26",
            track: None,
            message: format!(
                "{} data tracks play at the same time, first at {:.1} s; listeners are expected to follow at most 3 to 4 at once (SDR-26). Play them one after the other, or take some out.",
                crowd.tracks, crowd.from
            ),
            at: SpecPointer::root().key("tracks"),
        });
    }
}

/// SDR-28 (INFER): the tones of two data tracks come within about 1 ERB of each other. A
/// track has one finding, about every earlier track it comes too close to.
fn spacing(
    input: &LintInput<'_>,
    cx: &CompileContext,
    out: &mut Vec<Finding>,
) -> Result<(), CompileError> {
    let rule = RuleId::from_static("SDR-28");
    let clashes = together::clashes(input.score, cx)?;
    for facts in input.tracks {
        let mut named = Vec::new();
        let mut from = f64::INFINITY;
        for clash in clashes.iter().filter(|clash| clash.second == facts.id) {
            // The finding is about two tracks, so a suppression for either one covers it.
            let quiet = [&clash.first, &clash.second]
                .into_iter()
                .find(|track| input.config.suppression(&rule, Some(track)).is_some());
            if let Some(track) = quiet {
                out.push(Finding {
                    code: &codes::LINT_SPACING,
                    rule: "SDR-28",
                    track: Some(track.clone()),
                    message: String::new(),
                    at: facts.at.clone(),
                });
                continue;
            }
            from = from.min(clash.from);
            named.push(format!(
                "track `{}` ({})",
                clash.first,
                percent(clash.share)
            ));
        }
        if named.is_empty() {
            continue;
        }
        out.push(Finding {
            code: &codes::LINT_SPACING,
            rule: "SDR-28",
            track: Some(facts.id.clone()),
            message: format!(
                "Track `{}` comes within 1 ERB, about one critical band, of {}, first at {from:.1} s. The figure is the share of the time that both sound. Tones that close can sound rough or hide each other (SDR-28). Give the tracks separate pitch ranges, or play them one after the other.",
                facts.id,
                named.join(" and ")
            ),
            at: facts.at.key("channels").key("pitch"),
        });
    }
    Ok(())
}

/// SDR-39 (INFER): a long session. It judges nothing: no threshold for comfort has been
/// measured (F-016), so it says how long the Score is and gives two figures.
fn comfort(score: &Score, cx: &CompileContext, out: &mut Vec<Finding>) -> Result<(), CompileError> {
    if let Some(session) = together::session(score, cx)? {
        out.push(Finding {
            code: &codes::LINT_SESSION,
            rule: "SDR-39",
            track: None,
            message: format!(
                "The Score plays for {:.0} minutes. Longer than {:.0} counts as a long session here; that is the project's own proposal, not a measured limit (SDR-39). Two data tones are within 1 ERB of each other for {} of the time, and a data tone is brighter than {} for {}. Both figures are read from the Score, not measured in the sound. Consider playing it in parts.",
                session.seconds / 60.0,
                together::SESSION_S / 60.0,
                percent(session.close),
                together::BRIGHT,
                percent(session.bright),
            ),
            at: SpecPointer::root(),
        });
    }
    Ok(())
}

/// A share as words: "35 %", "less than 1 %" or "0 %".
fn percent(share: f64) -> String {
    if share > 0.0 && share < 0.01 {
        "less than 1 %".to_owned()
    } else {
        format!("{:.0} %", share * 100.0)
    }
}

/// The number of trend reversals in `values`: sign changes between successive non-zero
/// steps (NUMISONA's count for SDR-21 before C05-T07, F-084).
fn sign_changes(values: &[f64]) -> usize {
    let mut direction = std::cmp::Ordering::Equal;
    let mut count = 0;
    for pair in values.windows(2) {
        let step = pair[1].total_cmp(&pair[0]);
        if step != std::cmp::Ordering::Equal {
            if direction != std::cmp::Ordering::Equal && step != direction {
                count += 1;
            }
            direction = step;
        }
    }
    count
}
