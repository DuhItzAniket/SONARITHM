// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The calendar of data dates (03 §3): the proleptic Gregorian one, without a zone and
//! without an end, so every day that a column can hold has a date (F-330).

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
