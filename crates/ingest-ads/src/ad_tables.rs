//! Step 9c: the raw API answers in `data/raw/meta/ads/<sample>/` → the tables `ads`,
//! `ad_delivery_by_region` and `ad_demographics`. Offline: only reads saved files.
//!
//! Meta sends every number as text (`"150000"`, and shares like `"1.0E-6"`), and leaves
//! out an upper bound for the top bucket. Anything else unexpected (another currency,
//! a date that isn't `yyyy-mm-dd`, a share outside 0–1) stops the run, so a format
//! change can't turn into wrong numbers.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use tables::meta::{AdDeliveryByRegion, AdDemographic, AdText, AdTextKind, PoliticalAd};

use crate::disclaimer_matching::{DisclaimerMatch, DisclaimerMatcher};
use crate::report_files::REGION_STATES;

/// Every spend in the first sample was in reais. Another currency would need converting.
const EXPECTED_CURRENCY: &str = "BRL";

/// One saved answer: what we asked (kept for the record) and the ads.
#[derive(Debug, Deserialize)]
struct SavedAnswer {
    data: Vec<RawAd>,
}

/// One ad as the API sends it. Only the fields we asked for (see `ad_library_api::FIELDS`).
#[derive(Debug, Deserialize)]
struct RawAd {
    /// The API calls it `id`.
    #[serde(rename = "id")]
    ad_id: String,
    page_id: String,
    page_name: String,
    bylines: Option<String>,
    ad_creation_time: String,
    ad_delivery_start_time: String,
    ad_delivery_stop_time: Option<String>,
    currency: Option<String>,
    spend: Option<RawRange>,
    impressions: Option<RawRange>,
    estimated_audience_size: Option<RawRange>,
    #[serde(default)]
    publisher_platforms: Vec<String>,
    #[serde(default)]
    languages: Vec<String>,
    #[serde(default)]
    delivery_by_region: Vec<RawRegionShare>,
    #[serde(default)]
    demographic_distribution: Vec<RawDemographicShare>,
    /// The texts (step 11b); missing in answers fetched before.
    #[serde(default)]
    ad_creative_bodies: Vec<String>,
    #[serde(default)]
    ad_creative_link_titles: Vec<String>,
    #[serde(default)]
    ad_creative_link_descriptions: Vec<String>,
    #[serde(default)]
    ad_creative_link_captions: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RawRange {
    lower_bound: Option<String>,
    upper_bound: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawRegionShare {
    region: String,
    percentage: String,
}

#[derive(Debug, Deserialize)]
struct RawDemographicShare {
    age: String,
    gender: String,
    percentage: String,
}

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
        let mut answers: Vec<PathBuf> = fs::read_dir(sample)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<_, _>>()?;
        answers.retain(|path| path.extension().is_some_and(|extension| extension == "json"));
        answers.sort();
        for answer in answers {
            let file = File::open(&answer).with_context(|| format!("opening {}", answer.display()))?;
            let saved: SavedAnswer = serde_json::from_reader(BufReader::new(file))
                .with_context(|| format!("{} is not a saved API answer", answer.display()))?;
            for raw in saved.data {
                let ad_id = raw.ad_id.clone();
                add_ad(&mut rows, &mut seen, &sample_name, matcher, raw)
                    .with_context(|| format!("ad {ad_id} in {}", answer.display()))?;
            }
        }
    }
    Ok(rows)
}

