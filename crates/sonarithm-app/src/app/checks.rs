// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The app's Checks (C05-T11; ADR-0017 "Checks"): the lint's findings with their fixes, the
//! mapping suggestions and the insights in words. The commands only read; every change is a
//! `spec_apply` that a person asks for.
//!
//! **A fix is tried before it is offered.** ECHOMETRIC names the edit
//! ([`sonarithm::lint::fix`]), but not what holds after it: a profile may fill the key that
//! goes (ADR-0020 §3). So the edited spec is filled and compiled as `compile` would, and there
//! is a fix only if the finding is gone and no other has come. The same compile gives the
//! numbers its name states.
//!
//! **Compiles take time, so they run without the app.** `lint_list` compiles nothing and says
//! only that there is an edit to try. [`App::lint_fixes`] takes what the tries need, and a
//! host releases its lock before [`LintFixes::run`], as for a search in a table. A newer
//! call, a change of the spec and a compile end a run between two stages.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;
use sonarithm::lint::{Change, Fix};
use sonarithm::{
    CancelToken, Compiled, DataBundle, Datasets, Diagnostic, Diagnostics, Severity, Sonarithm, Spec,
};
use sonarithm_audaxis::announce::Composer;
use sonarithm_audaxis::nav::series_insights;
use sonarithm_core::SpecPointer;
use sonarithm_core::nav::{NavKind, NavNodeId, NavTree};
use sonarithm_i18n::{Args, Localizer};

use super::nav::no_tree;
use super::{App, LOCALE, first_error};
use crate::codes;
use crate::ipc::{
    DiagnosticInfo, FindingInfo, FixInfo, InsightInfo, IpcError, Reply, SpecEditInfo,
    SuggestionInfo,
};
use crate::patch::PatchOp;
use crate::profile::{self, EffectiveSetting, Layer, SoundPrefs};

/// The lint findings of a compile, whether it gave a Score or not.
pub(super) fn findings(compiled: &Result<Compiled, sonarithm::Error>) -> Diagnostics {
    match compiled {
        Ok(compiled) => sonarithm::lint::findings(compiled.diagnostics()),
        Err(err) => sonarithm::lint::findings(&err.diagnostics()),
    }
}

/// What the session knows for its Checks.
#[derive(Debug, Default)]
pub(super) struct Checks {
    /// The lint findings of the last compile, whether it gave a Score or not; `None` before
    /// the session's first one.
    findings: Option<Diagnostics>,
    /// Counts the changes of the spec and its compiles. A fix is for one generation.
    generation: u64,
    /// Ends the fixes being worked out now.
    running: CancelToken,
    /// Held by the run that works fixes out.
    turn: Arc<Mutex<()>>,
}

impl Checks {
    /// The spec has changed, or is compiled again: fixes worked out so far, or being worked
    /// out, are for what was.
    pub(super) fn move_on(&mut self) {
        self.generation += 1;
        self.end_run();
    }

    /// Keeps the findings of the compile that has just run.
    pub(super) fn compiled(&mut self, findings: Option<Diagnostics>) {
        self.findings = findings;
    }

    /// Whether a fix of `generation` is for the spec there is now.
    pub(super) fn is_current(&self, generation: u64) -> bool {
        self.generation == generation
    }

    /// Ends a run that still goes on, and gives the token of the next.
    fn end_run(&mut self) -> CancelToken {
        self.running.cancel();
        self.running = CancelToken::new();
        self.running.clone()
    }
}

/// The fixes of the last compile's findings, ready to be worked out without the [`App`] they
/// came from.
pub struct LintFixes {
    snr: Sonarithm,
    /// The spec as written.
    written: Value,
    findings: Diagnostics,
    /// The profiles' sound preferences, which fill what the spec leaves unset.
    sound: Vec<(Layer, SoundPrefs)>,
    data: BTreeMap<String, DataBundle>,
    datasets: Datasets,
    /// How long the last compile's Score plays, when it made one.
    seconds: Option<f64>,
    generation: u64,
    cancel: CancelToken,
    turn: Arc<Mutex<()>>,
}

