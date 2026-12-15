//! Tests of [`super`]: which mentions are kept, the count per day, the texts cut and pointed to again.
//!
//! # What this file does, function by function
//!
//! 1. [`mention`]: a mention placed on `day`, with some impressions and a text.
//! 2. [`post`]: a post with a text.
//! 3. [`text_of`]: the cut text an item points to.

use super::*;
use crate::candidate_files::item_sources::ImpressionRange;
use crate::candidate_files::items::PostItem;

/// Mention `ad_id`, started on `day`, with impressions `(lower, upper)` (none when zero) and text `text`.
fn mention(ad_id: &str, day: &str, impressions: ImpressionRange, text: Option<usize>) -> Item {
    Item::Mention(MentionItem {
        ad_id: ad_id.into(),
        delivery_start: day.into(),
        delivery_stop: None,
        spend_reais: Some([0, 99]),
        spend_estimated: false,
        impressions: (impressions != (0, Some(0))).then_some(impressions),
        platforms: vec!["facebook".into()],
        search_terms: "LULA".into(),
        by_candidate_id: None,
        name_in_text: true,
        themes: Vec::new(),
        terms: Vec::new(),
        text,
    })
}

/// Post `post_id` with text `text`.
fn post(post_id: &str, text: Option<usize>) -> Item {
    Item::Post(PostItem {
        post_id: post_id.into(),
        account: 0,
        uploaded_at: "2026-09-01T12:00:00Z".into(),
        format: "image",
        carousel_item_count: None,
        fetched_date: "2026-10-26".into(),
        views: None,
        likes: Some(10),
        comments: Some(1),
        themes: Vec::new(),
        terms: Vec::new(),
        text,
        permalink: None,
    })
}

/// The text `item` points to in `texts`, or none.
fn text_of<'texts>(item: &mut Item, texts: &'texts [String]) -> Option<&'texts str> {
    item.text_mut()
        .and_then(|position| texts.get(position))
        .map(String::as_str)
}

#[test]
fn every_mention_counts_per_day_but_only_the_most_seen_are_kept() {
    let mut items = vec![post("1", None)];
    for number in 0..MENTIONS_SHOWN + 2 {
        let day = if number % 2 == 0 {
            "2026-09-01"
        } else {
            "2026-09-02"
        };
        let impressions = (number as u64, Some(number as u64 + 9));
        items.push(mention(&format!("ad{number:04}"), day, impressions, None));
    }
    items.push(mention("ad-unseen", "2026-09-03", (0, Some(0)), None));
    let by_day = mentions_by_day(&items);
    let expected_days = [("2026-09-01", 251), ("2026-09-02", 251), ("2026-09-03", 1)];
    assert_eq!(
        by_day,
        expected_days.map(|(day, count)| (day.to_owned(), count)).into()
    );
    let shown = most_seen_mentions(&items);
    assert_eq!(shown.len(), MENTIONS_SHOWN);
    // The 3 least seen (ad0000, ad0001 and the one without impressions) and the post are not in it.
    assert!(!shown.contains(&0) && !shown.contains(&1) && !shown.contains(&2));
    assert!(!shown.contains(&(items.len() - 1)) && shown.contains(&3));
}

#[test]
fn equal_impressions_rank_by_spend_then_ad_id() {
    let mut cheap = mention("b", "2026-09-01", (100, Some(199)), None);
    if let Item::Mention(mention_item) = &mut cheap {
        mention_item.spend_reais = None;
    }
    let items = [
        cheap,
        mention("c", "2026-09-01", (100, Some(199)), None),
        mention("a", "2026-09-01", (100, Some(199)), None),
    ];
    let Item::Mention(first) = &items[2] else {
        unreachable!()
    };
    let Item::Mention(second) = &items[1] else {
        unreachable!()
    };
    let Item::Mention(third) = &items[0] else {
        unreachable!()
    };
    assert!(seen_rank(first) < seen_rank(second) && seen_rank(second) < seen_rank(third));
}

#[test]
fn texts_are_cut_once_and_items_point_to_the_new_list() {
    let texts = [
        "Fale com @ana: (11) 98765-4321".to_owned(),
        "@ana".to_owned(),
        "Fale com @bia: (11) 98765-4321".to_owned(),
        "não mostrado".to_owned(),
    ];
    let items = vec![
        post("1", Some(0)),
        post("2", Some(1)),
        post("3", Some(2)),
        post("4", Some(9)),
        mention("hidden", "2026-09-01", (1, Some(9)), Some(3)),
    ];
    let (site_texts, mut kept) = site_items(items, &texts, &HashSet::new());
    assert_eq!(site_texts, ["Fale com :"]);
    assert_eq!(kept.len(), 4);
    let pointed: Vec<Option<&str>> = kept.iter_mut().map(|item| text_of(item, &site_texts)).collect();
    assert_eq!(pointed, [Some("Fale com :"), None, Some("Fale com :"), None]);
}

#[test]
fn meta_open_top_band_ranks_above_every_closed_range() {
    let items = [
        mention("closed", "2026-09-01", (900_000, Some(999_999)), None),
        mention("open", "2026-09-01", (1_000_000, None), None),
    ];
    let Item::Mention(closed) = &items[0] else {
        unreachable!()
    };
    let Item::Mention(open) = &items[1] else {
        unreachable!()
    };
    assert!(seen_rank(open) < seen_rank(closed));
}