fn add_ad(
    rows: &mut AdRows,
    seen: &mut HashSet<u64>,
    sample: &str,
    matcher: &DisclaimerMatcher,
    raw: RawAd,
) -> Result<()> {
    let ad_id = parse_id(&raw.ad_id)?;
    if !seen.insert(ad_id) {
        rows.repeated_ads += 1;
        return Ok(());
    }
    if let Some(currency) = &raw.currency {
        ensure!(
            currency == EXPECTED_CURRENCY,
            "spend in {currency}, not {EXPECTED_CURRENCY}"
        );
    }
    let (candidate_id, link_method) = match raw.bylines.as_deref().map(|text| matcher.match_disclaimer(text))
    {
        Some(DisclaimerMatch::Linked {
            candidate_id, method, ..
        }) => (Some(candidate_id), Some(method)),
        _ => (None, None),
    };
    let (spend_lower_reais, spend_upper_reais) = range(raw.spend.as_ref())?;
    let (impressions_lower, impressions_upper) = range(raw.impressions.as_ref())?;
    let (audience_size_lower, audience_size_upper) = range(raw.estimated_audience_size.as_ref())?;

    for share in raw.delivery_by_region {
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
    for (text_kind, texts) in [
        (AdTextKind::Body, raw.ad_creative_bodies),
        (AdTextKind::LinkTitle, raw.ad_creative_link_titles),
        (AdTextKind::LinkDescription, raw.ad_creative_link_descriptions),
        (AdTextKind::LinkCaption, raw.ad_creative_link_captions),
    ] {
        for (position, text) in texts.into_iter().enumerate() {
            rows.texts.push(AdText {
                ad_id,
                text_kind,
                position: u32::try_from(position)?,
                text,
            });
        }
    }
    for share in raw.demographic_distribution {
        rows.demographics.push(AdDemographic {
            ad_id,
            impression_share: parse_share(&share.percentage)?,
            age_range: share.age,
            gender: share.gender,
        });
    }
    rows.ads.push(PoliticalAd {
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
    });
    Ok(())
}

/// An id sent as text: digits only.
fn parse_id(text: &str) -> Result<u64> {
    ensure!(
        !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()),
        "not an id: {text:?}"
    );
    Ok(text.parse()?)
}

/// `{"lower_bound": "100", "upper_bound": "199"}` → (100, 199). A missing range or bound
/// stays `None`; a bound that isn't a whole number is an error.
fn range(raw: Option<&RawRange>) -> Result<(Option<u64>, Option<u64>)> {
    let Some(raw) = raw else {
        return Ok((None, None));
    };
    let bound = |text: &Option<String>| text.as_deref().map(parse_id).transpose();
    let (lower, upper) = (bound(&raw.lower_bound)?, bound(&raw.upper_bound)?);
    if let (Some(lower), Some(upper)) = (lower, upper) {
        ensure!(lower <= upper, "range {lower}–{upper} is upside down");
    }
    Ok((lower, upper))
}

/// A share sent as text, `"0.067639"` or `"1.0E-6"`, checked to be within 0–1.
fn parse_share(text: &str) -> Result<f64> {
    let share: f64 = text.parse().with_context(|| format!("not a share: {text:?}"))?;
    ensure!((0.0..=1.0).contains(&share), "share {share} is outside 0–1");
    Ok(share)
}

