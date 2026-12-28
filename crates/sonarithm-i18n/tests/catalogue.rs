// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The catalogues are complete and consistent: every file is embedded, every catalogue
//! loads, every locale has the source locale's messages, every message renders with the
//! sample arguments, and the unit table and the unit messages match (NFR-09).

#![allow(
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use fluent_syntax::ast::Entry;
use sonarithm_i18n::{
    Args, CATALOGUE_LOCALES, I18nError, Localizer, Number, NumberOptions, SOURCE_LOCALE,
    UNIT_MESSAGES, UnitStyle, catalogue_files,
};

fn locale_dir(locale: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("locales")
        .join(locale)
}

/// The message IDs (not terms) of a locale's catalogue, sorted.
fn message_ids(locale: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for (file, source) in catalogue_files(locale).unwrap_or_default() {
        let resource = fluent_syntax::parser::parse(*source)
            .unwrap_or_else(|(_, errors)| panic!("{locale}/{file}: {errors:?}"));
        for entry in resource.body {
            if let Entry::Message(message) = entry {
                ids.insert(message.id.name.to_owned());
            }
        }
    }
    ids
}

/// Arguments that cover every variable the catalogues use. A new variable needs a sample
/// here, so every message is rendered by these tests.
#[expect(
    clippy::too_many_lines,
    reason = "one sample value per catalogue variable"
)]
fn sample_args(style: UnitStyle) -> Args {
    Args::new()
        .number_with("value", Number::with_options(28.7, NumberOptions::fixed(1)))
        .text("style", style.selector())
        .number("count", 3.0)
        .text("message", "A warning.")
        .number("index", 2.0)
        .number("total", 5.0)
        .number("position", 2.0)
        // Descriptions (C05-T05): selectors, then values that come worded.
        .text("title", "41")
        .text("length", "42")
        .text("experiment", "other")
        .text("qualified", "yes")
        .text("tones", "43")
        .text("glides", "44")
        .text("sounds", "45")
        .text("channel", "pitch")
        .number("of", 10.0)
        .number("values", 10.0)
        .text("heard", "46")
        .text("mean", "47")
        .text("median", "48")
        .text("spread", "49")
        .text("direction", "rising")
        .text("start", "50")
        .text("what", "51")
        .text("op", "filter")
        .number("rowsBefore", 20.0)
        .number("rowsAfter", 12.0)
        // The correction view (C02-T11).
        .number("shown", 4.0)
        .number("applies", 3.0)
        .number("rows", 12.0)
        .number("row", 3.0)
        // Find in the table (keyboard §5.18).
        .text("where", "field")
        .text("wrapped", "forward")
        .number("speed", 1.5)
        .number("conflicts", 1.0)
        .number("duplicates", 0.0)
        .text("point", "29")
        .text("next", "30")
        .text("unit", "furlongs")
        // Data arguments have no letters, so the pseudo-locale test sees only catalogue
        // text; selectors fall back to their default variant.
        .text("text", "12.5")
        .text("first", "1")
        .text("rest", "2")
        .text("from", "3")
        .text("to", "4")
        .text("qualifier", "5")
        .number("confidence", 0.82)
        .text("key", "↓")
        .text("kind", "point")
        .text("stream", "6")
        .text("detail", "7")
        .text("class", "cv_estimate")
        .text("share", "all")
        .text("mix", "8")
        .text("x", "9")
        .text("axis", "x")
        // A translated axis name (the calibration dialog, C02-T10).
        .text("axisLabel", "28")
        .text("included", "yes")
        .text("edge", "last")
        .text("reason", "one-series")
        // The query menu's statistics (C05-T06).
        .text("statistic", "mean")
        .text("ties", "28")
        .number("others", 2.0)
        .number("missing", 2.0)
        .number("points", 146.0)
        .number("exact", 0.0)
        .number("calibrated", 0.0)
        .number("estimated", 146.0)
        .number("hours", 14.0)
        .number("minutes", 2.0)
        .number("seconds", 11.0)
        .text("date", "6")
        .number("year", 5_881_580.0)
        .text("era", "bc")
        .text("time", "7")
        .text("field", "8")
        // Columns whose numbers could be read two ways (F-254).
        .number("more", 2.0)
        .text("series", "9")
        .text("range", "10")
        .number("low", 400.0)
        .number("high", 1400.0)
        .text("polarity", "positive")
        .text("mode", "analysis")
        .text("ticks", "yes")
        .text("reference", "yes")
        .text("name", "11")
        // The open data (B05-T09): a list of file names.
        .text("names", "29")
        .text("current", "yes")
        .text("saved", "yes")
        .text("state", "on")
        .text("side", "above")
        .text("stream", "13")
        .text("event", "14")
        .text("problem", "17")
        .text("before", "yes")
        .text("lifted", "yes")
        .text("better", "yes")
        .text("condition", "15")
        .text("device", "16")
        .text("paused", "yes")
        // Functions (function.ftl): the label is a catalogue message, the rest data.
        .text("label", "19")
        .text("y", "20")
        .text("end", "21")
        .text("expr", "22")
        .text("min", "23")
        .text("max", "24")
        .text("grid", "25")
        .text("gap", "26")
        .text("counts", "26")
        .text("found", "40")
        .text("summary", "37")
        .text("why", "not-searched")
        // Help and Find (keyboard §5.17, §5.18): the key is data.
        .text("place", "38")
        .number("limit", 2.0)
        .text("primary", "39")
        .text("step", "27")
        // The audification calculator's spoken summary (C03-T08b).
        .number("k", 2200.0)
        .number("audibleLow", 40.0)
        .number("audibleHigh", 20000.0)
        // The chart explorer toggles (B03-T09).
        .text("modality", "speech")
        .text("way", "sound")
        .text("project", "yes")
        // Profiles (B05-T10): a setting and its value are catalogue text.
        .text("setting", "41")
        .text("actual", "42")
        .text("by", "you")
        .text("speech", "off")
        .text("says", "higher")
        .text("copied", "yes")
        .text("file", "43")
        .text("on", "yes")
        // The musical settings of the inspector (C04-T09).
        .number("pitches", 9.0)
        .number("percent", 15.0)
        .number("cents", 165.0)
        .text("sharp", "44")
        .text("flat", "45")
        // Mode changes (B05-T06).
        .text("quantized", "yes")
        .text("verbosity", "verbose")
        // The query answers (B03-T09).
        .text("span", "19")
        // Preferences › Keyboard (B03-T09).
        .text("keys", "20")
        // The tutorial (tutorial.ftl): the keys are data.
        .text("play", "41")
        .text("stop", "42")
        .number("month", 7.0)
        .number("was", 21.0)
        .number("said", 18.0)
        .number("round", 2.0)
        .number("rounds", 5.0)
        .text("explorer", "43")
        .text("rule", "reserved")
        // Mapping suggestions (suggest.ftl, C05-T09): rule IDs and a concept are data.
        .text("rules", "41")
        .text("concept", "42")
        .number("votesUp", 9.0)
        .number("votesDown", 8.0)
        .number("votesNone", 2.0)
        .text("other", "21")
        // Applying k to a track (C03-T08c): the track id is data.
        .text("track", "31")
        // The spec editor (B05-T03).
        .number("errors", 2.0)
        .number("warnings", 1.0)
        .number("notes", 4.0)
        .text("severity", "23")
        .number("line", 4.0)
        .number("column", 12.0)
        // `label` is shared with the function messages above.
        .text("cause", "24")
        .text("duration", "25")
        // The export dialog (B05-T05).
        .text("rate", "23")
        .text("loudness", "24")
        .text("cues", "25")
        // Live streams (B06-T06): the target and topic are data.
        .text("transport", "websocket")
        .text("target", "28")
        .text("topic", "29")
        .text("connection", "connected")
        .text("notices", "active")
        .number("received", 1234.0)
        .number("invalid", 2.0)
        // A network file's host is data; a failed control names its action (B06-T06 review).
        .text("host", "30")
        .text("action", "pause")
        // Choose what to hear: whether it replaces a spec.
        .text("replaces", "yes")
        .text("audify", "yes")
        .text("at", "4")
        .text("restored", "yes")
        // Notices about the settings: the command names come from the catalogue.
        .text("kept", "yes")
        .text("commands", "32")
}