impl std::fmt::Debug for LintFixes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LintFixes")
            .field("findings", &self.findings.len())
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

/// The session's spec with a fix applied, compiled.
struct Trial {
    /// Its findings.
    findings: Diagnostics,
    /// What the profiles filled.
    settings: Vec<EffectiveSetting>,
    /// The spec that was compiled, with that.
    effective: String,
    /// How long it plays.
    seconds: f64,
}

/// What makes two findings the same before and after an edit. The message is not part of it:
/// it states numbers that the edit may change, such as the tones per second.
fn key(finding: &Diagnostic) -> (&str, Severity, Option<&str>) {
    (
        finding.code.as_str(),
        finding.severity,
        finding.location.as_ref().map(SpecPointer::as_str),
    )
}

/// Whether `finding` is gone after the edit and no other has come. A note that a default was
/// filled in is no finding: removing a key is what brings it.
fn settles(finding: &Diagnostic, before: &Diagnostics, after: &Diagnostics) -> bool {
    let mut left: Vec<_> = before.iter().map(key).collect();
    after.iter().all(|now| {
        if key(now) == key(finding) {
            return false;
        }
        if let Some(same) = left.iter().position(|known| *known == key(now)) {
            left.swap_remove(same);
            return true;
        }
        now.severity == Severity::Info && !now.code.as_str().starts_with("SNR-LINT-")
    })
}

/// The layer that decides the setting `name`.
fn layer(settings: &[EffectiveSetting], name: &str) -> Layer {
    settings
        .iter()
        .find(|setting| setting.key == name)
        .map_or(Layer::Default, |setting| setting.layer)
}

/// The setting that gives a track its pitch range (`profile::effective_spec`).
fn range_setting(track: &str) -> String {
    format!("sound.pitchRange.{track}")
}

/// The setting that gives the pace.
const PACE_SETTING: &str = "sound.pace";

/// `$kind` of the messages in `checks.ftl`.
const fn source(layer: Layer) -> &'static str {
    match layer {
        Layer::Profile => "profile",
        Layer::Project => "project",
        _ => "default",
    }
}

impl App {
    /// The last compile's findings, with the spec there is now.
    ///
    /// # Errors
    ///
    /// `SNR-APP-004` when no compile has read the session's data yet.
    fn checked(&self) -> Result<(&Diagnostics, &str), IpcError> {
        self.checks
            .findings
            .as_ref()
            .zip(self.spec.as_deref())
            .ok_or_else(|| {
                IpcError::new(
                    &codes::NOT_COMPILED,
                    "There is nothing to check yet. Compile the spec first; a live stream also \
                     needs its first rows.",
                )
            })
    }

    /// `lint_list`: the last compile's findings. It compiles nothing.
    ///
    /// # Errors
    ///
    /// As [`App::checked`].
    pub(super) fn lint_list(&self) -> Result<Reply, IpcError> {
        let (found, text) = self.checked()?;
        let written: Value = serde_json::from_str(text).unwrap_or_default();
        let settings = self
            .effective_spec(text)
            .map(|(_, settings)| settings)
            .unwrap_or_default();
        // The rows of a live stream go on changing, so no compile could settle anything.
        let settled = !crate::live::is_stream(text);
        let findings = found
            .iter()
            .map(|finding| FindingInfo {
                diagnostic: DiagnosticInfo::from(finding),
                fixable: settled && sonarithm::lint::fix(&written, finding).is_some(),
                rule: sonarithm::lint::governing_rule(finding).map(str::to_owned),
                note: self.profile_note(finding, &written, &settings),
            })
            .collect();
        Ok(Reply::Lint {
            findings,
            experimental: written["lint"]["experimental"] == Value::Bool(true),
            generation: self.checks.generation,
        })
    }

