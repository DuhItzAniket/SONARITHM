// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Instruments a Score names that nothing plays (`SNR-RENDER-001`). A plan plays the mallet
//! for them, so a caller that writes a file, or plays with nobody to tell, checks here first
//! and refuses (ADR-0014 amendment 2026-12-26); the app's live playback tells the listener.

use std::collections::BTreeSet;
use std::fmt;

use sonarithm_core::diagnostic::Severity;
use sonarithm_core::{Diagnostic, Score, ScoreEvent, TrackId};

use super::{Bus, ExternalInstruments, Instrument};
use crate::codes;

/// How many close names a message suggests at most.
const SUGGESTIONS: usize = 3;

/// An instrument name that is neither a built-in preset nor a prepared instrument.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct UnknownInstrument {
    /// The track that names it.
    pub track: TrackId,
    /// The name as written.
    pub name: String,
    /// The closest names that exist, nearest first and then alphabetical; empty when none
    /// is close.
    pub closest: Vec<String>,
    /// Every name that exists, in alphabetical order.
    pub known: Vec<String>,
    /// Whether the spec defines the name, but a note's own timbre names it: only a whole
    /// track plays a defined instrument.
    pub track_only: bool,
}

impl UnknownInstrument {
    /// The refusal as an error diagnostic, for a caller that will not play another
    /// instrument in its place.
    #[must_use]
    pub fn refusal(&self) -> Diagnostic {
        Diagnostic::new(&codes::UNKNOWN_INSTRUMENT, self.to_string()).with_severity(Severity::Error)
    }
}

impl fmt::Display for UnknownInstrument {
    /// "Track `v` names the instrument `sqaure`, which does not exist. The closest name is
    /// `square`."
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.track_only {
            return write!(
                f,
                "Track `{}` names `{}` as a `timbre` value, which only a built-in preset can be. \
                 Name it as the track's `instrument` instead.",
                self.track, self.name
            );
        }
        write!(
            f,
            "Track `{}` names the instrument `{}`, which does not exist. ",
            self.track, self.name
        )?;
        let list = |names: &[String]| {
            let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
            quoted.join(", ")
        };
        match self.closest.as_slice() {
            [] => write!(f, "The instruments are {}.", list(&self.known)),
            [one] => write!(f, "The closest name is `{one}`."),
            several => write!(f, "The closest names are {}.", list(several)),
        }
    }
}

/// The instruments `score` names that neither a built-in preset nor `instruments` plays, in
/// track order and once per track and name. Speech tracks, which a plan skips, are not
/// checked. A note's preset names a built-in preset only, as in a plan (C04-T04).
#[must_use]
pub fn unknown_instruments(
    score: &Score,
    instruments: &ExternalInstruments,
) -> Vec<UnknownInstrument> {
    let mut unknown = Vec::new();
    for track in &score.tracks {
        if Bus::for_role(track.role).is_none() {
            continue;
        }
        let mut seen = BTreeSet::new();
        let name = track.instrument.0.as_str();
        if Instrument::from_name(name).is_none() && instruments.get(name).is_none() {
            seen.insert(name);
            unknown.push(describe(&track.id, name, instruments.names()));
        }
        for event in &track.events {
            let ScoreEvent::Note(note) = event else {
                continue;
            };
            let Some(preset) = &note.timbre.preset else {
                continue;
            };
            let name = preset.0.as_str();
            if Instrument::from_name(name).is_none() && seen.insert(name) {
                let mut found = describe(&track.id, name, std::iter::empty());
                found.track_only = instruments.get(name).is_some();
                unknown.push(found);
            }
        }
    }
    unknown
}

/// `name` with the names it may mean: the presets and `defined`. The click is left out,
/// because it ignores pitch (SDR-16).
fn describe<'a>(
    track: &TrackId,
    name: &str,
    defined: impl Iterator<Item = &'a str>,
) -> UnknownInstrument {
    let known: BTreeSet<&str> = Instrument::ALL
        .into_iter()
        .filter(|instrument| *instrument != Instrument::Click)
        .map(Instrument::name)
        .chain(defined)
        .collect();
    let mut ranked: Vec<(usize, &str)> = known
        .iter()
        .filter_map(|candidate| closeness(name, candidate).map(|rank| (rank, *candidate)))
        .collect();
    ranked.sort_unstable();
    UnknownInstrument {
        track: track.clone(),
        name: name.to_owned(),
        closest: ranked
            .into_iter()
            .take(SUGGESTIONS)
            .map(|(_, candidate)| candidate.to_owned())
            .collect(),
        known: known.into_iter().map(str::to_owned).collect(),
        track_only: false,
    }
}

