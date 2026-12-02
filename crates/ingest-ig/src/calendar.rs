//! A point in time (the clock, a file's modification time) → its UTC day as ISO text,
//! without a date library: we only need the day, and `chrono` is flagged unmaintained
//! by `cargo audit` (RUSTSEC-2026-0543).
//!
//! # What this file does, function by function
//!
//! 1. [`utc_day`]: a moment → `yyyy-mm-dd`, its day in UTC.
//!    - [`iso_date_from_days`]: days since 1970-01-01 → `yyyy-mm-dd`.

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

const SECONDS_PER_DAY: u64 = 86_400;

/// `2026-11-25` for a moment on that UTC day.
pub fn utc_day(moment: SystemTime) -> Result<String> {
    let seconds = moment
        .duration_since(UNIX_EPOCH)
        .context("a date before 1970")?
        .as_secs();
    let days = i64::try_from(seconds / SECONDS_PER_DAY)?;
    Ok(iso_date_from_days(days))
}

/// Days since 1970-01-01 → `yyyy-mm-dd`, in the proleptic Gregorian calendar.
/// Howard Hinnant's `civil_from_days` (public domain), with descriptive names:
/// the calendar is cut into 400-year "eras" (146,097 days each), and each year
/// is counted from March, so February's leap day falls at the end.
fn iso_date_from_days(days_since_1970: i64) -> String {
    const DAYS_PER_ERA: i64 = 146_097;
    // Day 0 of the March-based calendar is 0000-03-01, 719,468 days before 1970-01-01.
    let shifted = days_since_1970 + 719_468;
    let era = shifted.div_euclid(DAYS_PER_ERA);
    let day_of_era = shifted.rem_euclid(DAYS_PER_ERA);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // 0 = March ... 11 = February.
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day_of_month = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day_of_month:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn days_become_iso_dates() {
        assert_eq!(iso_date_from_days(0), "1970-01-01");
        assert_eq!(iso_date_from_days(59), "1970-03-01");
        // 2024 is a leap year; 2100 is not; 2000 is.
        assert_eq!(iso_date_from_days(19_782), "2024-02-29");
        assert_eq!(iso_date_from_days(47_541), "2100-03-01");
        assert_eq!(iso_date_from_days(11_016), "2000-02-29");
        assert_eq!(iso_date_from_days(20_782), "2026-11-25");
    }

    #[test]
    fn a_moment_gives_its_utc_day() {
        // 2026-11-24T18:55:36Z, Lula's first post in the sample.
        let moment = UNIX_EPOCH + Duration::from_secs(1_795_546_536);
        assert_eq!(utc_day(moment).unwrap(), "2026-11-24");
    }
}
