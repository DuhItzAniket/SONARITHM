// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Locale formatting of calendar dates through ICU4X.
//!
//! Data dates are civil ISO dates (03 §3), so they are formatted in the proleptic Gregorian
//! calendar for every locale; only the field order, month names and separators follow the
//! locale. Times of day arrive with SONOTRACE streams (B06).

use icu_calendar::Date;
use icu_calendar::cal::Gregorian;
use icu_calendar::types::RataDie;
use icu_datetime::FixedCalendarDateTimeFormatter;
use icu_datetime::fieldsets::{M, MD, YM, YMD};
use icu_locale_core::Locale;
use sonarithm_core::calendar::civil_from_days;

use crate::error::I18nError;

/// How long the month and year fields are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DateLength {
    /// "July 14, 2026" in English.
    Long,
    /// "Jul 14, 2026".
    Medium,
    /// "7/14/26".
    Short,
}

/// Which fields a date shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DatePattern {
    /// Year, month and day.
    YearMonthDay,
    /// Year and month ("July 2026"), for monthly segments.
    YearMonth,
    /// Month and day ("July 14"), for terse announcements inside a known year.
    MonthDay,
}

/// Formats `year-month-day` for `locale`.
pub(crate) fn format(
    locale: &Locale,
    (year, month, day): (i32, u8, u8),
    pattern: DatePattern,
    length: DateLength,
) -> Result<String, I18nError> {
    let invalid = || I18nError::InvalidDate { year, month, day };
    let date = Date::try_new_gregorian(year, month, day).map_err(|_| invalid())?;
    written(locale, date, pattern, length).ok_or_else(invalid)
}

/// The day 1970-01-01 as ICU counts days.
const EPOCH_RD: i64 = 719_163;
/// The years a calendar date usually has; the year of any other is always said.
const USUAL: std::ops::RangeInclusive<i64> = -9999..=9999;
/// The years that ICU's calendar has.
const IN_ICU: std::ops::RangeInclusive<i64> = -999_999..=999_999;

/// How the day `days` after 1970-01-01 is written.
pub(crate) enum Day {
    /// ICU writes the whole date.
    Whole(String),
    /// Beyond ICU's calendar: the part without the year, and the year (0 is 1 BC).
    Far { rest: String, year: i64 },
}

/// Formats the day `days` after 1970-01-01, whatever its year is (F-330). A date outside the
/// years -9999 to 9999 always has its year, because the year is what is odd about it (INFER).
pub(crate) fn format_day(
    locale: &Locale,
    days: i64,
    pattern: DatePattern,
    length: DateLength,
) -> Option<Day> {
    let (year, month, day) = civil_from_days(days);
    let pattern = match pattern {
        DatePattern::MonthDay if !USUAL.contains(&year) => DatePattern::YearMonthDay,
        pattern => pattern,
    };
    // Outside its years, ICU gives its last date instead, without a word, and a debug build
    // panics near the largest day numbers. The way back shows that it is the same day.
    if IN_ICU.contains(&year) {
        let rd = RataDie::new(days.saturating_add(EPOCH_RD));
        let date = Date::from_rata_die(rd, Gregorian);
        if date.to_rata_die() == rd {
            return written(locale, date, pattern, length).map(Day::Whole);
        }
    }
    // The calendar repeats every 400 years, so the month and the day are written in one it has.
    let near = i32::try_from(2000 + year.rem_euclid(400)).ok()?;
    let date = Date::try_new_gregorian(near, month, day).ok()?;
    let rest = match pattern {
        DatePattern::YearMonth => month_alone(locale, date, length)?,
        _ => written(locale, date, DatePattern::MonthDay, length)?,
    };
    Some(Day::Far { rest, year })
}

/// The month's name, for a date whose year is written apart.
fn month_alone(locale: &Locale, date: Date<Gregorian>, length: DateLength) -> Option<String> {
    let fields = match length {
        DateLength::Long => M::long(),
        DateLength::Medium => M::medium(),
        DateLength::Short => M::short(),
    };
    let formatter =
        FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new(locale.into(), fields).ok()?;
    Some(formatter.format(&date).to_string())
}

/// `date` in ICU's words; `None` when ICU has no data for it.
fn written(
    locale: &Locale,
    date: Date<Gregorian>,
    pattern: DatePattern,
    length: DateLength,
) -> Option<String> {
    let prefs = locale.into();
    let formatted = match pattern {
        DatePattern::YearMonthDay => {
            let fields = match length {
                DateLength::Long => YMD::long(),
                DateLength::Medium => YMD::medium(),
                DateLength::Short => YMD::short(),
            };
            FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new(prefs, fields)
                .ok()?
                .format(&date)
                .to_string()
        }
        DatePattern::YearMonth => {
            let fields = match length {
                DateLength::Long => YM::long(),
                DateLength::Medium => YM::medium(),
                DateLength::Short => YM::short(),
            };
            FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new(prefs, fields)
                .ok()?
                .format(&date)
                .to_string()
        }
        DatePattern::MonthDay => {
            let fields = match length {
                DateLength::Long => MD::long(),
                DateLength::Medium => MD::medium(),
                DateLength::Short => MD::short(),
            };
            FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new(prefs, fields)
                .ok()?
                .format(&date)
                .to_string()
        }
    };
    Some(formatted)
}
