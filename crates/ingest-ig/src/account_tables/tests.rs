//! Tests of [`super`]: a post becomes a row, and unexpected formats stop the run.

use super::*;
use serde_json::json;

#[test]
fn a_post_becomes_a_row() {
    let post = json!({"id": "18026193797707802", "timestamp": "2026-11-24T18:55:36+0000",
        "media_type": "CAROUSEL_ALBUM", "media_product_type": "FEED", "comments_count": 1833});
    let row = read_post(&post, "lulaoficial", "sample").unwrap();
    assert_eq!(row.post_id, 18_026_193_797_707_802);
    assert_eq!(row.published_date, "2026-11-24");
    // Likes hidden on this post.
    assert_eq!((row.like_count, row.comments_count), (None, Some(1833)));
    // Fetched before step 11a: no caption, link or parts.
    assert_eq!(
        (row.caption, row.permalink, row.carousel_item_count),
        (None, None, None)
    );
}

#[test]
fn captions_links_and_carousel_parts() {
    let post = json!({"id": "1", "timestamp": "2026-10-20T12:00:00+0000", "media_type": "CAROUSEL_ALBUM",
        "view_count": 7_567_232, "caption": "Obrigado, Brasil! 🇧🇷 #lula13", "permalink": "https://www.instagram.com/p/DQx_1-a/",
        "children": {"data": [{"media_type": "IMAGE", "id": "2"}, {"media_type": "VIDEO", "id": "3"}]}});
    let row = read_post(&post, "lulaoficial", "sample").unwrap();
    assert_eq!(row.view_count, Some(7_567_232));
    assert_eq!(row.caption.as_deref(), Some("Obrigado, Brasil! 🇧🇷 #lula13"));
    assert_eq!(
        row.permalink.as_deref(),
        Some("https://www.instagram.com/p/DQx_1-a/")
    );
    assert_eq!(
        (row.carousel_item_count, row.carousel_media_types.as_deref()),
        (Some(2), Some("IMAGE,VIDEO"))
    );
    for link in [
        "javascript:alert(1)",
        "https://evil.example/p/1",
        "https://www.instagram.com/p/<x>",
    ] {
        let mut bad = post.clone();
        bad["permalink"] = json!(link);
        assert!(read_post(&bad, "user", "sample").is_err(), "{link}");
    }
}

#[test]
fn unexpected_formats_stop_the_run() {
    let base = json!({"id": "1", "timestamp": "2026-11-24T18:55:36+0000", "media_type": "IMAGE"});
    for (field, value) in [
        ("timestamp", json!("2026-11-24T15:55:36-0300")),
        ("timestamp", json!("24/11/2026")),
        ("id", json!("18a")),
        ("like_count", json!("43347")),
        ("like_count", json!(-1)),
    ] {
        let mut post = base.clone();
        post[field] = value.clone();
        assert!(read_post(&post, "user", "sample").is_err(), "{field} = {value}");
    }
}

#[test]
fn the_saved_fetch_date_wins_over_the_file_date() {
    let body = json!({"request": {"fetched_date": "2026-11-25"}});
    assert_eq!(
        fetched_date(&body, Path::new("/nonexistent")).unwrap(),
        "2026-11-25"
    );
    assert!(fetched_date(&json!({"request": {"fetched_date": "25/11"}}), Path::new("/x")).is_err());
}
