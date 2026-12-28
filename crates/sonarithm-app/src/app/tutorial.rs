// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The tutorial's project (B07-T01; ADR-0017 "The tutorial"): data and a spec that are built
//! into the app, or made from a seed for a round of practice, opened as a project is. It is
//! not the person's work: while
//! [`ProjectState::tutorial`](super::projects::ProjectState) is set it is never autosaved,
//! offered after a crash or asked about.

use std::borrow::Cow;

use serde_json::json;
use sonarithm_audaxis::announce::Announcement;
use sonarithm_core::engine::TrackRng;
use sonarithm_core::{TableId, TrackId};
use sonarithm_data::{BundleId, Format, ReadOptions, read_bytes};
use sonarithm_i18n::Args;

use super::App;
use crate::codes;
use crate::ipc::{IpcError, Reply, TutorialData};
use crate::project::{Opened, Project, ProjectDataset};

/// The ID the built-in specs read their dataset by.
const DATASET: &str = "d1";

/// The table of `data`, as JSON, and its spec.
fn files(data: TutorialData) -> (Cow<'static, [u8]>, Cow<'static, str>) {
    match data {
        TutorialData::Year => (
            Cow::Borrowed(include_bytes!("../../tutorial/year.json")),
            Cow::Borrowed(include_str!("../../tutorial/year.spec.json")),
        ),
        TutorialData::Practice { seed } => {
            let rows: Vec<_> = (1_u32..)
                .zip(practice_year(seed))
                .map(|(month, temperature)| json!({ "month": month, "temperature": temperature }))
                .collect();
            // The seed is in the spec, so a round can be replayed (SDR-02).
            let spec = include_str!("../../tutorial/practice.spec.json").replacen(
                "\"seed\": 0",
                &format!("\"seed\": {seed}"),
                1,
            );
            (
                Cow::Owned(serde_json::Value::from(rows).to_string().into_bytes()),
                Cow::Owned(spec),
            )
        }
    }
}

/// The warmest temperature of a round is one of these, and the first and last months are
/// below seven degrees, so that there is always a clear rise and fall within 0 to 30.
const WARMEST: std::ops::RangeInclusive<u32> = 18..=30;
const COLD: u32 = 7;

/// Twelve whole degrees made from `seed`: they rise to one warmest month and fall after it.
/// The warmest month is in the first, the middle or the last four, each as often, and never
/// the first or the last month. Rounds of neighbouring seeds have nothing in common, because
/// the stream hashes its seed (ADR-0017 "The tutorial").
fn practice_year(seed: u32) -> Vec<u32> {
    let mut rng = TrackRng::new(u64::from(seed), &TrackId::new("tutorial.practice"));
    let mut below = |n: u32| u32::try_from(rng.next_u64() % u64::from(n)).unwrap_or(0);
    // Months before the warmest one: 1 to 3, 4 to 7, or 8 to 10.
    let before = match below(3) {
        0 => 1 + below(3),
        1 => 4 + below(4),
        _ => 8 + below(3),
    };
    let top = WARMEST.start() + below(WARMEST.end() - WARMEST.start() + 1);
    // `steps` different temperatures below `top`, ascending. The coldest is below `COLD`, and
    // there are at least eleven whole degrees between the two for at most nine others.
    let mut slope = |steps: u32| {
        let coldest = below(COLD);
        let mut between: Vec<u32> = (coldest + 1..top).collect();
        let mut chosen = vec![coldest];
        for _ in 1..steps {
            let count = u32::try_from(between.len()).unwrap_or(1).max(1);
            chosen.push(between.swap_remove(below(count) as usize));
        }
        chosen.sort_unstable();
        chosen
    };
    let mut year = slope(before);
    let fall = slope(11 - before);
    year.push(top);
    year.extend(fall.into_iter().rev());
    year
}

impl App {
    /// `tutorial_open`: replaces the session with the tutorial's project. Everything that can
    /// fail comes first, so a failure leaves the session and its autosaves as they were.
    pub(super) fn tutorial_open(&mut self, data: TutorialData) -> Result<Reply, IpcError> {
        let (table, spec) = files(data);
        let options = ReadOptions::new().with_ids(BundleId(1), TableId(1));
        let loaded = read_bytes(&table, Format::Json, "tutorial.json", &options)
            .map_err(|err| IpcError::from_diagnostic(&err.to_diagnostic()))?;
        let table = loaded.bundle.primary().cloned().ok_or_else(|| {
            IpcError::new(&codes::BAD_REQUEST, "The tutorial's data has no table.")
        })?;
        let name = self
            .localizer
            .as_ref()
            .and_then(|l| l.format("tutorial-data-year", &Args::new()).ok())
            .unwrap_or_else(|| "Made-up temperatures".to_owned());
        let project = Project {
            name: super::projects::UNTITLED.to_owned(),
            specs: vec![("main".to_owned(), spec.into_owned())],
            active_spec: "main".to_owned(),
            datasets: vec![ProjectDataset::embedded(
                DATASET,
                &name,
                table,
                String::new(),
            )],
            ..Project::default()
        };
        let opened = Opened {
            project,
            warnings: Vec::new(),
        };
        self.load_project(opened, None, &[1]);
        self.project.tutorial = true;
        Ok(self.project_summary())
    }

    /// Says that an edit has made the tutorial's project the person's work: from now on it is
    /// asked about when it is replaced or the window closes.
    pub(super) fn announce_own_tutorial(&self) {
        if let Some(text) = self
            .localizer
            .as_ref()
            .and_then(|l| l.format("tutorial-own", &Args::new()).ok())
        {
            self.transport
                .announce(Announcement::status(text.clone(), text));
        }
    }

