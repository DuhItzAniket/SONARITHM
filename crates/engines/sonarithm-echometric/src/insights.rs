// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Insight cues (C05-T04, RFC-0009 §3; A11Y-08, A11Y-23, A11Y-24): the `echometric.insights`
//! track that plays each insight while the series plays.
//!
//! The compiler gives the Score one `Insight` marker per annotation of the spec's
//! ECHOMETRIC detectors (RFC-0009 §2). When the spec names one of them, this provider adds a
//! cue at each marker's time: an `E-LANDMARK` earcon (`analysis.cue` `earcon`, the default)
//! or the marker's label spoken (`speech`); `none` adds no track, and the insights stay in
//! the Score's markers and the navigation tree. Every cue has a text equivalent: the
//! earcon's catalogue message, and the labels of every insight it stands for in
//! [`cue_log`] (A11Y-24).
//!
//! **Defaults and evidence.** One earcon for every insight type, and the 150 ms merge
//! window, follow RFC-0009 §3 and RFC-0007 §2 amendment 1 (ED-02). Both are proposals
//! without study evidence (INFER), experimental until the listening check (HP-21).

use serde_json::Value;
use sonarithm_core::engine::{
    Annotation, CompileContext, CompileError, ContextProvider, SpecFragment,
};
use sonarithm_core::score::{
    Earcon, EarconKind, InstrumentRef, MarkerKind, Score, ScoreEvent, ScoreTrack, Speech, TrackRole,
};
use sonarithm_core::{RowRef, Seconds, TrackId};
use sonarithm_data::DataBundle;

use crate::engine::{DETECTORS, ENGINE};

/// The cue track's ID.
pub const INSIGHT_TRACK: &str = "echometric.insights";

/// Cues closer than this merge into one (RFC-0009 §3, after RFC-0007 §2 amendment 1: the
/// ED-02 earcon length; a proposal, INFER).
pub const MERGE_WINDOW: Seconds = Seconds(0.150);

/// How cues are delivered (`analysis.cue`, RFC-0001 §8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Delivery {
    /// `E-LANDMARK` earcons (the default).
    Earcon,
    /// The labels, spoken.
    Speech,
}

/// One cue: when, and every insight it stands for.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Cue {
    /// When it plays: the first merged insight's time.
    pub t: Seconds,
    /// The text equivalent of each insight, in time order (its label).
    pub labels: Vec<String>,
    /// The first row of each insight.
    pub rows: Vec<RowRef>,
}

/// What the spec asks for: `None` when it names none of ECHOMETRIC's detectors, or asks
/// for no cues.
fn delivery(spec: &Value) -> Option<Delivery> {
    let analysis = spec.get("analysis")?;
    let detects = analysis
        .get("detect")?
        .as_array()?
        .iter()
        .any(|d| d.as_str().is_some_and(|d| DETECTORS.contains(&d)));
    if !detects {
        return None;
    }
    match analysis.get("cue").and_then(Value::as_str) {
        None | Some("earcon") => Some(Delivery::Earcon),
        Some("speech") => Some(Delivery::Speech),
        _ => None,
    }
}

/// The cues of `score`'s insight markers, in time order, with insights closer than
/// [`MERGE_WINDOW`] merged into the first one's cue.
#[must_use]
pub fn cues(score: &Score) -> Vec<Cue> {
    let mut merged: Vec<Cue> = Vec::new();
    for marker in score
        .markers
        .iter()
        .filter(|m| m.kind == MarkerKind::Insight)
    {
        let row = marker.src.map(|range| RowRef {
            table: range.table,
            generation: range.generation,
            row: range.start,
        });
        match merged.last_mut() {
            Some(last) if marker.t.0 - last.t.0 < MERGE_WINDOW.0 => {
                last.labels.push(marker.label.clone());
                last.rows.extend(row);
            }
            _ => merged.push(Cue {
                t: marker.t,
                labels: vec![marker.label.clone()],
                rows: row.into_iter().collect(),
            }),
        }
    }
    merged
}

