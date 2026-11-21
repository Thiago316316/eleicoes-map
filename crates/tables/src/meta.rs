//! Tables built from Meta's data by `ingest-ads`, under `data/processed/meta/`.
//!
//! For now the only source is the **Meta Ad Library Report**, a ZIP of CSVs downloaded by
//! hand from facebook.com/ads/library/report (no API, no token). It has one row per
//! advertiser: a Facebook **page** plus the **disclaimer** ("paid for by" text). For
//! 2026 campaigns the disclaimer names the campaign the way the TSE does:
//! `ELEICAO 2026 FLAVIO NANTES BOLSONARO PRESIDENTE`, sometimes with the campaign CNPJ.
//! That is how a page is linked to a candidate (roadmap step 9d).
//!
//! Privacy (risk #11): small advertisers in the Report can be private people. Only rows
//! linked to a candidate are written; every other advertiser stays in `data/raw/`.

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
