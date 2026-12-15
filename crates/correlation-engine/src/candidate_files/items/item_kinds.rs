//! The shapes of a candidate's accounts and timeline items in their file (`docs/site_data.md` §5).
//! Data only: no functions.

use serde::Serialize;
use tables::engine::OwnAdLinkMethod;

use crate::candidate_files::item_sources::ImpressionRange;

/// One of the candidate's accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Account {
    pub username: String,
    pub followers_count: Option<u64>,
    pub fetched_date: String,
    pub visible: bool,
    pub shared: bool,
}

/// A post.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PostItem {
    pub post_id: String,
    pub account: usize,
    pub uploaded_at: String,
    pub format: &'static str,
    pub carousel_item_count: Option<u32>,
    pub fetched_date: String,
    pub views: Option<u64>,
    pub likes: Option<u64>,
    pub comments: Option<u64>,
    pub themes: Vec<String>,
    pub terms: Vec<usize>,
    pub text: Option<usize>,
    pub permalink: Option<String>,
}

/// One of the candidate's own ads.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AdItem {
    pub ad_id: String,
    pub delivery_start: String,
    pub delivery_stop: Option<String>,
    pub spend_reais: Option<[u64; 2]>,
    pub spend_estimated: bool,
    pub impressions: Option<ImpressionRange>,
    pub platforms: Vec<String>,
    pub link_method: OwnAdLinkMethod,
    pub themes: Vec<String>,
    pub terms: Vec<usize>,
    pub text: Option<usize>,
}

/// An ad that names the candidate without being theirs.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MentionItem {
    pub ad_id: String,
    pub delivery_start: String,
    pub delivery_stop: Option<String>,
    pub spend_reais: Option<[u64; 2]>,
    pub spend_estimated: bool,
    pub impressions: Option<ImpressionRange>,
    pub platforms: Vec<String>,
    pub search_terms: String,
    pub by_candidate_id: Option<u64>,
    pub name_in_text: bool,
    pub themes: Vec<String>,
    pub terms: Vec<usize>,
    pub text: Option<usize>,
}

/// An item of the timeline, tagged by `kind`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Item {
    Post(PostItem),
    /// Stored as `ad` (a two-letter name is refused by the lints).
    #[serde(rename = "ad")]
    OwnAd(AdItem),
    Mention(MentionItem),
}