    /// Takes what `lint_fixes` needs, so that a host can release its lock on the app before
    /// the compiles. It ends a run that still goes on.
    ///
    /// # Errors
    ///
    /// `SNR-APP-004` when no compile has read the session's data yet.
    pub fn lint_fixes(&mut self) -> Result<LintFixes, IpcError> {
        let (found, text) = self.checked()?;
        let findings = if crate::live::is_stream(text) {
            Diagnostics::new()
        } else {
            found.clone()
        };
        let written = serde_json::from_str(text).unwrap_or_default();
        // After a compile that failed, the Score there is belongs to an older spec.
        let seconds = self
            .compiled
            .as_ref()
            .filter(|_| !findings.has_errors())
            .map(|compiled| compiled.score().header.duration.0);
        let active = self.active_profile();
        let project = self.project_profile();
        Ok(LintFixes {
            snr: self.snr.clone(),
            written,
            findings,
            sound: profile::sound(active.as_ref(), project.as_ref()),
            data: self.data_by_id(),
            datasets: self.open_datasets(),
            seconds,
            generation: self.checks.generation,
            turn: Arc::clone(&self.checks.turn),
            cancel: self.checks.end_run(),
        })
    }

    /// Which profile the value behind a finding comes from, when it is not the spec's.
    fn profile_note(
        &self,
        finding: &Diagnostic,
        written: &Value,
        settings: &[EffectiveSetting],
    ) -> Option<String> {
        let (id, setting) = match finding.code.as_str() {
            "SNR-LINT-001" => ("finding-pace-from", PACE_SETTING.to_owned()),
            "SNR-LINT-012" => {
                let at = finding.location.as_ref()?.key("id");
                let track = written.pointer(at.as_str())?.as_str()?;
                ("finding-pitch-range-from", range_setting(track))
            }
            _ => return None,
        };
        let from = layer(settings, &setting);
        let profile = match from {
            Layer::Profile => self.active_profile()?,
            Layer::Project => self.project_profile()?,
            _ => return None,
        };
        let args = Args::new()
            .text("kind", source(from))
            .text("name", profile.name);
        self.localizer.as_ref()?.format(id, &args).ok()
    }

    /// `suggest_mappings`: the suggestions for the spec as written, for this listener: a
    /// direction the profile decides is not asked about (SDR-15).
    ///
    /// # Errors
    ///
    /// `SNR-APP-003` without a spec, and the first error when the spec or its data cannot be
    /// read.
    pub(super) fn suggest_mappings(&self) -> Result<Reply, IpcError> {
        let text = self.spec.as_deref().ok_or_else(|| {
            IpcError::new(
                &codes::NO_SPEC,
                "The session has no spec to suggest anything for.",
            )
        })?;
        let spec = Spec::from_json_str(text).map_err(|err| first_error(&err))?;
        let found = Sonarithm::builder()
            .with_default_engines()
            .with_navigation()
            .with_polarity_profile(self.polarity_profile())
            .build()
            .and_then(|snr| snr.suggest(&spec, &self.open_datasets()))
            .map_err(|err| first_error(&err))?;
        let Some(localizer) = self.localizer.as_ref() else {
            return Ok(Reply::Suggestions {
                list: Vec::new(),
                notes: Vec::new(),
            });
        };
        let list = found
            .list
            .iter()
            .filter_map(|suggestion| {
                let words = suggestion.words(localizer).ok()?;
                let options = words
                    .options
                    .into_iter()
                    .zip(&suggestion.options)
                    .map(|(label, option)| {
                        Some(SpecEditInfo {
                            label,
                            patch: operations(&option.patch)?,
                        })
                    })
                    .collect::<Option<_>>()?;
                Some(SuggestionInfo {
                    title: words.title,
                    reasons: words.reasons,
                    rules: suggestion.rules.iter().map(ToString::to_string).collect(),
                    experimental: suggestion.experimental,
                    options,
                })
            })
            .collect();
        Ok(Reply::Suggestions {
            list,
            notes: found.notes(localizer).unwrap_or_default(),
        })
    }

