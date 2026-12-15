//! Tests of `lib.rs` and `candidate_data.rs`: reading a candidate's file and the settings. The example file
//! is also used by `day_view`'s tests.
//!
//! # What this file does, function by function
//!
//! 1. [`example_timeline`]: [`EXAMPLE_FILE`] and [`EXAMPLE_SETTINGS`], read.

use super::*;
use crate::candidate_data::Item;

/// `settings.json` with the curve of `docs/ENGINE_MODEL.md` §4.
pub(crate) const EXAMPLE_SETTINGS: &str = r#"{"version":1,"growth_curve":{"alpha":0.5,"tau_hours":1.17},
    "periods":{},"elections":{},"data_dates":{"tse":null,"meta_ads":null,"instagram":null}}"#;

/// Two posts, two own ads (ad 4 in Meta's open top band of impressions, `[1000000, null]`), a mention and a kind
/// this module doesn't know (positions 0 to 5).
pub(crate) const EXAMPLE_FILE: &str = r#"{
  "version": 1, "candidate_id": 1, "timeline_start": "2026-01-01", "timeline_end": "2026-10-03",
  "texts": [],
  "items": [
    { "kind": "post", "post_id": "1", "account": 0, "uploaded_at": "2026-09-01T12:00:00Z", "format": "reel",
      "carousel_item_count": null, "fetched_date": "2026-10-26", "views": 1000, "likes": 100, "comments": 10,
      "themes": ["workers"], "terms": [0], "text": null, "permalink": null },
    { "kind": "ad", "ad_id": "11", "delivery_start": "2026-09-01", "delivery_stop": "2026-09-05",
      "spend_reais": [100, 199], "spend_estimated": false, "impressions": [1000, 1999], "platforms": [],
      "link_method": "own_page", "themes": ["workers"], "terms": [0], "text": null },
    { "kind": "mention", "ad_id": "12", "delivery_start": "2026-09-02", "delivery_stop": null,
      "spend_reais": [0, 99], "spend_estimated": false, "impressions": null, "platforms": [],
      "search_terms": "LULA", "by_candidate_id": null, "name_in_text": true, "themes": [], "terms": [],
      "text": null },
    { "kind": "post", "post_id": "2", "account": 0, "uploaded_at": "2026-09-03T12:00:00Z", "format": "image",
      "carousel_item_count": null, "fetched_date": "2026-10-26", "views": null, "likes": 500, "comments": 50,
      "themes": [], "terms": [], "text": null, "permalink": null },
    { "kind": "ad", "ad_id": "13", "delivery_start": "2026-09-04", "delivery_stop": null,
      "spend_reais": [1000, 1499], "spend_estimated": false, "impressions": [1000000, null], "platforms": [],
      "link_method": "campaign_cnpj", "themes": [], "terms": [], "text": null },
    { "kind": "story", "story_id": "9" }
  ],
  "mentions_by_day": { "2026-09-02": 3, "2026-09-10": 2 }
}"#;

/// The example file and settings, read.
pub(crate) fn example_timeline() -> Timeline {
    Timeline::from_json(EXAMPLE_FILE, EXAMPLE_SETTINGS).unwrap()
}

#[test]
fn the_file_is_read_with_unknown_kinds_kept_as_unknown() {
    let timeline = example_timeline();
    assert_eq!(timeline.items.len(), 6);
    assert!(matches!(timeline.items[0], Item::Post(_)) && matches!(timeline.items[2], Item::Mention(_)));
    assert_eq!(timeline.items[5], Item::Unknown);
    assert_eq!(timeline.mentions_by_day["2026-09-10"], 2);
    assert!((timeline.curve.tau_hours - 1.17).abs() < f64::EPSILON);
}

#[test]
fn another_version_or_a_broken_file_is_refused() {
    let newer_file = EXAMPLE_FILE.replacen("\"version\": 1", "\"version\": 2", 1);
    let error = Timeline::from_json(&newer_file, EXAMPLE_SETTINGS).unwrap_err();
    assert!(error.contains("version 2"), "{error}");
    let newer_settings = EXAMPLE_SETTINGS.replacen("\"version\":1", "\"version\":2", 1);
    assert!(
        Timeline::from_json(EXAMPLE_FILE, &newer_settings)
            .unwrap_err()
            .starts_with("settings")
    );
    assert!(
        Timeline::from_json("{", EXAMPLE_SETTINGS)
            .unwrap_err()
            .starts_with("candidate file")
    );
    assert!(Timeline::from_json(EXAMPLE_FILE, "[]").is_err());
}
