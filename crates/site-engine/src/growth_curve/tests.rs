//! Tests of `growth_curve.rs`: the curve's published points, the estimate, and the dates.

use super::*;

/// The curve of `docs/ENGINE_MODEL.md` §4.
const CURVE: GrowthCurve = GrowthCurve {
    alpha: 0.5,
    tau_hours: 1.17,
};

#[test]
fn the_curve_meets_the_published_points() {
    // ENGINE_MODEL §4, shares of the 20-day count: 50% by 3 h, 75% by 13.1 h, 83% by 24 h; none before the
    // upload.
    let twenty_days = CURVE.share_reached(20.0 * 24.0);
    for (age_hours, share) in [(3.0, 0.50), (13.1, 0.75), (24.0, 0.83)] {
        let reached = CURVE.share_reached(age_hours) / twenty_days;
        assert!((reached - share).abs() < 0.01, "{age_hours} h: {reached}");
    }
    assert!(CURVE.share_reached(0.0) == 0.0 && CURVE.share_reached(-5.0) == 0.0);
}

#[test]
fn the_estimate_equals_the_count_on_the_fetch_day_and_never_passes_it() {
    let month = 30.0 * 24.0;
    assert_eq!(CURVE.count_at(1000, month, month), 1000);
    assert_eq!(CURVE.count_at(1000, 2.0 * month, month), 1000);
    assert_eq!(CURVE.count_at(1000, -1.0, month), 0);
    let first_day = CURVE.count_at(1000, 24.0, month);
    assert!((780..=820).contains(&first_day), "{first_day}");
    assert_eq!(CURVE.count_at(1000, 24.0, 0.0), 0);
}

#[test]
fn days_and_moments_count_from_1970_in_utc() {
    assert_eq!(day_number("1970-01-01"), Some(0));
    assert_eq!(day_number("2000-03-01"), Some(11_017));
    assert_eq!(day_number("2026-10-04"), Some(20_730));
    assert_eq!(day_end_hours("1970-01-01"), Some(24.0));
    assert_eq!(moment_hours("1970-01-02T06:30:00Z"), Some(30.5));
    for not_a_day in ["", "2026-13-01", "2026-1-01x", "abcd-ef-gh"] {
        assert_eq!(day_number(not_a_day), None, "{not_a_day}");
    }
    assert_eq!(moment_hours("2026-10-04"), None);
    assert_eq!(moment_hours("2026-10-04T12:xx:00Z"), None);
}
