//! The Instagram tables read back equal: an enum outcome, a not-visible account, hidden likes.
//!
//! # What this file does, function by function
//!
//! Example rows: [`example_fetched_account`], [`example_not_visible_account`] (built from the
//! fetched one), [`example_post`]. The test writes them with `write_and_read_back` (see
//! `sink/tests.rs`).

use crate::instagram::{InstagramAccount, InstagramAccountOutcome, InstagramPost};

use super::{temporary_root, write_and_read_back};

#[test]
fn instagram_tables_read_back_equal() {
    let (_temporary_folder, root) = temporary_root();
    let accounts = vec![example_fetched_account(), example_not_visible_account()];
    let posts = vec![example_post()];
    assert_eq!(write_and_read_back(&root, &accounts), accounts);
    assert_eq!(write_and_read_back(&root, &posts), posts);
}

/// An account whose profile and posts were fetched.
fn example_fetched_account() -> InstagramAccount {
    InstagramAccount {
        username: "lulaoficial".into(),
        sample: "president_2026_round_2".into(),
        outcome: InstagramAccountOutcome::Fetched,
        instagram_user_id: Some(17_841_405_984_892_919),
        profile_name: Some("Luiz Inácio Lula da Silva".into()),
        followers_count: Some(21_055_375),
        follows_count: Some(734),
        media_count: Some(5632),
        posts_fetched: 1,
        fetched_date: "2026-11-25".into(),
    }
}

/// An account Business Discovery can't see: every profile field `None`.
fn example_not_visible_account() -> InstagramAccount {
    InstagramAccount {
        username: "comitepopularoficial".into(),
        outcome: InstagramAccountOutcome::NotVisible,
        instagram_user_id: None,
        profile_name: None,
        followers_count: None,
        follows_count: None,
        media_count: None,
        posts_fetched: 0,
        ..example_fetched_account()
    }
}

/// A carousel post with hidden likes, an emoji and a mention in the caption.
fn example_post() -> InstagramPost {
    InstagramPost {
        post_id: 18_026_193_797_707_802,
        username: "lulaoficial".into(),
        sample: "president_2026_round_2".into(),
        published_at: "2026-11-24T18:55:36+0000".into(),
        published_date: "2026-11-24".into(),
        media_type: "CAROUSEL_ALBUM".into(),
        media_product_type: Some("FEED".into()),
        like_count: None,
        comments_count: Some(1833),
        view_count: Some(7_567_232),
        caption: Some("Obrigado! 🇧🇷 #lula13 @alguem".into()),
        permalink: Some("https://www.instagram.com/p/DQx_1-a/".into()),
        carousel_item_count: Some(2),
        carousel_media_types: Some("IMAGE,VIDEO".into()),
    }
}