    /// Closes the tutorial's project before the person's own data comes in, so that none of
    /// it gets into their project. Nothing happens when the session is not the tutorial's.
    /// Call it once nothing can fail any more. A dataset number taken before it stays free.
    pub(super) fn leave_tutorial(&mut self) {
        if !self.project.tutorial {
            return;
        }
        let next = self.next_dataset;
        self.project_new();
        self.next_dataset = next;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use serde_json::Value;

    use super::*;
    use crate::ipc::Event;
    use crate::testing::TempDir;
    use crate::{AppConfig, AudioOutput, CollectingSink};

    /// The month with the warmest temperature, from 0.
    fn warmest(year: &[u32]) -> usize {
        let top = year.iter().max().unwrap();
        year.iter().position(|t| t == top).unwrap()
    }

    #[test]
    fn b07_t01_a_round_has_one_rise_and_one_fall_in_the_range() {
        let mut parts = [0_u32; 3];
        let mut seen = BTreeSet::new();
        for seed in (0..3000).chain([u32::MAX - 1, u32::MAX]) {
            let year = practice_year(seed);
            assert_eq!(year.len(), 12, "{seed}");
            let top = warmest(&year);
            assert!((1..=10).contains(&top), "{seed}: {year:?}");
            assert!(year[..=top].is_sorted_by(|a, b| a < b), "{seed}: {year:?}");
            assert!(year[top..].is_sorted_by(|a, b| a > b), "{seed}: {year:?}");
            assert!(WARMEST.contains(&year[top]), "{seed}: {year:?}");
            parts[top / 4] += 1;
            seen.extend(year);
        }
        // Start, middle and end are each about as often right.
        assert!(parts.iter().all(|n| (900..=1100).contains(n)), "{parts:?}");
        // Every temperature of the range can come, the ends too.
        assert_eq!(seen, (0..=30).collect());
    }

    #[test]
    fn sdr_02_the_same_seed_gives_the_same_round() {
        for seed in [0, 7, u32::MAX] {
            assert_eq!(practice_year(seed), practice_year(seed));
        }
        // The rounds that ADR-0017 promises on every computer.
        assert_eq!(
            practice_year(7),
            [3, 6, 7, 12, 13, 14, 17, 19, 16, 11, 9, 5]
        );
    }

    /// The UI adds 1 for each further round.
    #[test]
    fn b07_t01_ten_rounds_in_a_row_do_not_resemble_each_other() {
        for first in [0, 1, 7, 1000, 123_456_789, 4_000_000_000] {
            let rounds: Vec<Vec<u32>> = (first..first + 10).map(practice_year).collect();
            for (i, a) in rounds.iter().enumerate() {
                for b in &rounds[i + 1..] {
                    let apart: u32 = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).sum();
                    assert!(
                        warmest(a) != warmest(b) || apart >= 12,
                        "from {first}: {a:?} and {b:?}"
                    );
                }
            }
            let tops: BTreeSet<usize> = rounds.iter().map(|year| warmest(year)).collect();
            assert!(tops.len() >= 5, "from {first}: {tops:?}");
            let parts: BTreeSet<usize> = tops.iter().map(|top| top / 4).collect();
            assert_eq!(parts.len(), 3, "from {first}: {tops:?}");
        }
    }

    /// 0 and 30 are the ends of the pitch range, and in it: nothing says that they are
    /// clamped or outside.
    #[test]
    fn b07_t01_the_ends_of_the_range_are_values_like_any_other() {
        let seed = (0..3000)
            .find(|seed| {
                let year = practice_year(*seed);
                year.contains(&0) && year.contains(&30)
            })
            .unwrap();
        let dir = TempDir::new("tutorial-ends");
        let sink = CollectingSink::new();
        let config = AppConfig::new(dir.path().join("config"))
            .with_audio(AudioOutput::null())
            .with_data_dir(dir.path().join("data"));
        let mut app = App::new(config, Arc::new(sink.clone())).unwrap();
        let mut ok = |request: Value| app.dispatch_json(&request.to_string()).unwrap();
        ok(
            json!({ "command": "tutorial_open", "args": { "data": { "practice": { "seed": seed } } } }),
        );
        let report = ok(json!({ "command": "compile" }));
        assert_eq!(report["ok"], true, "{report}");
        assert_eq!(report["counts"]["warnings"], 0, "{report}");
        let texts = || -> Vec<String> {
            let events = sink.events();
            let said = events.into_iter().filter_map(|event| match event {
                Event::Announcement(info) => Some(info.speech),
                _ => None,
            });
            said.collect()
        };
        // From the dataset down to the first point.
        for _ in 0..3 {
            ok(json!({ "command": "nav_move", "args": { "verb": { "verb": "into" } } }));
        }
        // The announcements come from the control thread.
        for (verb, value) in [("minimum", "0 degrees"), ("maximum", "30 degrees")] {
            let before = texts().len();
            let moved = ok(json!({ "command": "nav_move", "args": { "verb": { "verb": verb } } }));
            assert_eq!(moved["outcome"], "moved", "{moved}");
            let start = Instant::now();
            while !texts()
                .iter()
                .skip(before)
                .any(|text| text.starts_with(value))
            {
                assert!(
                    start.elapsed() < Duration::from_secs(5),
                    "{verb}: {:?}",
                    texts()
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        let mut said = texts();
        said.push(report["diagnostics"].to_string());
        for text in said {
            for word in ["outside", "clamp", "out of range", "off-scale"] {
                assert!(!text.to_lowercase().contains(word), "{word}: {text}");
            }
        }
    }
}
