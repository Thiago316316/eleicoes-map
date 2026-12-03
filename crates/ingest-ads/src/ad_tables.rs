//! Step 9c: the raw API answers in `data/raw/meta/ads/<sample>/` → the tables `ads`,
//! `ad_delivery_by_region`, `ad_demographics`, `ad_texts` and `ad_name_search_results` (step 11c).
//! Offline: only reads saved files.
//!
//! # What this file does, function by function
//!
//! 1. [`sample_folders`]: every finished sample folder (not `<sample>.part`).
//! 2. [`read_samples`]: every answer of every sample → rows, each ad once.
//!    - [`sorted_answer_files`]: a sample's `.json` answers, in name order.
//!    - [`add_answer`]: one answer's ads → rows.
//!      - [`read_saved_answer`]: one answer's request and ads.
//!      - [`add_name_search_result`]: for a name search, whose name found the ad (step 11c).
//!      - [`add_ad`]: one ad → its rows in the four tables.
//!        1. [`check_currency`]: spend in reais, or the run stops.
//!        2. [`detail_rows::add_region_shares`]: where it was seen, by state.
//!        3. [`detail_rows::add_texts`]: its texts, by kind and position.
//!        4. [`detail_rows::add_demographics`]: who saw it, by age and gender.
//!        5. [`political_ad`]: the ad's own row.
//!           - [`link_to_candidate`]: its disclaimer, linked by the Report's rules.
//!           - [`range`]: a lower–upper range sent as text.
//! 3. [`raw_ad`]: the answers as saved; [`api_values`]: reading their numbers and dates;
//!    [`detail_rows`]: an ad's region, text and demographic rows.
//!
//! # The API's values
//!
//! Meta sends every number as text (`"150000"`, and shares like `"1.0E-6"`), and leaves
//! out an upper bound for the top bucket. Anything else unexpected (another currency,
//! a date that isn't `yyyy-mm-dd`, a share outside 0–1) stops the run, so a format
//! change can't turn into wrong numbers.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::BufReader;
use std::mem;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use tables::meta::{
    AdDeliveryByRegion, AdDemographic, AdNameSearchResult, AdText, AdvertiserLinkMethod, PoliticalAd,
};

use crate::disclaimer_matching::{DisclaimerMatch, DisclaimerMatcher};

use api_values::{iso_date, parse_id, range};
use detail_rows::{add_demographics, add_region_shares, add_texts, texts_by_kind};
use raw_ad::{RawAd, SavedAnswer, SavedRequest};

mod api_values;
mod detail_rows;
mod raw_ad;

/// Every spend in the first sample was in reais. Another currency would need converting.
const EXPECTED_CURRENCY: &str = "BRL";

/// The rows of the three tables, plus what the summary needs.
#[derive(Default)]
pub struct AdRows {
    pub ads: Vec<PoliticalAd>,
    pub regions: Vec<AdDeliveryByRegion>,
    pub demographics: Vec<AdDemographic>,
    pub texts: Vec<AdText>,
    /// Ads found by a search for a candidate's name (step 11c), each (ad, candidate) once.
    pub name_search_results: Vec<AdNameSearchResult>,
    /// Ads found in more than one answer (kept once).
    pub repeated_ads: usize,
    /// Regions with no state, and how many ads reached each: `Unknown` and abroad.
    pub regions_without_state: BTreeMap<String, usize>,
}

/// Every sample folder under `data/raw/meta/ads/`, by name.
pub fn sample_folders(root: &Path) -> Result<Vec<PathBuf>> {
    let folder = root.join("raw/meta/ads");
    if !folder.exists() {
        return Ok(Vec::new());
    }
    let mut samples = Vec::new();
    for entry in fs::read_dir(&folder).with_context(|| format!("reading {}", folder.display()))? {
        let path = entry?.path();
        // `<sample>.part` is a fetch still running or one that failed: not read.
        let unfinished = path.extension().is_some_and(|extension| extension == "part");
        if path.is_dir() && !unfinished {
            samples.push(path);
        }
    }
    samples.sort();
    Ok(samples)
}

/// Reads every answer of every sample into rows. An ad found twice (two samples, or
/// two requests) is kept once, from the first file in name order.
pub fn read_samples(samples: &[PathBuf], matcher: &DisclaimerMatcher) -> Result<AdRows> {
    let mut rows = AdRows::default();
    let mut seen = HashSet::new();
    for sample in samples {
        let sample_name = sample
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        for answer in sorted_answer_files(sample)? {
            add_answer(&mut rows, &mut seen, &sample_name, matcher, &answer)?;
        }
    }
    // The same ad can come back in two answers of one search.
    rows.name_search_results
        .sort_by_key(|result| (result.candidate_id, result.ad_id));
    rows.name_search_results
        .dedup_by_key(|result| (result.candidate_id, result.ad_id));
    Ok(rows)
}

