// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The wording of a [`FactList`]: one catalogue message per line (`describe.ftl`).

use std::fmt;

use serde::Serialize;
use sonarithm_core::provenance::ProvenanceClass;
use sonarithm_i18n::{
    Args, DateLength, DatePattern, I18nError, Localizer, Number, NumberOptions, UnitRef, UnitStyle,
};

use super::facts::{Fact, FactKind, FactList, Level, Qualifier, Quantity, QuantityKind};

/// A text description of a sonification: one sentence per line, readable by a screen reader
/// in order. The same facts and the same locale always give the same text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Description {
    /// L1: what is encoded and how.
    pub l1: Vec<String>,
    /// L2: statistics and trends of the data.
    pub l2: Vec<String>,
}

impl Description {
    /// A description of the given lines.
    #[must_use]
    pub const fn new(l1: Vec<String>, l2: Vec<String>) -> Self {
        Self { l1, l2 }
    }
}

impl fmt::Display for Description {
    /// The L1 lines, then the L2 lines, one per line.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for line in self.l1.iter().chain(&self.l2) {
            writeln!(f, "{line}")?;
        }
        Ok(())
    }
}

/// Words fact lists in one locale.
#[derive(Clone, Copy, Debug)]
pub struct Writer<'l> {
    localizer: &'l Localizer,
    units: UnitStyle,
}

impl<'l> Writer<'l> {
    /// A writer that names units in full ("28.7 degrees Celsius"), as speech does.
    #[must_use]
    pub const fn new(localizer: &'l Localizer) -> Self {
        Self {
            localizer,
            units: UnitStyle::Verbose,
        }
    }

    /// The same writer with units in `style`.
    #[must_use]
    pub const fn with_units(mut self, style: UnitStyle) -> Self {
        self.units = style;
        self
    }

    /// The description of `list` at `levels`. A line that cannot be made says so in its place,
    /// and the others stay (F-330).
    ///
    /// # Errors
    ///
    /// [`I18nError`] when the catalogue has no text for such a line either.
    pub fn describe(&self, list: &FactList, levels: &[Level]) -> Result<Description, I18nError> {
        let at = |level: Level| -> Result<Vec<String>, I18nError> {
            list.facts
                .iter()
                .filter(|fact| fact.level == level && levels.contains(&level))
                .map(|fact| {
                    self.line(fact)
                        .or_else(|_| self.message("describe-not-worded", &Args::new()))
                })
                .collect()
        };
        Ok(Description::new(at(Level::L1)?, at(Level::L2)?))
    }

