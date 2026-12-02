//! The two Instagram tables (steps 4–5): every declared link, and the
//! usernames found in them. `ingest-ig` reads [`InstagramUsername`].
//!
//! # What this file holds, type by type
//!
//! 1. [`DeclaredSocialLink`]: one link a candidate declared.
//! 2. [`InstagramUsername`]: one Instagram username found in those links.
//!    - [`UsernameSource`]: where it was found: a link, `INSTAGRAM: @name`, or a bare `@name`.
//!
//! These are built by `ingest-tse` (not read straight from a CSV), so they
//! need no [`super::TseCsvColumns`]: see `ingest-tse/src/social_network_csv.rs` for the CSV side.

use serde::{Deserialize, Serialize};

/// How a username was found, from most to least certain. Stored in Parquet as
/// `link`, `text` or `bare_at`. The order of the variants matters: `min()`
/// picks the most certain one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsernameSource {
    /// From a link: `instagram.com/<username>`.
    Link,
    /// The word Instagram plus one handle: `INSTAGRAM: @ana.silva`.
    Text,
    /// The whole value is just `@ana.silva`, no network named. Probably
    /// Instagram, but it could be TikTok or X: to confirm with the API.
    BareAt,
}

/// One row of `declared_social_links_<year>.parquet`: the declared link plus
/// what step 4 made of it. One row per CSV row.
///
/// `declared_url` is kept so results can be audited. It is internal data: per
/// risk #11, never show it on the site as a link.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeclaredSocialLink {
    pub election_year: u16,
    pub state_abbreviation: String,
    pub election_code: u32,
    pub candidate_id: u64,
    pub declared_link_order: u16,
    pub declared_url: String,
    /// `found`, `not_instagram`, `post_link`, `not_profile`, `no_handle` or `invalid`.
    pub instagram_outcome: String,
}

/// One row of `instagram_usernames_<year>.parquet`: one per (candidate, username).
/// This is the input for the Instagram phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstagramUsername {
    pub candidate_id: u64,
    pub state_abbreviation: String,
    /// Lowercase: Instagram usernames are case-insensitive.
    pub username: String,
    /// The most certain way this username was found for this candidate.
    pub source: UsernameSource,
    /// The first link (by the candidate's own order) where it was found.
    pub declared_link_order: u16,
}