/// The text log of the cues (A11Y-24): one line per cue, with its time in seconds and every
/// insight it stands for, such as `2.000 s: maximum, change point`.
#[must_use]
pub fn cue_log(cues: &[Cue]) -> Vec<String> {
    cues.iter()
        .map(|cue| format!("{:.3} s: {}", cue.t.0, cue.labels.join(", ")))
        .collect()
}

/// The `echometric.insights` context provider.
pub(crate) struct InsightCues;

impl ContextProvider<DataBundle> for InsightCues {
    fn context_tracks(
        &self,
        spec: &SpecFragment,
        score: &Score,
        _data: &DataBundle,
        _annotations: &[Annotation],
        _cx: &mut CompileContext,
    ) -> Result<Vec<ScoreTrack>, CompileError> {
        let spec: Value = spec.parse()?;
        let Some(delivery) = delivery(&spec) else {
            return Ok(Vec::new());
        };
        let found = cues(score);
        if found.is_empty() {
            return Ok(Vec::new());
        }
        let (role, instrument) = match delivery {
            Delivery::Earcon => (TrackRole::Earcon, "sine"),
            Delivery::Speech => (TrackRole::Speech, "speech"),
        };
        let mut track = ScoreTrack::new(
            TrackId::new(INSIGHT_TRACK),
            role,
            ENGINE,
            InstrumentRef(instrument.to_owned()),
        );
        for cue in found {
            let event = match delivery {
                Delivery::Earcon => {
                    let mut earcon = Earcon::new(cue.t, EarconKind::Landmark);
                    // The first insight's row; `cue_log` names them all.
                    earcon.src = cue.rows.first().copied();
                    ScoreEvent::Earcon(earcon)
                }
                Delivery::Speech => {
                    let mut speech = Speech::new(cue.t, cue.labels.join(", "));
                    speech.src = cue.rows.first().copied();
                    ScoreEvent::Speech(speech)
                }
            };
            track.events.push(event);
        }
        Ok(vec![track])
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use sonarithm_core::ids::{Generation, RowRange, TableId};
    use sonarithm_core::score::{Marker, MarkerKind, Mode, Score, ScoreHeader, SpecVersion};

    use super::*;

    fn score(times: &[(f64, &str)]) -> Score {
        let mut score = Score::new(ScoreHeader::new(SpecVersion::V0_1, Mode::Analysis, 0));
        for (i, &(t, label)) in (0_u64..).zip(times) {
            let mut marker = Marker::new(Seconds(t), MarkerKind::Insight, label);
            marker.src = Some(RowRange {
                table: TableId(1),
                generation: Generation(0),
                start: i * 10,
                end: i * 10 + 1,
            });
            score.markers.push(marker);
        }
        score
    }

    /// RFC-0009 §3: insights closer than 150 ms share one cue at the first one's time, and
    /// the text log still names every one (A11Y-24).
    #[test]
    fn a11y_24_merged_cues_name_every_insight() {
        let found = cues(&score(&[
            (1.0, "maximum"),
            (1.1, "change point"),
            (2.0, "outlier"),
        ]));
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].t, Seconds(1.0));
        assert_eq!(found[0].labels, ["maximum", "change point"]);
        assert_eq!(found[0].rows.len(), 2);
        assert_eq!(
            cue_log(&found),
            ["1.000 s: maximum, change point", "2.000 s: outlier"]
        );
    }

    /// RFC-0009 §3: `analysis.cue` chooses earcons (the default) or speech, and only when
    /// the spec names one of ECHOMETRIC's detectors.
    #[test]
    fn rfc_0009_the_cue_follows_analysis_cue() {
        let with = |analysis: Value| json!({ "analysis": analysis });
        assert_eq!(
            delivery(&with(json!({ "detect": ["extrema"] }))),
            Some(Delivery::Earcon)
        );
        assert_eq!(
            delivery(&with(json!({ "detect": ["outliers"], "cue": "speech" }))),
            Some(Delivery::Speech)
        );
        assert_eq!(
            delivery(&with(json!({ "detect": ["extrema"], "cue": "none" }))),
            None
        );
        assert_eq!(
            delivery(&with(json!({ "detect": ["critical-points"] }))),
            None,
            "CURVASONA's detector is cued by curvasona.cues"
        );
    }
}
