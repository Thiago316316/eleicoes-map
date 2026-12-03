//! Tables built from Meta's data by `ingest-ads`, under `data/processed/meta/`.
//!
//! # What this file holds, type by type
//!
//! 1. From the Report: [`CandidateAdvertiser`] (a page linked to a candidate) and
//!    [`CandidateAdvertiserSpendByState`] (its spend per state).
//!    - [`AdvertiserLinkMethod`]: how the page was linked to the candidate.
//! 2. From the API: [`PoliticalAd`] (one ad), [`AdDeliveryByRegion`] and [`AdDemographic`] (who
//!    saw it), [`AdText`] (its texts).
//!    - [`AdTextKind`]: body, link title, link caption or link description.
//! 3. From the API's name search (step 11c): [`AdNameSearchResult`] (an ad that came back when
//!    searching a candidate's ballot name).
//!
//! Two sources:
//! - the **Meta Ad Library Report**, a ZIP of CSVs downloaded by hand from
//!   facebook.com/ads/library/report (no API, no token). It has one row per advertiser:
//!   a Facebook **page** plus the **disclaimer** ("paid for by" text). For 2026 campaigns
//!   the disclaimer names the campaign the way the TSE does:
//!   `ELEICAO 2026 FLAVIO NANTES BOLSONARO PRESIDENTE`, sometimes with the campaign CNPJ.
//!   That is how a page is linked to a candidate (roadmap step 9d): [`CandidateAdvertiser`];
//! - the **Ad Library API**, one row per ad, fetched only for pages linked above (steps
//!   9b–9c): [`PoliticalAd`], [`AdDeliveryByRegion`], [`AdDemographic`].
//!
//! Privacy (risk #11): small advertisers in the Report can be private people. Only rows
//! linked to a candidate are written; every other advertiser stays in `data/raw/`. The
//! API is only asked about candidates' pages; an ad there paid by someone else (a party)
//! is kept with no candidate, so it isn't credited to the page's owner. The name search (step 11c)
//! brings ads from **any** page, a private person's too: those stay in `data/` (never deployed),
//! and the site shows no page name or disclaimer of a page not linked to a candidate (step 13).

use serde::{Deserialize, Serialize};

use crate::Table;

/// How a (page, disclaimer) was linked to a candidate, from most to least certain.
/// Stored as `campaign_cnpj`, `candidate_name`, `candidate_name_and_office` or
/// `candidate_name_ignoring_spaces`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdvertiserLinkMethod {
    /// The disclaimer contains the campaign's CNPJ (from the TSE finance data).
    CampaignCnpj,
    /// `ELEICAO 2026 <candidate's full name> ...`, and only one candidate has that name.
    CandidateName,
    /// Same, but two or more candidates share the name; the office written after it
    /// (`GOVERNADOR`, `DEPUTADO FEDERAL`...) leaves only one.
    CandidateNameAndOffice,
    /// The name only matches once spaces are removed (`Abdel Aziz` for `ABDELAZIZ`,
    /// `eleição2026RaulMarcelo...`), and an office comes right after it.
    CandidateNameIgnoringSpaces,
}

/// One row of `candidate_advertisers_<year>.parquet`: one per (page, disclaimer) of the
/// Report that is linked to a candidate. A candidate can have several pages, and a page
/// several disclaimers (its own campaign, a party's, another candidate's).
///
/// The API's ads (step 9c) join here on `page_id`, and on `disclaimer` = the ad's `bylines`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateAdvertiser {
    pub candidate_id: u64,
    /// The Facebook page that ran the ads. Up to 18 digits.
    pub page_id: u64,
    pub page_name: String,
    /// The "paid for by" text, exactly as Meta shows it.
    pub disclaimer: String,
    pub link_method: AdvertiserLinkMethod,
    /// The page also ran ads paid by **another** candidate. Never credit such a page's
    /// other ads to this candidate: only the rows with this disclaimer are theirs.
    pub page_shared_with_other_candidates: bool,
    /// Spend in whole reais, as a range. Exact amounts have lower = upper; the Report
    /// writes amounts up to R$ 100 as `≤100`, stored as 0–100 (never a guessed midpoint).
    pub spend_lower_reais: u64,
    pub spend_upper_reais: u64,
    /// "Number of ads in Library" (Meta counts every version of an ad).
    pub ad_count: u32,
    /// The last day the Report covers (`2026-11-17`), from the ZIP's name.
    pub report_date: String,
}

/// One row of `candidate_advertiser_spend_by_state_<year>.parquet`: the spend of one
/// linked (page, disclaimer) among people in one state (the Report's `regions/` files).
/// The states add up to the national figure in [`CandidateAdvertiser`] (checked on
/// 2026-11-17: Flávio Bolsonaro 16,848,579 vs 16,848,581, rounding).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateAdvertiserSpendByState {
    pub candidate_id: u64,
    pub page_id: u64,
    pub disclaimer: String,
    /// `SP`, `RJ`...; `None` for Meta's "Unknown" region.
    pub state_abbreviation: Option<String>,
    pub spend_lower_reais: u64,
    pub spend_upper_reais: u64,
    pub report_date: String,
}

impl Table for CandidateAdvertiser {
    const NAME: &'static str = "meta/candidate_advertisers";
}
impl Table for CandidateAdvertiserSpendByState {
    const NAME: &'static str = "meta/candidate_advertiser_spend_by_state";
}