    /// `insight_list`: every insight of the navigation tree, each series' in the order of the
    /// next-insight verb, then those at no point, such as the note that a list was cut.
    ///
    /// # Errors
    ///
    /// `SNR-APP-090` when no compiled Score has a navigation tree, and the refusal while a
    /// live stream is heard, whose windows are not the tree's.
    pub(super) fn insight_list(&self) -> Result<Reply, IpcError> {
        self.not_while_live("The insights are those of the Score compiled before.")?;
        let tree = self
            .compiled
            .as_ref()
            .and_then(Compiled::nav)
            .ok_or_else(no_tree)?;
        let mut list = Vec::new();
        let mut placed = BTreeSet::new();
        for series in tree.series() {
            let label = tree.node(series).and_then(|node| node.label.clone());
            for found in series_insights(tree, series) {
                placed.insert(found.insight);
                list.extend(self.insight(
                    tree,
                    found.insight,
                    Some(found.target),
                    label.as_deref(),
                ));
            }
        }
        for (id, _) in tree.iter().filter(|(id, _)| !placed.contains(id)) {
            list.extend(self.insight(tree, id, None, None));
        }
        Ok(Reply::Insights { list })
    }

    /// The insight `id` in words, with the row of `target` as the dataset is now; `None` for
    /// another node.
    fn insight(
        &self,
        tree: &NavTree,
        id: NavNodeId,
        target: Option<NavNodeId>,
        series: Option<&str>,
    ) -> Option<InsightInfo> {
        let NavKind::Insight(insight) = &tree.node(id)?.kind else {
            return None;
        };
        let composer = Composer::new(self.localizer.as_ref()?, self.composer_settings());
        let line = match composer.insight_line(tree, id) {
            Ok(line) => line?,
            // An insight that was found is never left out of the list without a word.
            Err(_) => composer.insight_not_worded().ok()?,
        };
        let at = target.and_then(|target| match &tree.node(target)?.kind {
            NavKind::Point(point) => Some(point.row),
            _ => None,
        });
        let open = at.and_then(|at| {
            self.datasets
                .values()
                .find(|open| open.bundle.primary().map(sonarithm_data::Table::id) == Some(at.table))
        });
        let row = at.and_then(|at| open.map_or(Some(at.row), |open| open.row_now(at.row)));
        Some(InsightInfo {
            kind: insight.analyzer.as_str().to_owned(),
            series: series.map(str::to_owned),
            text: line.text,
            qualifier: line.qualifier,
            dataset: open.map(|open| open.summary.id.clone()),
            row,
        })
    }
}

impl LintFixes {
    /// Works the fixes out: [`Reply::LintFixes`]. Nothing changes.
    ///
    /// # Errors
    ///
    /// `SNR-APP-109` when a newer call, a change of the spec or a compile has ended it.
    pub fn run(self) -> Result<Reply, IpcError> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let ended = || {
            IpcError::new(
                &codes::FIXES_ENDED,
                "The spec or its Score has changed, or the fixes were asked for again.",
            )
        };
        let localizer = Localizer::new(LOCALE).ok();
        // One edit can settle several findings, such as the pace of two tracks.
        let mut trials: BTreeMap<String, Option<Trial>> = BTreeMap::new();
        let mut fixes = Vec::new();
        for (place, finding) in (0_u32..).zip(self.findings.iter()) {
            if self.cancel.is_cancelled() {
                return Err(ended());
            }
            let edit = sonarithm::lint::fix(&self.written, finding).and_then(|fix| {
                let trial = trials
                    .entry(fix.patch.to_string())
                    .or_insert_with(|| self.try_fix(&fix))
                    .as_ref()
                    .filter(|trial| settles(finding, &self.findings, &trial.findings))?;
                Some(SpecEditInfo {
                    label: self.label(&fix, trial, localizer.as_ref()?)?,
                    patch: operations(&fix.patch)?,
                })
            });
            fixes.extend(edit.map(|edit| FixInfo {
                finding: place,
                edit,
            }));
        }
        // A compile that was cut short looks like one that settles nothing.
        if self.cancel.is_cancelled() {
            return Err(ended());
        }
        Ok(Reply::LintFixes {
            fixes,
            generation: self.generation,
        })
    }

    /// Compiles the spec with `fix` applied, as `compile` does. `None` when it does not
    /// compile.
    fn try_fix(&self, fix: &Fix) -> Option<Trial> {
        let patched = crate::patch::apply(&self.written, &operations(&fix.patch)?).ok()?;
        let (effective, settings) =
            profile::effective_spec(&patched.to_string(), &self.sound, &self.data).ok()?;
        let spec = Spec::from_json_str(effective.as_str()).ok()?;
        let compiled = self
            .snr
            .compile_cancellable(&spec, &self.datasets, &self.cancel)
            .ok()?;
        Some(Trial {
            findings: sonarithm::lint::findings(compiled.diagnostics()),
            settings,
            effective,
            seconds: compiled.score().header.duration.0,
        })
    }

    /// What a fix does, with what is lost and what holds afterwards.
    fn label(&self, fix: &Fix, trial: &Trial, localizer: &Localizer) -> Option<String> {
        let (id, args) = match &fix.change {
            Change::DynamicReference { value } => {
                ("fix-reference", Args::new().number("value", *value))
            }
            Change::PitchRange { track } => {
                let [low, high] = held_range(&trial.effective, fix)?;
                let from = layer(&trial.settings, &range_setting(track));
                (
                    "fix-pitch-range",
                    Args::new()
                        .text("kind", source(from))
                        .number("low", low)
                        .number("high", high),
                )
            }
            Change::Pan { track } => ("fix-pan", Args::new().text("track", track.as_str())),
            Change::Pace => {
                let args = Args::new()
                    .text("kind", source(layer(&trial.settings, PACE_SETTING)))
                    .number("seconds", tenths(trial.seconds));
                match self.seconds {
                    Some(now) => {
                        let now = localizer
                            .format("common-number", &Args::new().number("value", tenths(now)))
                            .ok()?;
                        ("fix-pace", args.text("from", now))
                    }
                    None => ("fix-pace-only", args),
                }
            }
            _ => return None,
        };
        localizer.format(id, &args).ok()
    }
}

