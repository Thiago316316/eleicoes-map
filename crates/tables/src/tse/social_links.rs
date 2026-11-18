//! The two Instagram tables (steps 4–5): every declared link, and the
//! usernames found in them. `ingest-ig` reads [`UsernameRow`].

use serde::{Deserialize, Serialize};

/// How a username was found, from most to least certain. Stored in Parquet as
/// `link`, `text` or `bare_at`. The order of the variants matters: `min()`
/// picks the most certain one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// From a link: `instagram.com/<username>`.
    Link,
    /// The word Instagram plus one handle: `INSTAGRAM: @ana.silva`.
    Text,
    /// The whole value is just `@ana.silva`, no network named. Probably
    /// Instagram, but it could be TikTok or X: to confirm with the API.
    BareAt,
}

/// One row of `rede_social_candidato_<year>.parquet`: the declared link plus
/// what step 4 made of it. One row per CSV row.
///
/// `ds_url` is kept so results can be audited. It is internal data: per risk
/// #11, never show it on the site as a link.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkRow {
    pub aa_eleicao: u16,
    pub sg_uf: String,
    pub cd_eleicao: u32,
    pub sq_candidato: u64,
    pub nr_ordem_rede_social: u16,
    pub ds_url: String,
    /// `found`, `not_instagram`, `post_link`, `not_profile`, `no_handle` or `invalid`.
    pub ig_outcome: String,
}

/// One row of `instagram_usernames_<year>.parquet`: one per (candidate, username).
/// This is the input for the Instagram phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsernameRow {
    pub sq_candidato: u64,
    pub sg_uf: String,
    /// Lowercase: Instagram usernames are case-insensitive.
    pub username: String,
    /// The most certain way this username was found for this candidate.
    pub source: Source,
    /// The first link (by the candidate's own order) where it was found.
    pub nr_ordem_rede_social: u16,
}