/// How close `candidate` is to `name`, ignoring ASCII case: the number of edits, at most a
/// third of the name's letters (but at least one), or 1 when one contains the other, as
/// `sawtooth` contains `saw`. `None` when it is not close.
fn closeness(name: &str, candidate: &str) -> Option<usize> {
    /// Longer names are typed text, not a slip: they get the full list, and cost no more.
    const LONGEST: usize = 64;
    /// The shortest name that counts as part of another.
    const PART: usize = 3;
    let name = name.to_ascii_lowercase();
    let candidate = candidate.to_ascii_lowercase();
    let length = name.chars().count();
    if length > LONGEST {
        return None;
    }
    let edits = edits(&name, &candidate);
    if edits <= (length / 3).max(1) {
        return Some(edits);
    }
    let contains = (length >= PART && candidate.contains(&name))
        || (candidate.chars().count() >= PART && name.contains(&candidate));
    contains.then_some(1)
}

/// The edit distance of two names, where swapping two neighbouring letters is one edit
/// (optimal string alignment).
fn edits(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut before: Vec<usize> = Vec::new();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, &x) in a.iter().enumerate() {
        let mut row = vec![i + 1];
        for (j, &y) in b.iter().enumerate() {
            let mut best = (previous[j] + usize::from(x != y))
                .min(previous[j + 1] + 1)
                .min(row[j] + 1);
            if i > 0 && j > 0 && x == b[j - 1] && a[i - 1] == y {
                best = best.min(before[j - 1] + 1);
            }
            row.push(best);
        }
        before = std::mem::replace(&mut previous, row);
    }
    previous[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closest(name: &str) -> Vec<String> {
        describe(&TrackId::new("t"), name, ["piano"].into_iter()).closest
    }

    #[test]
    fn a_slip_suggests_the_name_it_meant() {
        assert_eq!(closest("sqaure"), ["square"]);
        assert_eq!(closest("Square"), ["square"]);
        assert_eq!(closest("sawtooth"), ["saw"]);
        assert_eq!(closest("clarinet"), ["clarinet-like"]);
        assert_eq!(closest("pad"), ["soft-pad"]);
        assert_eq!(closest("pianno"), ["piano"], "a spec's own instrument");
    }

    /// Nearest first, then alphabetical, whatever order the names came in.
    #[test]
    fn suggestions_are_ordered_and_limited() {
        let track = TrackId::new("t");
        let names = ["bella", "bells", "belly", "belle", "bell"];
        let forward = describe(&track, "bel", names.into_iter());
        let backward = describe(&track, "bel", names.into_iter().rev());
        assert_eq!(forward, backward);
        assert_eq!(forward.closest, ["bell", "bella", "belle"]);
    }

    #[test]
    fn a_name_near_nothing_lists_every_instrument_in_order() {
        let unknown = describe(&TrackId::new("v"), "theremin", std::iter::empty());
        assert!(unknown.closest.is_empty(), "{:?}", unknown.closest);
        assert_eq!(
            unknown.to_string(),
            "Track `v` names the instrument `theremin`, which does not exist. The instruments \
             are `clarinet-like`, `mallet`, `saw`, `sine`, `soft-pad`, `square`, `triangle`."
        );
        assert!(
            describe(&TrackId::new("v"), "", std::iter::empty())
                .closest
                .is_empty()
        );
    }

    #[test]
    fn edits_count_a_swap_once() {
        assert_eq!(edits("sqaure", "square"), 1);
        assert_eq!(edits("", "saw"), 3);
        assert_eq!(edits("sine", "sine"), 0);
        assert_eq!(edits("sin", "saw"), 2);
    }
}