/// Every ad of one saved answer → rows; for a name search, also which candidate it was found for
/// (even when the ad itself was already kept from another answer).
fn add_answer(
    rows: &mut AdRows,
    seen: &mut HashSet<u64>,
    sample_name: &str,
    matcher: &DisclaimerMatcher,
    answer: &Path,
) -> Result<()> {
    let SavedAnswer { request, data } = read_saved_answer(answer)?;
    for raw in data {
        let ad_id = raw.ad_id.clone();
        add_name_search_result(&mut rows.name_search_results, &request, &ad_id)
            .and_then(|()| add_ad(rows, seen, sample_name, matcher, raw))
            .with_context(|| format!("ad {ad_id} in {}", answer.display()))?;
    }
    Ok(())
}

/// For an answer of a name search: the ad was found for that candidate's name.
fn add_name_search_result(
    results: &mut Vec<AdNameSearchResult>,
    request: &SavedRequest,
    ad_id: &str,
) -> Result<()> {
    let Some(candidate_id) = request.searched_candidate_id else {
        return Ok(());
    };
    let search_terms = request
        .search_terms
        .clone()
        .context("a name search saved without its search_terms")?;
    results.push(AdNameSearchResult {
        ad_id: parse_id(ad_id)?,
        candidate_id,
        search_terms,
    });
    Ok(())
}

/// The `.json` files in a sample folder, in name order.
fn sorted_answer_files(sample: &Path) -> Result<Vec<PathBuf>> {
    let mut answers: Vec<PathBuf> = fs::read_dir(sample)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    answers.retain(|path| path.extension().is_some_and(|extension| extension == "json"));
    answers.sort();
    Ok(answers)
}

/// One saved answer; not one stops the run.
fn read_saved_answer(answer: &Path) -> Result<SavedAnswer> {
    let file = File::open(answer).with_context(|| format!("opening {}", answer.display()))?;
    serde_json::from_reader(BufReader::new(file))
        .with_context(|| format!("{} is not a saved API answer", answer.display()))
}

/// One ad → its rows in the four tables; an ad already seen is only counted.
fn add_ad(
    rows: &mut AdRows,
    seen: &mut HashSet<u64>,
    sample: &str,
    matcher: &DisclaimerMatcher,
    mut raw: RawAd,
) -> Result<()> {
    let ad_id = parse_id(&raw.ad_id)?;
    if !seen.insert(ad_id) {
        rows.repeated_ads += 1;
        return Ok(());
    }
    check_currency(raw.currency.as_deref())?;
    add_region_shares(rows, ad_id, mem::take(&mut raw.delivery_by_region))?;
    add_texts(&mut rows.texts, ad_id, texts_by_kind(&mut raw))?;
    add_demographics(
        &mut rows.demographics,
        ad_id,
        mem::take(&mut raw.demographic_distribution),
    )?;
    rows.ads.push(political_ad(ad_id, sample, matcher, raw)?);
    Ok(())
}

/// Spend must be in [`EXPECTED_CURRENCY`] (an ad with no spend has no currency).
fn check_currency(currency: Option<&str>) -> Result<()> {
    if let Some(currency) = currency {
        ensure!(
            currency == EXPECTED_CURRENCY,
            "spend in {currency}, not {EXPECTED_CURRENCY}"
        );
    }
    Ok(())
}

/// The ad's row: page, disclaimer and the candidate it links to, dates, ranges, platforms.
fn political_ad(ad_id: u64, sample: &str, matcher: &DisclaimerMatcher, raw: RawAd) -> Result<PoliticalAd> {
    let (candidate_id, link_method) = link_to_candidate(matcher, raw.bylines.as_deref());
    let (spend_lower_reais, spend_upper_reais) = range(raw.spend.as_ref())?;
    let (impressions_lower, impressions_upper) = range(raw.impressions.as_ref())?;
    let (audience_size_lower, audience_size_upper) = range(raw.estimated_audience_size.as_ref())?;
    Ok(PoliticalAd {
        ad_id,
        sample: sample.to_owned(),
        page_id: parse_id(&raw.page_id)?,
        page_name: raw.page_name,
        disclaimer: raw.bylines,
        candidate_id,
        link_method,
        creation_date: iso_date(&raw.ad_creation_time)?,
        delivery_start_date: iso_date(&raw.ad_delivery_start_time)?,
        delivery_stop_date: raw.ad_delivery_stop_time.as_deref().map(iso_date).transpose()?,
        spend_lower_reais,
        spend_upper_reais,
        impressions_lower,
        impressions_upper,
        audience_size_lower,
        audience_size_upper,
        platforms: raw.publisher_platforms.join(","),
        languages: raw.languages.join(","),
    })
}

/// The candidate (and how) the disclaimer links to; nothing if none or homonyms.
fn link_to_candidate(
    matcher: &DisclaimerMatcher,
    disclaimer: Option<&str>,
) -> (Option<u64>, Option<AdvertiserLinkMethod>) {
    match disclaimer.map(|text| matcher.match_disclaimer(text)) {
        Some(DisclaimerMatch::Linked {
            candidate_id, method, ..
        }) => (Some(candidate_id), Some(method)),
        _ => (None, None),
    }
}

#[cfg(test)]
mod tests;
