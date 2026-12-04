//! Tests of [`super`]: an API ad becomes rows in the tables, and odd formats stop the run.

use super::*;
use crate::disclaimer_matching::CampaignCandidate;
use tables::meta::{AdTextKind, AdvertiserLinkMethod};

fn matcher() -> DisclaimerMatcher {
    DisclaimerMatcher::new([CampaignCandidate {
        candidate_id: 7,
        full_name: "FLÁVIO NANTES BOLSONARO".into(),
        office_code: 1,
        campaign_cnpj: None,
    }])
}

/// The first ad of the 2026-11-21 sample, shortened.
pub(crate) const AD_JSON: &str = r#"{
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
fn an_ad_becomes_one_row_in_the_ads_table() {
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
}

#[test]
fn an_ad_becomes_rows_in_the_region_demographic_and_text_tables() {
    let rows = rows_from(&[AD_JSON]).unwrap();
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
fn spend_in_another_currency_is_estimated_apart() {
    let dollars = AD_JSON.replace(r#""currency": "BRL""#, r#""currency": "USD""#);
    let rows = rows_from(&[&dollars]).unwrap();
    assert_eq!(rows.ads.len(), 1);
    assert_eq!(rows.ads[0].spend_lower_reais, None);
    assert_eq!(rows.ads[0].spend_currency.as_deref(), Some("USD"));
    // 150,000 dollars at 5.8825 reais.
    assert_eq!(rows.ads[0].spend_lower_reais_estimated, Some(882_375));
    assert_eq!(rows.ads_by_other_currency["USD"], 1);
}

#[test]
fn unexpected_formats_stop_the_run() {
    for (original, replacement) in [
        (r#""currency": "BRL""#, r#""currency": "R$""#),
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

/// Saves one answer holding [`AD_JSON`] as `<sample>/request_01_answer_001.json`, with `request`.
fn write_sample_answer(root: &Path, sample: &str, request: &str) -> PathBuf {
    let folder = root.join(sample);
    files::safe_fs::create_dir_all(root, &folder).unwrap();
    let body = format!(r#"{{"request": {request}, "data": [{AD_JSON}], "next_after": null}}"#);
    files::safe_fs::write_atomic(root, &folder.join("request_01_answer_001.json"), body.as_bytes()).unwrap();
    folder
}

#[test]
fn a_name_search_records_whose_name_found_the_ad_even_if_already_kept() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let samples = [
        write_sample_answer(&root, "race", r#"{"search_page_ids": [156951837773645]}"#),
        write_sample_answer(
            &root,
            "race_name_search",
            r#"{"search_terms": "FLAVIO BOLSONARO", "searched_candidate_id": 7}"#,
        ),
    ];
    let rows = read_samples(&samples, &matcher()).unwrap();
    // The ad is kept once, from the page search (first in name order)...
    assert_eq!((rows.ads.len(), rows.repeated_ads), (1, 1));
    assert_eq!(rows.ads[0].sample, "race");
    // ...and the name search still says it named candidate 7.
    assert_eq!(
        rows.name_search_results,
        [AdNameSearchResult {
            ad_id: 860_512_573_792_126,
            candidate_id: 7,
            search_terms: "FLAVIO BOLSONARO".into(),
        }]
    );
}