#[test]
fn every_catalogue_file_is_embedded() {
    for locale in CATALOGUE_LOCALES {
        let on_disk: BTreeSet<String> = std::fs::read_dir(locale_dir(locale))
            .unwrap_or_else(|e| panic!("{locale}: {e}"))
            .map(|entry| entry.map(|e| e.file_name().to_string_lossy().into_owned()))
            .collect::<Result<_, _>>()
            .unwrap_or_else(|e| panic!("{locale}: {e}"));
        let embedded: BTreeSet<String> = catalogue_files(locale)
            .unwrap_or_default()
            .iter()
            .map(|(file, _)| (*file).to_owned())
            .collect();
        assert_eq!(on_disk, embedded, "{locale}: embed every .ftl file");
    }
}

/// No catalogue line holds a tab, a trailing space or a run of spaces after its
/// indentation: the marks a lost `\` line continuation leaves when a file is written
/// through a shell heredoc. Indentation itself (continuation lines, attributes) is allowed.
#[test]
fn catalogue_lines_have_no_tabs_or_runs_of_spaces() {
    let mut broken = Vec::new();
    for locale in CATALOGUE_LOCALES {
        for (file, source) in catalogue_files(locale).unwrap_or_default() {
            for (number, line) in source.lines().enumerate() {
                let text = line.trim_start_matches(' ');
                if line.contains('\t') || text.contains("  ") || text.ends_with(' ') {
                    broken.push(format!("{locale}/{file}:{}", number + 1));
                }
            }
        }
    }
    assert!(broken.is_empty(), "fix the spacing at {broken:?}");
}