/// A JSON Patch as the protocol's operations.
fn operations(patch: &Value) -> Option<Vec<PatchOp>> {
    serde_json::from_value(patch.clone()).ok()
}

/// The pitch range in hertz that holds after `fix` removed the spec's own: the profile's, or
/// the default the compiler writes in.
fn held_range(effective: &str, fix: &Fix) -> Option<[f64; 2]> {
    let prepared = sonarithm_spec::prepare::effective(effective).ok()?;
    let spec: Value = serde_json::from_str(&prepared.canonical).ok()?;
    let range = spec.pointer(fix.at.key("hz").as_str())?;
    Some([range.get(0)?.as_f64()?, range.get(1)?.as_f64()?])
}

/// Seconds to one decimal place, as the transport shows them.
fn tenths(seconds: f64) -> f64 {
    (seconds * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(code: &'static str, severity: Severity, at: &str) -> Diagnostic {
        let info = sonarithm_core::codes::CodeInfo {
            code,
            severity,
            summary: "",
            help: "",
            rules: &[],
            status: sonarithm_core::codes::CodeStatus::Active,
        };
        Diagnostic::new(&info, "").at(SpecPointer::root().key(at))
    }

    fn list(of: &[&Diagnostic]) -> Diagnostics {
        let mut all = Diagnostics::new();
        for one in of {
            all.push((*one).clone());
        }
        all
    }

    /// C05-T11: a fix that leaves its finding, or trades it for another, is not offered.
    #[test]
    fn a_fix_settles_a_finding_only_if_no_other_comes() {
        let pan = finding("SNR-LINT-005", Severity::Warning, "a");
        let loud = finding("SNR-LINT-003", Severity::Warning, "a");
        let default = finding("SNR-SPEC-080", Severity::Info, "a");
        let close = finding("SNR-LINT-009", Severity::Info, "a");
        let before = list(&[&pan, &loud]);
        assert!(settles(&pan, &before, &list(&[&loud])));
        assert!(!settles(&pan, &before, &list(&[&pan, &loud])), "it stays");
        assert!(!settles(&pan, &list(&[&pan]), &list(&[&loud])), "another");
        assert!(!settles(&pan, &before, &list(&[&loud, &loud])), "one more");
        assert!(settles(&pan, &before, &list(&[&loud, &default])), "a note");
        assert!(
            !settles(&pan, &before, &list(&[&close])),
            "a finding as information"
        );
    }
}
