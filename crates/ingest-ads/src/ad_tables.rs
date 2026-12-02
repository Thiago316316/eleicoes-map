//! Step 9c: the raw API answers in `data/raw/meta/ads/<sample>/` → the tables `ads`,
//! [`ad_delivery_by_region`], `ad_demographics` and `ad_texts`. Offline: only reads saved files.
//!
//! # What this file does, function by function
//!
//! 1. [`sample_folders`]: every finished sample folder (not `<sample>.part`).
//! 2. [`read_samples`]: every answer of every sample → rows, each ad once.
//!    - [`sorted_answer_files`]: a sample's `.json` answers, in name order.
//!    - [`read_saved_answer`]: one answer's ads.
//!    - [`add_ad`]: one ad → its rows in the four tables.
//!      1. [`check_currency`]: spend in reais, or the run stops.
//!      2. [`add_region_shares`]: where it was seen, by state.
//!      3. [`add_texts`]: its texts, by kind and position.
//!         - [`texts_by_kind`]: the four text lists of the ad.
//!      4. [`add_demographics`]: who saw it, by age and gender.
//!      5. [`political_ad`]: the ad's own row.
//!         - [`link_to_candidate`]: its disclaimer, linked by the Report's rules.
//!         - [`range`]: a lower–upper range sent as text.
//! 3. [`raw_ad`]: the answers as saved; [`api_values`]: reading their numbers and dates.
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
    AdDeliveryByRegion, AdDemographic, AdText, AdTextKind, AdvertiserLinkMethod, PoliticalAd,
};

use crate::disclaimer_matching::{DisclaimerMatch, DisclaimerMatcher};
use crate::report_files::REGION_STATES;

use api_values::{iso_date, parse_id, parse_share, range};
use raw_ad::{RawAd, RawDemographicShare, RawRegionShare, SavedAnswer};

mod api_values;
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
            for raw in read_saved_answer(&answer)?.data {
                let ad_id = raw.ad_id.clone();
                add_ad(&mut rows, &mut seen, &sample_name, matcher, raw)
                    .with_context(|| format!("ad {ad_id} in {}", answer.display()))?;
            }
        }
    }
    Ok(rows)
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

/// One row per region the ad reached. Regions with no state (`Unknown`, abroad) are kept
/// with no state, and counted for the summary.
fn add_region_shares(rows: &mut AdRows, ad_id: u64, shares: Vec<RawRegionShare>) -> Result<()> {
    for share in shares {
        let state_abbreviation = REGION_STATES
            .iter()
            .find(|(name, _)| *name == share.region)
            .and_then(|(_, state)| *state);
        if state_abbreviation.is_none() {
            *rows
                .regions_without_state
                .entry(share.region.clone())
                .or_default() += 1;
        }
        rows.regions.push(AdDeliveryByRegion {
            ad_id,
            state_abbreviation: state_abbreviation.map(str::to_owned),
            impression_share: parse_share(&share.percentage)?,
            region_name: share.region,
        });
    }
    Ok(())
}

/// The ad's four text lists, taken out of it, with their kind.
fn texts_by_kind(raw: &mut RawAd) -> [(AdTextKind, Vec<String>); 4] {
    [
        (AdTextKind::Body, mem::take(&mut raw.ad_creative_bodies)),
        (AdTextKind::LinkTitle, mem::take(&mut raw.ad_creative_link_titles)),
        (
            AdTextKind::LinkDescription,
            mem::take(&mut raw.ad_creative_link_descriptions),
        ),
        (
            AdTextKind::LinkCaption,
            mem::take(&mut raw.ad_creative_link_captions),
        ),
    ]
}

/// One row per text, numbered by its position in its list (one per version of the creative).
fn add_texts(texts: &mut Vec<AdText>, ad_id: u64, by_kind: [(AdTextKind, Vec<String>); 4]) -> Result<()> {
    for (text_kind, kind_texts) in by_kind {
        for (position, text) in kind_texts.into_iter().enumerate() {
            texts.push(AdText {
                ad_id,
                text_kind,
                position: u32::try_from(position)?,
                text,
            });
        }
    }
    Ok(())
}

/// One row per (age range, gender) the ad reached.
fn add_demographics(
    demographics: &mut Vec<AdDemographic>,
    ad_id: u64,
    shares: Vec<RawDemographicShare>,
) -> Result<()> {
    for share in shares {
        demographics.push(AdDemographic {
            ad_id,
            impression_share: parse_share(&share.percentage)?,
            age_range: share.age,
            gender: share.gender,
        });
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
