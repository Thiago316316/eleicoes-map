//! Tests of `day_view.rs` on the example file of `lib.rs`'s tests: the sums, each ranking, the filters, the
//! JSON call.
//!
//! # What this file does, function by function
//!
//! 1. [`query`]: a query for a day and a ranking, without filters, up to 10 items.
//! 2. [`ranked_positions`]: the positions a query ranks.
//! 3. [`estimate`]: a post's count at the end of a day, from the curve itself.

use super::*;
use crate::growth_curve::day_end_hours;
use crate::tests::example_timeline;

/// `ranking` at the end of `day`, no filters, at most 10 items.
fn query(day: &str, ranking: Ranking) -> DayQuery {
    DayQuery {
        day: day.into(),
        ranking,
        theme: None,
        format: None,
        limit: 10,
    }
}

/// The positions `query` ranks, best first.
fn ranked_positions(query: &DayQuery) -> Vec<usize> {
    let view = example_timeline().day_view(query).unwrap();
    view.ranking.iter().map(|ranked| ranked.item).collect()
}

/// `count` of a post uploaded at `uploaded` (hours since 1970) and fetched on 2026-10-26, at the end of
/// `day`.
fn estimate(count: u64, uploaded: f64, day: &str) -> u64 {
    let (day_end, fetched) = (day_end_hours(day).unwrap(), day_end_hours("2026-10-26").unwrap());
    example_timeline()
        .curve
        .count_at(count, day_end - uploaded, fetched - uploaded)
}

#[test]
fn the_sums_hold_what_exists_by_the_day() {
    let view = example_timeline()
        .day_view(&query("2026-09-02", Ranking::MostPaid))
        .unwrap();
    let uploaded = crate::growth_curve::moment_hours("2026-09-01T12:00:00Z").unwrap();
    let expected = DaySums {
        posts: 1,
        own_ads: 1,
        own_ads_running: 1,
        mentions: 3,
        spend_reais: [100, 199],
        views: estimate(1000, uploaded, "2026-09-02"),
        likes: estimate(100, uploaded, "2026-09-02"),
        comments: estimate(10, uploaded, "2026-09-02"),
    };
    assert_eq!(view.sums, expected);
    assert!((800..900).contains(&expected.views), "{}", expected.views);
    let later = example_timeline()
        .day_view(&query("2026-09-10", Ranking::MostPaid))
        .unwrap();
    assert_eq!(
        (
            later.sums.posts,
            later.sums.own_ads,
            later.sums.own_ads_running,
            later.sums.mentions
        ),
        (2, 2, 1, 5)
    );
    assert_eq!(later.sums.spend_reais, [1100, 1698]);
    // The example of `docs/site_data.md` §9.
    assert_eq!(
        (later.sums.views, later.sums.likes, later.sums.comments),
        (957, 570, 57)
    );
}

#[test]
fn each_ranking_takes_its_items_best_first() {
    assert_eq!(ranked_positions(&query("2026-09-10", Ranking::MostPaid)), [4, 1]);
    assert_eq!(ranked_positions(&query("2026-09-10", Ranking::Spending)), [4]);
    assert_eq!(ranked_positions(&query("2026-09-04", Ranking::Spending)), [4, 1]);
    assert_eq!(ranked_positions(&query("2026-09-10", Ranking::MostViewed)), [0]);
    assert_eq!(
        ranked_positions(&query("2026-09-10", Ranking::MostEngaged)),
        [3, 0]
    );
    assert_eq!(
        ranked_positions(&query("2026-08-31", Ranking::MostEngaged)),
        Vec::<usize>::new()
    );
    let first_only = DayQuery {
        limit: 1,
        ..query("2026-09-10", Ranking::MostEngaged)
    };
    assert_eq!(ranked_positions(&first_only), [3]);
}

#[test]
fn the_theme_and_format_filters_narrow_the_ranking() {
    let workers = DayQuery {
        theme: Some("workers".into()),
        ..query("2026-09-10", Ranking::MostEngaged)
    };
    assert_eq!(ranked_positions(&workers), [0]);
    let workers_ads = DayQuery {
        theme: Some("workers".into()),
        ..query("2026-09-10", Ranking::MostPaid)
    };
    assert_eq!(ranked_positions(&workers_ads), [1]);
    let images = DayQuery {
        format: Some("image".into()),
        ..query("2026-09-10", Ranking::MostEngaged)
    };
    assert_eq!(ranked_positions(&images), [3]);
    let reel_ads = DayQuery {
        format: Some("reel".into()),
        ..query("2026-09-10", Ranking::MostPaid)
    };
    assert_eq!(ranked_positions(&reel_ads), Vec::<usize>::new());
}

#[test]
fn the_json_call_answers_or_names_the_problem() {
    let timeline = example_timeline();
    let answer = timeline
        .day_view_json(r#"{"day":"2026-09-10","ranking":"most_paid","limit":1}"#)
        .unwrap();
    let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(
        answer["ranking"],
        serde_json::json!([{ "item": 4, "views": null, "likes": null, "comments": null, "spend_reais": [1000, 1499] }])
    );
    let error = timeline
        .day_view_json(r#"{"day":"10/09/2026","ranking":"most_paid","limit":1}"#)
        .unwrap_err();
    assert!(error.contains("is not a day"), "{error}");
    assert!(
        timeline
            .day_view_json(r#"{"day":"2026-09-10","ranking":"best"}"#)
            .unwrap_err()
            .starts_with("query")
    );
}

#[test]
fn a_post_with_an_unreadable_date_or_not_yet_uploaded_has_no_counts() {
    let timeline = example_timeline();
    let Item::Post(post) = &timeline.items[0] else {
        unreachable!()
    };
    let day_end = day_end_hours("2026-08-31").unwrap();
    assert_eq!(timeline.post_counts_at(post, day_end), None);
    let broken = Post {
        uploaded_at: "ontem".into(),
        ..post.clone()
    };
    assert_eq!(
        timeline.post_counts_at(&broken, day_end_hours("2026-09-10").unwrap()),
        None
    );
}
