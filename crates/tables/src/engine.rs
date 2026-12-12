//! Tables built by `correlation-engine` (steps 12b–12f), under `data/processed/engine/`. Offline: made
//! from the other tables, never from the network.
//!
//! # What this file holds, type by type
//!
//! 1. [`CandidateOwnAd`]: an ad that is a candidate's own (step 12b).
//!    - [`OwnAdLinkMethod`]: how the ad was linked to the candidate.
//! 2. [`CandidateMention`]: an ad that names a candidate without being theirs (step 12b).
//! 3. [`ItemElement`]: something a post or an ad has: a theme term, a theme, a hashtag... (step 12c).
//!    - [`ItemKind`]: post or ad.
//!    - [`ElementKind`]: which kind of element.
//!
//! Ads are chosen here by candidate, never by `sample`: an ad found by two samples is kept once in
//! `ads`, under the first sample in name order (`docs/site_data.md` §5).
//!
//! Privacy (risk #11): a mention can come from a private person's page. These tables keep only ids;
//! the page's name and disclaimer stay in `ads`, in `data/`, and never reach the site. The tagged
//! accounts of [`ElementKind::AccountMention`] can be private people too: they stay in `data/`, and the
//! site shows texts with `@mentions` removed (step 13a).

use serde::{Deserialize, Serialize};

use crate::Table;
use crate::meta::AdvertiserLinkMethod;

/// How an ad was linked to its candidate. Stored as `campaign_cnpj`, `candidate_name`,
/// `candidate_name_and_office`, `candidate_name_ignoring_spaces` (the disclaimer, as in
/// `ads.link_method`) or `own_page`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnAdLinkMethod {
    /// The disclaimer has the campaign's CNPJ.
    CampaignCnpj,
    /// The disclaimer has the candidate's full name.
    CandidateName,
    /// The full name, and the office that tells two candidates of that name apart.
    CandidateNameAndOffice,
    /// The full name once spaces are removed, then an office.
    CandidateNameIgnoringSpaces,
    /// The disclaimer links to no one, but the page is linked to this candidate alone: mostly
    /// pre-campaign ads, whose disclaimer has no `2026`.
    OwnPage,
}

impl From<AdvertiserLinkMethod> for OwnAdLinkMethod {
    /// The disclaimer's link method, unchanged.
    fn from(disclaimer_link: AdvertiserLinkMethod) -> Self {
        match disclaimer_link {
            AdvertiserLinkMethod::CampaignCnpj => Self::CampaignCnpj,
            AdvertiserLinkMethod::CandidateName => Self::CandidateName,
            AdvertiserLinkMethod::CandidateNameAndOffice => Self::CandidateNameAndOffice,
            AdvertiserLinkMethod::CandidateNameIgnoringSpaces => Self::CandidateNameIgnoringSpaces,
        }
    }
}

/// One row of `engine/candidate_own_ads_<year>.parquet`: an ad that is `candidate_id`'s own. Each ad
/// at most once. An ad on a page shared by several candidates, with a disclaimer that links to no
/// one, is nobody's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateOwnAd {
    pub ad_id: u64,
    pub candidate_id: u64,
    pub link_method: OwnAdLinkMethod,
}

impl Table for CandidateOwnAd {
    const NAME: &'static str = "engine/candidate_own_ads";
}

/// One row of `engine/candidate_mentions_<year>.parquet`: an ad found by searching `candidate_id`'s
/// ballot name (`meta/ad_name_search_results`) that isn't their own ad. Dropped when the name shows
/// only inside another candidate's ballot name (`CADU DE LULA` for `LULA`). One row per (ad,
/// candidate). Never counted in the candidate's spending.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateMention {
    pub ad_id: u64,
    /// The candidate named.
    pub candidate_id: u64,
    /// The name that found the ad: the candidate's `ballot_name` (`LULA`).
    pub search_terms: String,
    /// The candidate whose own ad it is (a deputy's ad naming Lula), or none: the page is linked
    /// to no candidate.
    pub by_candidate_id: Option<u64>,
    /// The name is in the ad's texts; false when Meta found it elsewhere (the image, the video).
    pub name_in_text: bool,
}

impl Table for CandidateMention {
    const NAME: &'static str = "engine/candidate_mentions";
}

/// Whether an item is an Instagram post or an ad. Stored as `post` or `ad`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    /// A post of `instagram/posts` (`item_id` = `post_id`).
    Post,
    /// An ad of `meta/ads` (`item_id` = `ad_id`). Named after its table's row, [`crate::meta::PoliticalAd`]
    /// (a two-letter name is refused by the lints); stored as `ad`.
    #[serde(rename = "ad")]
    PoliticalAd,
}

/// Which kind of element a row is. Stored as `term`, `theme`, `hashtag`, `account_mention`, `emoji` or
/// `format`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ElementKind {
    /// A term of `config/themes.toml`, as written there (`salário mínimo`).
    Term,
    /// A theme key of `config/themes.toml` (`workers`): the item has at least one of its terms.
    Theme,
    /// A hashtag, lowercase, accents folded (`#brasilacimadetudo`).
    Hashtag,
    /// A tagged account, lowercase (`@lulaoficial`).
    AccountMention,
    /// An emoji (`🙏`, `🇧🇷`), without its variation selector and skin tone.
    Emoji,
    /// A post's format: `reel`, `image`, `carousel` or `video` (a feed video). Ads have none (the Ad
    /// Library has no format field).
    Format,
}

/// One row of `engine/item_elements_<year>.parquet` (step 12c): an element an item has, and how many
/// times. Items: every post, and the ads that are a candidate's own or a mention (step 12b). Read
/// from captions and ad texts (bodies, link titles, link descriptions, captions; each distinct text
/// once).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemElement {
    pub item_kind: ItemKind,
    pub item_id: u64,
    pub element_kind: ElementKind,
    pub element: String,
    /// Times found in the item's texts (1 for themes and formats).
    pub occurrences: u32,
}

impl Table for ItemElement {
    const NAME: &'static str = "engine/item_elements";
}
