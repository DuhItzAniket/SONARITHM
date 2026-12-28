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

/// The proleptic Gregorian date (year, month, day) of a day number, counted in days since
/// 1970-01-01, after Howard Hinnant's `civil_from_days`. The year 0 is 1 BC.
#[must_use]
pub fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let z = days.saturating_add(719_468);
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (
        year,
        u8::try_from(month).unwrap_or(1),
        u8::try_from(day).unwrap_or(1),
    )
}

#[cfg(test)]
mod tests {
    use super::civil_from_days;

    #[test]
    fn day_numbers_become_civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_648), (2026, 7, 14));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        // The ends of a 32-bit day number, and far beyond them.
        assert_eq!(civil_from_days(2_147_483_647), (5_881_580, 7, 11));
        assert_eq!(civil_from_days(-2_147_483_648), (-5_877_641, 6, 23));
        assert_eq!(civil_from_days(-719_529), (-1, 12, 31));
        for days in [i64::MIN, i64::MAX] {
            let (_, month, day) = civil_from_days(days);
            assert!((1..=12).contains(&month) && (1..=31).contains(&day));
        }
    }
}
