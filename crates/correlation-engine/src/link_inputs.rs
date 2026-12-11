//! Reads what step 12b needs from the tables in `data/processed/`: the ads' owners, the Report's
//! pages, the name search hits, what can be read of each hit's ad, and every ballot name.
//!
//! # What this file does, function by function
//!
//! 1. [`read_link_inputs`]: the whole set, for one election year.
//!    1. [`read_ads`]: each ad's page and disclaimer link; the page name and disclaimer of the
//!       searched ads.
//!       - [`ad_link_facts`]: one ad → what decides its owner.
//!    2. [`read_searched_ad_texts`]: the texts of the searched ads (the big `ad_texts`, in batches).
//!    3. [`visible_texts`]: the two above, joined per ad.
//!    4. [`read_advertiser_pages`]: the Report's (page, candidate) links.
//!    5. [`read_ballot_names`]: every candidate's ballot name, once each.
//!
//! The page names and disclaimers are read only for the searched ads (they decide whether a name
//! shows), and stay in memory: [`crate::links`] writes only ids (risk #11).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use anyhow::Result;
use tables::meta::{AdNameSearchResult, AdText, CandidateAdvertiser, PoliticalAd};
use tables::tse::Candidate;

use crate::links::{AdLinkFacts, AdvertiserPage, VisibleAdText};

/// Everything step 12b reads.
#[derive(Debug, Default)]
pub struct LinkInputs {
    pub ads: Vec<AdLinkFacts>,
    pub advertiser_pages: Vec<AdvertiserPage>,
    pub hits: Vec<AdNameSearchResult>,
    pub visible_texts: HashMap<u64, VisibleAdText>,
    pub ballot_names: Vec<String>,
}

/// A searched ad's page name and disclaimer.
type PageNames = HashMap<u64, (String, Option<String>)>;

/// Reads the tables of `year`; a missing table stops the run.
pub fn read_link_inputs(root: &Path, year: u16) -> Result<LinkInputs> {
    let hits: Vec<AdNameSearchResult> = tables::read_all(root, year)?;
    let searched: HashSet<u64> = hits.iter().map(|hit| hit.ad_id).collect();
    let (ads, page_names) = read_ads(root, year, &searched)?;
    let texts = read_searched_ad_texts(root, year, &searched)?;
    Ok(LinkInputs {
        ads,
        advertiser_pages: read_advertiser_pages(root, year)?,
        hits,
        visible_texts: visible_texts(&page_names, &texts),
        ballot_names: read_ballot_names(root, year)?,
    })
}

/// Every ad's [`AdLinkFacts`], and the page name and disclaimer of the `searched` ones.
fn read_ads(root: &Path, year: u16, searched: &HashSet<u64>) -> Result<(Vec<AdLinkFacts>, PageNames)> {
    let mut facts = Vec::new();
    let mut page_names = PageNames::new();
    for batch in tables::read_batches::<PoliticalAd>(root, year)? {
        for political_ad in batch? {
            facts.push(ad_link_facts(&political_ad));
            if searched.contains(&political_ad.ad_id) {
                page_names.insert(
                    political_ad.ad_id,
                    (political_ad.page_name, political_ad.disclaimer),
                );
            }
        }
    }
    Ok((facts, page_names))
}

/// The ad's page, and its disclaimer's candidate with how it was linked.
fn ad_link_facts(political_ad: &PoliticalAd) -> AdLinkFacts {
    AdLinkFacts {
        ad_id: political_ad.ad_id,
        page_id: political_ad.page_id,
        disclaimer_link: political_ad.candidate_id.zip(political_ad.link_method),
    }
}

/// Ad id → its texts, in table order, for the `searched` ads only.
fn read_searched_ad_texts(
    root: &Path,
    year: u16,
    searched: &HashSet<u64>,
) -> Result<HashMap<u64, Vec<String>>> {
    let mut texts: HashMap<u64, Vec<String>> = HashMap::new();
    for batch in tables::read_batches::<AdText>(root, year)? {
        for ad_text in batch? {
            if searched.contains(&ad_text.ad_id) {
                texts.entry(ad_text.ad_id).or_default().push(ad_text.text);
            }
        }
    }
    Ok(texts)
}

/// Ad id → what can be read of it, for every searched ad in `ads` (an ad without texts has only
/// its names).
fn visible_texts(page_names: &PageNames, texts: &HashMap<u64, Vec<String>>) -> HashMap<u64, VisibleAdText> {
    page_names
        .iter()
        .map(|(ad_id, (page_name, disclaimer))| {
            let ad_texts = texts.get(ad_id).map_or(&[][..], Vec::as_slice);
            (
                *ad_id,
                VisibleAdText::new(ad_texts, page_name, disclaimer.as_deref()),
            )
        })
        .collect()
}

/// The Report's links of a page to a candidate.
fn read_advertiser_pages(root: &Path, year: u16) -> Result<Vec<AdvertiserPage>> {
    Ok(tables::read_all::<CandidateAdvertiser>(root, year)?
        .into_iter()
        .map(|advertiser| AdvertiserPage {
            page_id: advertiser.page_id,
            candidate_id: advertiser.candidate_id,
        })
        .collect())
}

/// Every ballot name of the year's candidates (every office and round), once each.
fn read_ballot_names(root: &Path, year: u16) -> Result<Vec<String>> {
    let mut names = BTreeSet::new();
    for batch in tables::read_batches::<Candidate>(root, year)? {
        names.extend(batch?.into_iter().map(|candidate| candidate.ballot_name));
    }
    Ok(names.into_iter().collect())
}
