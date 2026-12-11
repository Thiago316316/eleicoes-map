//! Step 12b: which ads are a candidate's own, and which only mention them. Pure rules: the tables
//! are read by [`crate::link_inputs`].
//!
//! # What this file does, function by function
//!
//! 1. [`own_ads`]: every ad that is one candidate's own, sorted by ad.
//!    - [`pages_of_one_candidate`]: the pages linked to a single candidate, and who it is.
//!    - [`own_ad`]: one ad's owner: its disclaimer's candidate, or else its page's.
//! 2. [`mentions`]: the name search hits that are mentions, sorted by ad and candidate.
//!    - [`owners_by_ad`]: the owner of each own ad.
//!    - [`mention_of_hit`]: one hit → its mention, or none.
//!      - [`name_sighting::longer_ballot_names`]: the other ballot names that contain the name.
//!      - [`name_sighting::name_sighting`]: where the name shows in the ad.
//!
//! # The rules (`docs/site_data.md` §5, items)
//!
//! - **Own ad:** the disclaimer names the candidate (`ads.candidate_id`, from `ingest-ads`); or else
//!   the ad runs on a page linked to that candidate alone (`own_page`: mostly pre-campaign ads, whose
//!   disclaimer has no `2026`). A page linked to several candidates is shared: its ads that the
//!   disclaimer doesn't link go to no one.
//! - **Mention:** a name search hit that isn't the named candidate's own ad. Dropped when the name
//!   shows (texts, page name, disclaimer) only inside another candidate's ballot name: `CADU DE
//!   LULA` in a search for `LULA`. A hit where the name doesn't show at all is kept: Meta found it
//!   in the image or the video (`name_in_text` false).

mod name_sighting;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use tables::engine::{CandidateMention, CandidateOwnAd, OwnAdLinkMethod};
use tables::meta::{AdNameSearchResult, AdvertiserLinkMethod};

pub use name_sighting::VisibleAdText;

/// What decides an ad's owner: its page, and the candidate its disclaimer links to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdLinkFacts {
    pub ad_id: u64,
    pub page_id: u64,
    pub disclaimer_link: Option<(u64, AdvertiserLinkMethod)>,
}

/// A page of the Report linked to a candidate (`candidate_advertisers`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdvertiserPage {
    pub page_id: u64,
    pub candidate_id: u64,
}

/// Each ad that has an owner, once, sorted by `ad_id`.
pub fn own_ads(ads: &[AdLinkFacts], advertiser_pages: &[AdvertiserPage]) -> Vec<CandidateOwnAd> {
    let page_owners = pages_of_one_candidate(advertiser_pages);
    let mut owned: Vec<CandidateOwnAd> = ads
        .iter()
        .filter_map(|link_facts| own_ad(link_facts, &page_owners))
        .collect();
    owned.sort_by_key(|own| own.ad_id);
    owned.dedup_by_key(|own| own.ad_id);
    owned
}

/// Page id → its candidate, for the pages linked to exactly one candidate.
fn pages_of_one_candidate(advertiser_pages: &[AdvertiserPage]) -> HashMap<u64, u64> {
    let mut candidates_by_page: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
    for page in advertiser_pages {
        candidates_by_page
            .entry(page.page_id)
            .or_default()
            .insert(page.candidate_id);
    }
    candidates_by_page
        .into_iter()
        .filter_map(
            |(page_id, candidates)| match Vec::from_iter(candidates).as_slice() {
                [candidate_id] => Some((page_id, *candidate_id)),
                _ => None,
            },
        )
        .collect()
}

/// The disclaimer's candidate first; else the page's, when the page has a single one.
fn own_ad(link_facts: &AdLinkFacts, page_owners: &HashMap<u64, u64>) -> Option<CandidateOwnAd> {
    let (candidate_id, link_method) = match link_facts.disclaimer_link {
        Some((candidate_id, disclaimer_link)) => (candidate_id, disclaimer_link.into()),
        None => (*page_owners.get(&link_facts.page_id)?, OwnAdLinkMethod::OwnPage),
    };
    Some(CandidateOwnAd {
        ad_id: link_facts.ad_id,
        candidate_id,
        link_method,
    })
}

/// The hits that are mentions, sorted by `ad_id` then `candidate_id`. `visible_texts` holds what
/// can be read of each hit's ad; `ballot_names` every candidate's.
pub fn mentions(
    hits: &[AdNameSearchResult],
    own: &[CandidateOwnAd],
    visible_texts: &HashMap<u64, VisibleAdText>,
    ballot_names: &[String],
) -> Vec<CandidateMention> {
    let owners = owners_by_ad(own);
    let mut longer_names_by_term: HashMap<&str, Vec<Vec<String>>> = HashMap::new();
    let mut found = Vec::new();
    for hit in hits {
        let longer_names = longer_names_by_term
            .entry(&hit.search_terms)
            .or_insert_with(|| name_sighting::longer_ballot_names(&hit.search_terms, ballot_names));
        let visible = visible_texts.get(&hit.ad_id).cloned().unwrap_or_default();
        found.extend(mention_of_hit(
            hit,
            owners.get(&hit.ad_id).copied(),
            &visible,
            longer_names,
        ));
    }
    found.sort_by_key(|mention| (mention.ad_id, mention.candidate_id));
    found
}

/// Ad id → the candidate whose own ad it is.
fn owners_by_ad(own: &[CandidateOwnAd]) -> HashMap<u64, u64> {
    own.iter()
        .map(|own_ad| (own_ad.ad_id, own_ad.candidate_id))
        .collect()
}

/// The hit as a mention; none when it is the candidate's own ad, or when the name shows only inside
/// another candidate's ballot name.
fn mention_of_hit(
    hit: &AdNameSearchResult,
    owner: Option<u64>,
    visible: &VisibleAdText,
    longer_names: &[Vec<String>],
) -> Option<CandidateMention> {
    if owner == Some(hit.candidate_id) {
        return None;
    }
    let sighting = name_sighting::name_sighting(&hit.search_terms, longer_names, visible);
    if sighting.only_inside_longer_names() {
        return None;
    }
    Some(CandidateMention {
        ad_id: hit.ad_id,
        candidate_id: hit.candidate_id,
        search_terms: hit.search_terms.clone(),
        by_candidate_id: owner,
        name_in_text: sighting.in_texts,
    })
}

#[cfg(test)]
mod tests;
