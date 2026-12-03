//! The Meta tables read back equal: enum columns, `None` bounds and states, float shares, emojis.
//!
//! # What this file does, function by function
//!
//! Example rows: [`example_advertiser`], [`example_spend_in_unknown_state`],
//! [`example_linked_ad`], [`example_party_ad`] (built from the linked one).
//! The tests write them with `write_and_read_back` (see `sink/tests.rs`).

use crate::meta::{
    AdDeliveryByRegion, AdDemographic, AdNameSearchResult, AdText, AdTextKind, AdvertiserLinkMethod,
    CandidateAdvertiser, CandidateAdvertiserSpendByState, PoliticalAd,
};

use super::{temporary_root, write_and_read_back};

/// The report tables: an enum column, a `None` state, and page ids above `u32`.
#[test]
fn candidate_advertisers_read_back_equal() {
    let (_temporary_folder, root) = temporary_root();
    let advertisers = vec![example_advertiser()];
    let spends = vec![example_spend_in_unknown_state()];
    assert_eq!(write_and_read_back(&root, &advertisers), advertisers);
    assert_eq!(write_and_read_back(&root, &spends), spends);
}

/// The API ad tables: `None` bounds (top bucket), `None` candidate, and float shares.
#[test]
fn political_ads_read_back_equal() {
    let (_temporary_folder, root) = temporary_root();
    let ads = vec![example_linked_ad(), example_party_ad()];
    let regions = vec![AdDeliveryByRegion {
        ad_id: 1,
        region_name: "Rivera Department".into(),
        state_abbreviation: None,
        impression_share: 0.000_001,
    }];
    let demographics = vec![AdDemographic {
        ad_id: 1,
        age_range: "65+".into(),
        gender: "unknown".into(),
        impression_share: 0.25,
    }];
    assert_eq!(write_and_read_back(&root, &ads), ads);
    assert_eq!(write_and_read_back(&root, &regions), regions);
    assert_eq!(write_and_read_back(&root, &demographics), demographics);
}

/// The ad texts: an enum kind and texts with accents and emojis.
#[test]
fn ad_texts_read_back_equal() {
    let (_temporary_folder, root) = temporary_root();
    let rows = vec![
        AdText {
            ad_id: 860_512_573_792_126,
            text_kind: AdTextKind::Body,
            position: 0,
            text: "Vote 22 no domingo! 🇧🇷".into(),
        },
        AdText {
            ad_id: 860_512_573_792_126,
            text_kind: AdTextKind::LinkCaption,
            position: 1,
            text: "flaviobolsonaro.com.br".into(),
        },
    ];
    assert_eq!(write_and_read_back(&root, &rows), rows);
}

/// The name search results: one ad found for both candidates' names.
#[test]
fn ad_name_search_results_read_back_equal() {
    let (_temporary_folder, root) = temporary_root();
    let rows = vec![
        AdNameSearchResult {
            ad_id: 860_512_573_792_126,
            candidate_id: 280_002_542_548,
            search_terms: "LULA".into(),
        },
        AdNameSearchResult {
            ad_id: 860_512_573_792_126,
            candidate_id: 280_002_551_544,
            search_terms: "FLAVIO BOLSONARO".into(),
        },
    ];
    assert_eq!(write_and_read_back(&root, &rows), rows);
}

/// A candidate's page, linked by name and office.
fn example_advertiser() -> CandidateAdvertiser {
    CandidateAdvertiser {
        candidate_id: 280_002_553_884,
        page_id: 156_951_837_773_645,
        page_name: "Flavio Bolsonaro".into(),
        disclaimer: "ELEIÇÃO 2026 FLAVIO NANTES BOLSONARO PRESIDENTE".into(),
        link_method: AdvertiserLinkMethod::CandidateNameAndOffice,
        page_shared_with_other_candidates: false,
        spend_lower_reais: 16_848_581,
        spend_upper_reais: 16_848_581,
        ad_count: 1275,
        report_date: "2026-11-17".into(),
    }
}

/// Spend the report puts in no state (`None`).
fn example_spend_in_unknown_state() -> CandidateAdvertiserSpendByState {
    CandidateAdvertiserSpendByState {
        candidate_id: 280_002_553_884,
        page_id: 156_951_837_773_645,
        disclaimer: "ELEIÇÃO 2026 FLAVIO NANTES BOLSONARO PRESIDENTE".into(),
        state_abbreviation: None,
        spend_lower_reais: 0,
        spend_upper_reais: 100,
        report_date: "2026-11-17".into(),
    }
}

/// An ad linked to a candidate, with open upper bounds (the top bucket).
fn example_linked_ad() -> PoliticalAd {
    PoliticalAd {
        ad_id: 860_512_573_792_126,
        sample: "president_2026_round_2".into(),
        page_id: 156_951_837_773_645,
        page_name: "Flavio Bolsonaro".into(),
        disclaimer: Some("ELEIÇÃO 2026 FLAVIO NANTES BOLSONARO PRESIDENTE".into()),
        candidate_id: Some(280_002_551_544),
        link_method: Some(AdvertiserLinkMethod::CandidateName),
        creation_date: "2026-10-22".into(),
        delivery_start_date: "2026-10-22".into(),
        delivery_stop_date: Some("2026-10-24".into()),
        spend_lower_reais: Some(150_000),
        spend_upper_reais: Some(174_999),
        spend_currency: Some("BRL".into()),
        spend_lower_reais_estimated: None,
        spend_upper_reais_estimated: None,
        impressions_lower: Some(1_000_000),
        impressions_upper: None,
        audience_size_lower: Some(1_000_001),
        audience_size_upper: None,
        platforms: "facebook,instagram".into(),
        languages: "pt".into(),
    }
}

/// A party's ad: no candidate, paid in dollars (spend estimated in reais), still running.
fn example_party_ad() -> PoliticalAd {
    PoliticalAd {
        ad_id: 1,
        disclaimer: Some("Partido dos Trabalhadores".into()),
        candidate_id: None,
        link_method: None,
        delivery_stop_date: None,
        spend_lower_reais: None,
        spend_upper_reais: None,
        spend_currency: Some("USD".into()),
        spend_lower_reais_estimated: Some(588),
        spend_upper_reais_estimated: None,
        languages: String::new(),
        ..example_linked_ad()
    }
}