    /// One fact as one line.
    ///
    /// # Errors
    ///
    /// As [`Writer::describe`].
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per kind of fact, so a new kind cannot be forgotten"
    )]
    pub fn line(&self, fact: &Fact) -> Result<String, I18nError> {
        let words = Words { writer: self, fact };
        match fact.kind {
            FactKind::Title => self.message(
                "describe-title",
                &Args::new()
                    .text("title", words.name("title"))
                    .number_with("count", words.count("series"))
                    .text("length", words.number("length")?)
                    .text("mode", words.word("mode")),
            ),
            FactKind::Author => self.message(
                "describe-author",
                &Args::new().text("text", words.name("text")),
            ),
            FactKind::Experiment => self.message(
                "describe-experiment",
                &Args::new()
                    .text("experiment", words.word("key"))
                    .text("summary", words.word("summary")),
            ),
            FactKind::Steps => self.message(
                "describe-steps",
                &Args::new().number_with("count", words.count("count")),
            ),
            FactKind::Step => self.message(
                "describe-step",
                &Args::new()
                    .number_with("index", words.count("index"))
                    .text("op", words.word("op"))
                    .text("expr", words.name("expr"))
                    .text("field", words.name("field"))
                    .number_with("rowsBefore", words.count("rowsBefore"))
                    .number_with("rowsAfter", words.count("rowsAfter")),
            ),
            FactKind::TrackFilter => self.message(
                "describe-track-filter",
                &Args::new()
                    .text("series", words.name("series"))
                    .text("expr", words.name("expr")),
            ),
            FactKind::XAxis => self.x_axis(&words),
            FactKind::Sounds => self.sounds(&words),
            FactKind::Channel => self.channel(&words),
            FactKind::Values => self.message(
                "describe-values",
                &words
                    .qualified()?
                    .number_with("values", words.count("values"))
                    .number_with("missing", words.count("missing")),
            ),
            FactKind::Minimum => self.single("describe-minimum", &words),
            FactKind::Maximum => self.single("describe-maximum", &words),
            FactKind::Outlier => self.single("describe-outlier", &words),
            FactKind::Average => self.message(
                "describe-average",
                &words
                    .qualified()?
                    .text("mean", words.number("mean")?)
                    .text("median", words.number("median")?)
                    .text("spread", words.number_or_no("standardDeviation")?),
            ),
            FactKind::Mode => self.message(
                "describe-mode",
                &words
                    .qualified()?
                    .text("value", words.number("value")?)
                    .number_with("count", words.count("times")),
            ),
            FactKind::Trend if words.count("turns").value < 1.0 => {
                self.message("describe-trend", &words.change()?)
            }
            FactKind::Trend => self.message(
                "describe-trend-turns",
                &words.change()?.number_with("count", words.count("turns")),
            ),
            FactKind::LargestChange => self.message("describe-largest-change", &words.change()?),
            FactKind::LowestConfidence => self.message(
                "describe-lowest-confidence",
                &words
                    .qualified()?
                    .text("x", words.place("x")?)
                    .text("confidence", words.number("confidence")?),
            ),
            FactKind::Outliers if words.word("judged") == "no" => self.message(
                "describe-outliers-too-few",
                &words
                    .qualified()?
                    .number_with("count", words.count("needed")),
            ),
            FactKind::Outliers => self.message(
                "describe-outliers",
                &words
                    .qualified()?
                    .number_with("count", words.count("count")),
            ),
            FactKind::OutlierEnds => self.message("describe-outlier-ends", &Args::new()),
            FactKind::ChangePoints => self.message(
                "describe-change-points",
                &words
                    .qualified()?
                    .number_with("count", words.count("count")),
            ),
            FactKind::ChangePoint => self.message(
                "describe-change-point",
                &words
                    .qualified()?
                    .text("x", words.place("x")?)
                    .text("value", words.number("mean")?),
            ),
            FactKind::Period if fact.numbers.contains_key("period") => self.message(
                "describe-period",
                &words
                    .qualified()?
                    .number_with("count", words.count("period")),
            ),
            FactKind::Period => self.message("describe-no-period", &words.qualified()?),
        }
    }

    fn x_axis(&self, words: &Words<'_>) -> Result<String, I18nError> {
        let args = words.qualified()?.text("field", words.name("field"));
        if words.fact.numbers.contains_key("categories") {
            return self.message(
                "describe-x-axis-categories",
                &args.number_with("count", words.count("categories")),
            );
        }
        self.message(
            "describe-x-axis",
            &args
                .text("from", words.number("from")?)
                .text("to", words.number("to")?),
        )
    }

    fn sounds(&self, words: &Words<'_>) -> Result<String, I18nError> {
        let series = Args::new().text("series", words.name("series"));
        let counted = |id: &str, name: &str| {
            self.message(id, &Args::new().number_with("count", words.count(name)))
        };
        let sounds = match words.word("kind") {
            "tones" => counted("describe-tones", "tones")?,
            "glides" => counted("describe-glides", "glides")?,
            "both" => self.message(
                "describe-tones-and-glides",
                &Args::new()
                    .text("tones", counted("describe-tones", "tones")?)
                    .text("glides", counted("describe-glides", "glides")?),
            )?,
            "audified" => self.message("describe-audified", &Args::new())?,
            _ => return self.message("describe-no-sounds", &series),
        };
        self.message(
            "describe-sounds",
            &series
                .text("sounds", sounds)
                .text("from", words.number("from")?)
                .text("to", words.number("to")?),
        )
    }

    fn channel(&self, words: &Words<'_>) -> Result<String, I18nError> {
        let args = Args::new()
            .text("series", words.name("series"))
            .text("field", words.name("field"));
        if words.fact.numbers.contains_key("low") {
            return self.message(
                "describe-pitch",
                &args
                    .text("low", words.number("low")?)
                    .text("high", words.number("high")?)
                    .text("polarity", words.word("polarity")),
            );
        }
        self.message(
            "describe-channel",
            &args.text("channel", words.word("channel")),
        )
    }

    /// A line about one value.
    fn single(&self, id: &str, words: &Words<'_>) -> Result<String, I18nError> {
        self.message(
            id,
            &words
                .qualified()?
                .text("value", words.number("value")?)
                .text("x", words.exact_place()?)
                .text("heard", words.number_or_no("heard")?),
        )
    }

    /// "3 of 10 values estimated from a chart image, median confidence 0.82".
    fn qualifier(&self, qualifier: &Qualifier) -> Result<String, I18nError> {
        use ProvenanceClass as C;
        let class = match qualifier.class {
            None => self.message("describe-several-kinds", &Args::new())?,
            Some(class) => self.message(
                "announce-provenance",
                &Args::new().text(
                    "class",
                    match class {
                        C::Derived => "derived",
                        C::Synthetic => "synthetic",
                        C::CvEstimate => "cv_estimate",
                        C::MlEstimate => "ml_estimate",
                        C::CloudEstimate => "cloud_estimate",
                        _ => "other",
                    },
                ),
            )?,
        };
        let share = if qualifier.of == 1 {
            "one"
        } else if qualifier.qualified == qualifier.of {
            "all"
        } else {
            "some"
        };
        let count = |n: u64| Number::with_options(n as f64, NumberOptions::fixed(0));
        let text = self.message(
            "describe-qualifier",
            &Args::new()
                .text("share", share)
                .text("what", class)
                .number_with("estimated", count(qualifier.qualified))
                .number_with("of", count(qualifier.of)),
        )?;
        match qualifier.confidence {
            Some(confidence) => self.message(
                "describe-qualifier-confidence",
                &Args::new()
                    .text("share", share)
                    .text("qualifier", text)
                    .text(
                        "confidence",
                        self.quantity(&Quantity::new(confidence, QuantityKind::Confidence))?,
                    ),
            ),
            None => Ok(text),
        }
    }

    /// A number as a line states it.
    ///
    /// # Errors
    ///
    /// As [`Writer::describe`].
    pub fn quantity(&self, quantity: &Quantity) -> Result<String, I18nError> {
        let value = quantity.value;
        let options = NumberOptions {
            max_fraction: Some(quantity.digits),
            ..NumberOptions::default()
        };
        let with = |unit: &str, value: f64| {
            self.localizer.quantity(
                Number::with_options(value, options),
                Some(UnitRef {
                    text: unit,
                    ucum: Some(unit),
                }),
                self.units,
            )
        };
        match quantity.kind {
            QuantityKind::Count => self.localizer.number(Number::with_options(value, options)),
            QuantityKind::Value => self.localizer.quantity(
                Number::with_options(value, options),
                quantity.unit.as_ref().map(|unit| UnitRef {
                    text: &unit.text,
                    ucum: unit.ucum.as_deref(),
                }),
                self.units,
            ),
            QuantityKind::Year => self
                .localizer
                .number(Number::with_options(value, options.without_grouping())),
            QuantityKind::Date => self.date(value),
            QuantityKind::Instant => self.instant(value),
            QuantityKind::Duration => match value.abs() {
                s if s >= 86_400.0 => with("d", value / 86_400.0),
                s if s >= 3_600.0 => with("h", value / 3_600.0),
                s if s >= 60.0 => with("min", value / 60.0),
                _ => with("s", value),
            },
            QuantityKind::SoundTime => with("s", value),
            QuantityKind::Frequency => with("Hz", value),
            QuantityKind::Confidence => self.localizer.number(Number::with_options(
                value,
                NumberOptions::fixed(quantity.digits),
            )),
        }
    }

    fn date(&self, days: f64) -> Result<String, I18nError> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "day numbers of real dates fit in i64; the cast saturates"
        )]
        let day = days.floor() as i64;
        self.localizer
            .day(day, DatePattern::YearMonthDay, DateLength::Long)
    }

    /// "July 14, 2026, 14:02:11", as the explorer says an instant.
    fn instant(&self, seconds: f64) -> Result<String, I18nError> {
        let days = (seconds / 86_400.0).floor();
        let rest = seconds - days * 86_400.0;
        let field = |v: f64| {
            Number::with_options(
                v.floor(),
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
                .number_with("hours", field(rest / 3_600.0))
                .number_with("minutes", field(rest % 3_600.0 / 60.0))
                .number_with("seconds", field(rest % 60.0)),
        )?;
        self.message(
            "announce-date-time",
            &Args::new()
                .text("date", self.date(days)?)
                .text("time", time),
        )
    }

    fn message(&self, id: &str, args: &Args) -> Result<String, I18nError> {
        self.localizer.format(id, args)
    }
}

