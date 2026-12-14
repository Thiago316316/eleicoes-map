//! Days, moments, and the growth curve of `docs/ENGINE_MODEL.md` §4: a post's views, likes and comments at
//! the end of a day, estimated from its counts on the fetch day.
//!
//! # What this file does, function by function
//!
//! 1. [`GrowthCurve::count_at`]: a count at a moment, from the count at the fetch.
//!    1. [`GrowthCurve::share_reached`]: `F(a) = 1 − (1 + a / τ)^(−α)`, the share reached at age `a`.
//! 2. [`day_end_hours`]: the end of a day (`YYYY-MM-DD`), in hours since 1970 (UTC).
//!    - [`day_number`]: a day as days since 1970.
//!      - [`days_from_civil`]: year, month, day → days since 1970.
//! 3. [`moment_hours`]: a moment (`YYYY-MM-DDTHH:MM:SSZ`), in hours since 1970.
//!
//! Days are UTC days, as the engine's (`docs/site_data.md` §1).

use serde::Deserialize;

/// `F(a) = 1 − (1 + a / τ)^(−α)`, from `settings.json`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct GrowthCurve {
    pub alpha: f64,
    pub tau_hours: f64,
}

impl GrowthCurve {
    /// The share of a post's final count reached at `age_hours` (0 before the upload).
    pub fn share_reached(&self, age_hours: f64) -> f64 {
        if age_hours <= 0.0 {
            return 0.0;
        }
        1.0 - (1.0 + age_hours / self.tau_hours).powf(-self.alpha)
    }

    /// `count_on_fetch` scaled to `age_hours`: `count × F(age) / F(age on fetch)`, rounded, never above the
    /// count itself (a day after the fetch gets the fetched count).
    pub fn count_at(&self, count_on_fetch: u64, age_hours: f64, age_on_fetch_hours: f64) -> u64 {
        let share_on_fetch = self.share_reached(age_on_fetch_hours);
        if share_on_fetch <= 0.0 {
            return 0;
        }
        let ratio = (self.share_reached(age_hours) / share_on_fetch).min(1.0);
        // Counts are far below 2^52, so the f64 holds them exactly.
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let estimate = (count_on_fetch as f64 * ratio).round() as u64;
        estimate
    }
}

/// The end of `day` (the next day's 00:00 UTC), in hours since 1970; none when not `YYYY-MM-DD`.
pub fn day_end_hours(day: &str) -> Option<f64> {
    #[allow(clippy::cast_precision_loss)] // days since 1970 are small
    Some((day_number(day)? + 1) as f64 * 24.0)
}

/// `YYYY-MM-DD` → days since 1970-01-01; none when not in that shape.
pub fn day_number(day: &str) -> Option<i64> {
    let mut parts = day.get(..10)?.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day_of_month: u32 = parts.next()?.parse().ok()?;
    ((1..=12).contains(&month) && (1..=31).contains(&day_of_month))
        .then(|| days_from_civil(year, month, day_of_month))
}

/// `YYYY-MM-DDTHH:MM:SSZ` → hours since 1970 (UTC); none when not in that shape.
pub fn moment_hours(moment: &str) -> Option<f64> {
    let days = day_number(moment)?;
    let time = moment.get(11..19)?;
    let mut parts = time.split(':').map(|part| part.parse::<u32>().ok());
    let (hours, minutes, seconds) = (parts.next()??, parts.next()??, parts.next()??);
    #[allow(clippy::cast_precision_loss)] // days since 1970 are small
    Some(days as f64 * 24.0 + f64::from(hours) + f64::from(minutes) / 60.0 + f64::from(seconds) / 3600.0)
}

/// Days since 1970-01-01 of a date in the proleptic Gregorian calendar (Howard Hinnant's
/// `days_from_civil`).
fn days_from_civil(year: i64, month: u32, day_of_month: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted_month = i64::from((month + 9) % 12);
    let day_of_year = (153 * shifted_month + 2) / 5 + i64::from(day_of_month) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests;