#[test]
fn nfr_09_every_catalogue_loads() {
    for locale in CATALOGUE_LOCALES {
        let localizer = Localizer::new(locale).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(localizer.catalogue(), *locale);
    }
}

#[test]
fn nfr_09_every_locale_has_the_source_messages() {
    let source = message_ids(SOURCE_LOCALE);
    assert!(!source.is_empty());
    for locale in CATALOGUE_LOCALES {
        assert_eq!(
            message_ids(locale),
            source,
            "{locale} differs from {SOURCE_LOCALE}"
        );
    }
}

#[test]
fn nfr_09_every_message_renders_with_the_sample_arguments() {
    for locale in CATALOGUE_LOCALES {
        let localizer = Localizer::new(locale).unwrap_or_else(|e| panic!("{e}"));
        for id in message_ids(locale) {
            for style in [UnitStyle::Symbol, UnitStyle::Terse, UnitStyle::Verbose] {
                let text = localizer
                    .format(&id, &sample_args(style))
                    .unwrap_or_else(|e| panic!("{locale} {id}: {e}"));
                assert!(!text.trim().is_empty(), "{locale} {id} is empty");
            }
        }
    }
}

#[test]
fn unit_table_and_unit_messages_match() {
    let table: BTreeSet<&str> = UNIT_MESSAGES.iter().map(|(_, _, id)| *id).collect();
    assert_eq!(
        table.len(),
        UNIT_MESSAGES.len(),
        "one table row per message"
    );
    let ids = UNIT_MESSAGES
        .iter()
        .map(|(_, _, id)| *id)
        .collect::<Vec<_>>();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(ids, sorted, "UNIT_MESSAGES is sorted by message ID");

    let catalogue: BTreeSet<String> = message_ids(SOURCE_LOCALE)
        .into_iter()
        .filter(|id| id.starts_with("unit-") && id != "unit-other")
        .collect();
    let table: BTreeSet<String> = table.into_iter().map(str::to_owned).collect();
    assert_eq!(
        table, catalogue,
        "every unit message has a table row, and back"
    );
}

#[test]
fn a11y_12_unit_styles_differ_where_the_symbol_is_not_a_word() {
    // Speech never reads a symbol (keyboard-and-navigation §8.1): the verbose form is
    // always a name, so it differs from the symbol form for every known unit.
    let localizer = Localizer::new(SOURCE_LOCALE).unwrap_or_else(|e| panic!("{e}"));
    for (_, _, id) in UNIT_MESSAGES {
        let render = |style: UnitStyle| {
            localizer
                .format(id, &sample_args(style))
                .unwrap_or_else(|e| panic!("{id}: {e}"))
        };
        assert_ne!(
            render(UnitStyle::Symbol),
            render(UnitStyle::Verbose),
            "{id}"
        );
    }
}

#[test]
fn errors_are_returned_not_rendered() {
    let localizer = Localizer::new(SOURCE_LOCALE).unwrap_or_else(|e| panic!("{e}"));
    assert!(matches!(
        localizer.format("no-such-message", &Args::new()),
        Err(I18nError::MissingMessage { .. })
    ));
    assert!(matches!(
        localizer.format("common-position", &Args::new().number("index", 1.0)),
        Err(I18nError::Format { .. })
    ));
    assert!(matches!(
        localizer.format("common-number", &Args::new().number("value", f64::NAN)),
        Err(I18nError::NonFinite { .. })
    ));
    assert!(matches!(
        Localizer::new("not a locale"),
        Err(I18nError::InvalidLocale(_))
    ));
}