/// One fact's parts as message arguments.
struct Words<'a> {
    writer: &'a Writer<'a>,
    fact: &'a Fact,
}

impl Words<'_> {
    fn name(&self, name: &str) -> &str {
        self.fact.names.get(name).map_or("", String::as_str)
    }

    fn word(&self, name: &str) -> &'static str {
        self.fact.words.get(name).copied().unwrap_or("")
    }

    /// The number `name` as an argument a message can choose a plural by. With the default
    /// options: Fluent compares these too, and `[0]` matches no number that has others.
    fn count(&self, name: &str) -> Number {
        let value = self.fact.numbers.get(name).map_or(0.0, |q| q.value);
        Number::new(value)
    }

    fn number(&self, name: &str) -> Result<String, I18nError> {
        self.fact
            .numbers
            .get(name)
            .map_or_else(|| Ok(String::new()), |q| self.writer.quantity(q))
    }

    /// The number `name`, or the selector `no` when the fact has none.
    fn number_or_no(&self, name: &str) -> Result<String, I18nError> {
        if self.fact.numbers.contains_key(name) {
            self.number(name)
        } else {
            Ok("no".to_owned())
        }
    }

    /// The place under `key`: a category's name, a date, "Day 3", "row 3" or "value 3".
    fn place(&self, key: &str) -> Result<String, I18nError> {
        let Some(at) = self.fact.numbers.get(key) else {
            return Ok(self.name(key).to_owned());
        };
        // "nth" is there when the place itself is not enough to find the value.
        if !self.word("place").is_empty() && !self.fact.numbers.contains_key("nth") {
            return self.counted(key);
        }
        let x = self.writer.quantity(at)?;
        if matches!(at.kind, QuantityKind::Date | QuantityKind::Instant) {
            return Ok(x);
        }
        self.writer.message(
            "describe-place",
            &Args::new().text("field", self.name("xField")).text("x", x),
        )
    }

    /// The number `name` as "row 3" or "value 3".
    fn counted(&self, name: &str) -> Result<String, I18nError> {
        let id = if self.word("place") == "row" {
            "describe-place-row"
        } else {
            "describe-place-nth"
        };
        self.writer
            .message(id, &Args::new().number_with("index", self.count(name)))
    }

    /// The place of one value; with its number when the place has several values.
    fn exact_place(&self) -> Result<String, I18nError> {
        let place = self.place("x")?;
        if !self.fact.numbers.contains_key("nth") {
            return Ok(place);
        }
        self.writer.message(
            "describe-place-with-number",
            &Args::new()
                .text("x", place)
                .text("index", self.counted("nth")?),
        )
    }

    /// The series and the qualifier, which every line about data takes.
    fn qualified(&self) -> Result<Args, I18nError> {
        let args = Args::new().text("series", self.name("series"));
        Ok(match &self.fact.qualifier {
            Some(qualifier) => args
                .text("qualified", "yes")
                .text("qualifier", self.writer.qualifier(qualifier)?),
            None => args.text("qualified", "no").text("qualifier", ""),
        })
    }

    /// From one value and place to another.
    fn change(&self) -> Result<Args, I18nError> {
        Ok(self
            .qualified()?
            .text("direction", self.word("direction"))
            .text("from", self.number("from")?)
            .text("to", self.number("to")?)
            .text("start", self.place("xFrom")?)
            .text("end", self.place("xTo")?))
    }
}