/// One row of `ads_<year>.parquet`: one ad from the Ad Library API (step 9c), read from
/// the raw answers in `data/raw/meta/ads/<sample>/`.
///
/// Every number is a **range** as Meta publishes it. An upper bound is `None` when Meta
/// gives none (the top bucket: 1,000,000+ impressions or people). Spend and impressions
/// are `None` on the few ads Meta publishes without them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoliticalAd {
    /// Meta's ad id (`id` in the API, the "Library ID" on the site). Up to 18 digits.
    pub ad_id: u64,
    /// The fetch this ad came from (`president_2026_round_2`): the folder name.
    pub sample: String,
    pub page_id: u64,
    pub page_name: String,
    /// The "paid for by" text (`bylines`), as published. Joins with
    /// `candidate_advertisers.disclaimer`.
    pub disclaimer: Option<String>,
    /// The candidate the disclaimer names, by the same rules as the Report
    /// ([`AdvertiserLinkMethod`]). `None` for a party, another advertiser, or a homonym.
    pub candidate_id: Option<u64>,
    pub link_method: Option<AdvertiserLinkMethod>,
    /// ISO dates (`2026-10-22`). The stop date is `None` while an ad is still running.
    pub creation_date: String,
    pub delivery_start_date: String,
    pub delivery_stop_date: Option<String>,
    /// In whole reais, as Meta reports them; `None` with no spend reported, or with spend in
    /// another currency (see the estimate below).
    pub spend_lower_reais: Option<u64>,
    pub spend_upper_reais: Option<u64>,
    /// The currency Meta reports the spend in (`BRL`, `USD`...); `None` with no spend.
    pub spend_currency: Option<String>,
    /// Only for spend in another currency: the range converted to whole reais at the Banco
    /// Central's closing selling rate of 2026-11-25. An **estimate** (one rate for the whole
    /// year). `None` for spend in reais, and for a currency the BCB file lacks.
    pub spend_lower_reais_estimated: Option<u64>,
    pub spend_upper_reais_estimated: Option<u64>,
    pub impressions_lower: Option<u64>,
    pub impressions_upper: Option<u64>,
    /// How many people the advertiser's targeting could reach (Meta's estimate).
    pub audience_size_lower: Option<u64>,
    pub audience_size_upper: Option<u64>,
    /// Where it ran, comma-separated in Meta's order: `facebook,instagram,threads`.
    pub platforms: String,
    /// Comma-separated language codes (`pt`); empty when Meta gives none.
    pub languages: String,
}

/// One row of `ad_delivery_by_region_<year>.parquet`: the share of one ad's
/// impressions in one region (`delivery_by_region`). The shares of an ad add up to 1.
/// Missing for ads Meta publishes without it (6.6% in the first sample).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdDeliveryByRegion {
    pub ad_id: u64,
    /// Meta's name, as published (`São Paulo (state)`, `Unknown`, `Rivera Department`).
    pub region_name: String,
    /// `SP`, `RJ`...; `None` for `Unknown` and for regions outside Brazil (Uruguayan
    /// departments on the border show up).
    pub state_abbreviation: Option<String>,
    /// 0 to 1.
    pub impression_share: f64,
}

/// One row of `ad_demographics_<year>.parquet`: the share of one ad's impressions in
/// one age range and gender (`demographic_distribution`). The shares of an ad add up to 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdDemographic {
    pub ad_id: u64,
    /// `18-24`, `25-34`, `35-44`, `45-54`, `55-64`, `65+` or `Unknown`.
    pub age_range: String,
    /// `female`, `male` or `unknown`.
    pub gender: String,
    /// 0 to 1.
    pub impression_share: f64,
}

impl Table for PoliticalAd {
    const NAME: &'static str = "meta/ads";
}
impl Table for AdDeliveryByRegion {
    const NAME: &'static str = "meta/ad_delivery_by_region";
}
impl Table for AdDemographic {
    const NAME: &'static str = "meta/ad_demographics";
}

/// Which text of an ad's creative a row is (`ad_creative_*` fields of the Ad Library API).
/// Stored as `body`, `link_title`, `link_description` or `link_caption`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdTextKind {
    /// The main text (`ad_creative_bodies`).
    Body,
    /// The headline of the link card (`ad_creative_link_titles`).
    LinkTitle,
    /// The line under the headline (`ad_creative_link_descriptions`).
    LinkDescription,
    /// The small text on the link card, often the site's address (`ad_creative_link_captions`).
    LinkCaption,
}

/// One row of `ad_texts_<year>.parquet` (step 11b): one text of one ad. An ad with several
/// versions of its creative has one row per version (`position` 0, 1, ...). Kept in `data/` only:
/// the site shows texts cut, with `@mentions` removed (step 13, risk #11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdText {
    pub ad_id: u64,
    pub text_kind: AdTextKind,
    /// The version's place in Meta's list, from 0.
    pub position: u32,
    pub text: String,
}

impl Table for AdText {
    const NAME: &'static str = "meta/ad_texts";
}

/// One row of `ad_name_search_results_<year>.parquet` (step 11c): an ad the Ad Library returned
/// when searched for a candidate's ballot name (`search_terms`, exact phrase). The ad **mentions**
/// the candidate, for or against: it is not the candidate's own ad. Who paid is in `ads`
/// (`disclaimer`, and `candidate_id` when the disclaimer links). One row per (ad, candidate):
/// an ad naming both candidates has two.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdNameSearchResult {
    pub ad_id: u64,
    /// The candidate whose name was searched.
    pub candidate_id: u64,
    /// The name as searched: the candidate's `ballot_name` (`LULA`).
    pub search_terms: String,
}

impl Table for AdNameSearchResult {
    const NAME: &'static str = "meta/ad_name_search_results";
}
