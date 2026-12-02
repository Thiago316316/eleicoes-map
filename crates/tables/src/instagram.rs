//! Tables built from Instagram's Business Discovery by `ingest-ig` (step 10b), under
//! `data/processed/instagram/`, from the raw answers in `data/raw/meta/instagram/<sample>/`.
//!
//! # What this file holds, type by type
//!
//! 1. [`InstagramAccount`]: one asked account: its profile, or why there is none.
//!    - [`InstagramAccountOutcome`]: fetched, or not visible to Business Discovery.
//! 2. [`InstagramPost`]: one post of a fetched account.
//!
//! Only accounts candidates declared to the TSE are asked about, and only public
//! Business/Creator profiles answer. Captions are kept here (risk #11: they can name private
//! people; this folder is never deployed, and the site shows them cut, with `@mentions`
//! removed: step 13). No media URLs and no media.

use serde::{Deserialize, Serialize};

use crate::Table;

/// What Business Discovery said about a declared username.
/// Stored as `fetched` or `not_visible`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstagramAccountOutcome {
    /// Profile (and posts, if any) fetched.
    Fetched,
    /// No Business or Creator account with that name: it doesn't exist, it's a personal
    /// account, or it's age-restricted. Meta's answer is the same for all three.
    NotVisible,
}

/// One row of `accounts_<year>.parquet`: one declared username in one sample.
/// Join with `instagram_usernames` on `username` to get the candidates who declared it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstagramAccount {
    /// Lowercase, as in `instagram_usernames`.
    pub username: String,
    /// The fetch it came from (`president_2026_round_2`).
    pub sample: String,
    pub outcome: InstagramAccountOutcome,
    /// Instagram's id for the account. `None` when not visible.
    pub instagram_user_id: Option<u64>,
    /// The name shown on the profile (`name`).
    pub profile_name: Option<String>,
    /// Counts on `fetched_date`, **not** during the campaign (roadmap: "Followers are a snapshot").
    pub followers_count: Option<u64>,
    pub follows_count: Option<u64>,
    /// Posts on the account in total, not only the ones fetched.
    pub media_count: Option<u64>,
    /// Posts fetched (from the newest back to the sample's start date, plus one page).
    pub posts_fetched: u32,
    /// The day the profile was fetched (ISO).
    pub fetched_date: String,
}

/// One row of `posts_<year>.parquet`: one post of a fetched account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstagramPost {
    pub post_id: u64,
    pub username: String,
    pub sample: String,
    /// When it was published, as Meta sends it, always UTC: `2026-11-24T18:55:36+0000`.
    pub published_at: String,
    /// The UTC day of `published_at` (ISO), for grouping by day or week.
    pub published_date: String,
    /// `IMAGE`, `VIDEO` or `CAROUSEL_ALBUM`.
    pub media_type: String,
    /// `FEED` or `REELS` (Meta may add others).
    pub media_product_type: Option<String>,
    /// `None` when the account hides like counts on that post.
    pub like_count: Option<u64>,
    pub comments_count: Option<u64>,
    /// Plays. Meta sends it only for some posts (videos and reels); `None` otherwise, and before step 11a.
    pub view_count: Option<u64>,
    /// The text under the post, as published. `None` when it has none, or when it was fetched
    /// before step 11a.
    pub caption: Option<String>,
    /// The post on Instagram (`https://www.instagram.com/p/...` or `/reel/...`). `None` before step 11a.
    pub permalink: Option<String>,
    /// Carousels only: how many parts, and each part's type in order (`IMAGE,VIDEO,IMAGE`).
    pub carousel_item_count: Option<u32>,
    pub carousel_media_types: Option<String>,
}

impl Table for InstagramAccount {
    const NAME: &'static str = "instagram/accounts";
}
impl Table for InstagramPost {
    const NAME: &'static str = "instagram/posts";
}