/// The API sends `yyyy-mm-dd`; that is kept as is, after checking it.
fn iso_date(text: &str) -> Result<String> {
    let is_iso_date = text.len() == 10
        && text.char_indices().all(|(position, character)| {
            if position == 4 || position == 7 {
                character == '-'
            } else {
                character.is_ascii_digit()
            }
        });
    if !is_iso_date {
        bail!("not a yyyy-mm-dd date: {text:?}");
    }
    Ok(text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disclaimer_matching::CampaignCandidate;
    use tables::meta::AdvertiserLinkMethod;

    fn matcher() -> DisclaimerMatcher {
        DisclaimerMatcher::new([CampaignCandidate {
            candidate_id: 7,
            full_name: "FLÁVIO NANTES BOLSONARO".into(),
            office_code: 1,
            campaign_cnpj: None,
        }])
    }

    /// The first ad of the 2026-11-21 sample, shortened.
    const AD_JSON: &str = r#"{
        "id": "860512573792126", "page_id": "156951837773645", "page_name": "Flavio Bolsonaro",
        "bylines": "ELEIÇÃO 2026 FLAVIO NANTES BOLSONARO PRESIDENTE",
        "ad_creation_time": "2026-10-22", "ad_delivery_start_time": "2026-10-22",
        "ad_delivery_stop_time": "2026-10-24", "currency": "BRL",
        "spend": {"lower_bound": "150000", "upper_bound": "174999"},
        "impressions": {"lower_bound": "1000000"},
        "estimated_audience_size": {"lower_bound": "1000001"},
        "publisher_platforms": ["facebook", "instagram"], "languages": ["pt"],
        "delivery_by_region": [{"percentage": "0.9", "region": "São Paulo (state)"},
                               {"percentage": "0.1", "region": "Rivera Department"}],
        "demographic_distribution": [{"age": "18-24", "gender": "female", "percentage": "1.0E-6"}],
        "ad_creative_bodies": ["Vote 22!", "Vote 22 no domingo!"], "ad_creative_link_titles": ["Flávio 22"]
    }"#;

    fn rows_from(ads_json: &[&str]) -> Result<AdRows> {
        let mut rows = AdRows::default();
        let mut seen = HashSet::new();
        for ad_json in ads_json {
            let raw: RawAd = serde_json::from_str(ad_json).unwrap();
            add_ad(&mut rows, &mut seen, "sample", &matcher(), raw)?;
        }
        Ok(rows)
    }

    #[test]
    fn an_ad_becomes_rows_in_the_three_tables() {
        let rows = rows_from(&[AD_JSON]).unwrap();
        let political_ad = &rows.ads[0];
        assert_eq!(political_ad.ad_id, 860_512_573_792_126);
        assert_eq!(
            (political_ad.candidate_id, political_ad.link_method),
            (Some(7), Some(AdvertiserLinkMethod::CandidateName))
        );
        assert_eq!(
            (political_ad.spend_lower_reais, political_ad.spend_upper_reais),
            (Some(150_000), Some(174_999))
        );
        // Top bucket: no upper bound.
        assert_eq!(
            (political_ad.impressions_lower, political_ad.impressions_upper),
            (Some(1_000_000), None)
        );
        assert_eq!(political_ad.platforms, "facebook,instagram");
        assert_eq!(political_ad.delivery_stop_date.as_deref(), Some("2026-10-24"));

        assert_eq!(rows.regions[0].state_abbreviation.as_deref(), Some("SP"));
        // A Uruguayan department: kept with its name, no state.
        assert_eq!(rows.regions[1].state_abbreviation, None);
        assert_eq!(rows.regions_without_state.get("Rivera Department"), Some(&1));
        assert!((rows.demographics[0].impression_share - 0.000_001).abs() < 1e-12);

        let texts: Vec<(AdTextKind, u32, &str)> = rows
            .texts
            .iter()
            .map(|ad_text| (ad_text.text_kind, ad_text.position, ad_text.text.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                (AdTextKind::Body, 0, "Vote 22!"),
                (AdTextKind::Body, 1, "Vote 22 no domingo!"),
                (AdTextKind::LinkTitle, 0, "Flávio 22"),
            ]
        );
    }

    #[test]
    fn the_same_ad_twice_is_kept_once() {
        let rows = rows_from(&[AD_JSON, AD_JSON]).unwrap();
        assert_eq!((rows.ads.len(), rows.repeated_ads), (1, 1));
        assert_eq!(rows.regions.len(), 2);
    }

    #[test]
    fn a_party_ad_on_the_page_gets_no_candidate() {
        let party_ad = AD_JSON.replace(
            "ELEIÇÃO 2026 FLAVIO NANTES BOLSONARO PRESIDENTE",
            "Partido Liberal",
        );
        let rows = rows_from(&[&party_ad]).unwrap();
        assert_eq!((rows.ads[0].candidate_id, rows.ads[0].link_method), (None, None));
    }

    #[test]
    fn an_ad_without_spend_or_regions_is_kept() {
        let bare = r#"{"id": "1", "page_id": "2", "page_name": "P", "bylines": null,
            "ad_creation_time": "2026-09-01", "ad_delivery_start_time": "2026-09-01",
            "estimated_audience_size": {"lower_bound": "0", "upper_bound": "999"}}"#;
        let rows = rows_from(&[bare]).unwrap();
        assert_eq!(
            (
                rows.ads[0].spend_lower_reais,
                rows.ads[0].delivery_stop_date.clone()
            ),
            (None, None)
        );
        assert!(rows.regions.is_empty() && rows.demographics.is_empty());
    }

    #[test]
    fn unexpected_formats_stop_the_run() {
        for (original, replacement) in [
            (r#""currency": "BRL""#, r#""currency": "USD""#),
            (
                r#""ad_delivery_start_time": "2026-10-22""#,
                r#""ad_delivery_start_time": "22/10/2026""#,
            ),
            (r#""percentage": "0.9""#, r#""percentage": "90""#),
            (r#""upper_bound": "174999""#, r#""upper_bound": "1000""#),
            (r#""lower_bound": "150000""#, r#""lower_bound": "150.000""#),
        ] {
            let changed = AD_JSON.replace(original, replacement);
            assert!(rows_from(&[&changed]).is_err(), "{replacement}");
        }
    }
}
