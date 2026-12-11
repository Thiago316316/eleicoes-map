//! Tests of `main.rs`: step 12b on a small data folder, from the tables to the two tables it writes.
//!
//! # What this file does, function by function
//!
//! 1. [`candidate`]: one candidate row.
//! 2. [`political_ad`]: one ad row.
//! 3. [`advertiser`]: one Report link of a page to a candidate.
//! 4. [`ad_text`]: one ad text row.
//! 5. [`lula_hit`]: an ad found by searching `LULA`.
//! 6. [`example_data_folder`]: a temporary data folder with those tables.

use tables::engine::OwnAdLinkMethod;
use tables::meta::{
    AdNameSearchResult, AdText, AdTextKind, AdvertiserLinkMethod, CandidateAdvertiser, PoliticalAd,
};
use tables::tse::Candidate;

use super::*;

const LULA: u64 = 1;
const CADU_DE_LULA: u64 = 2;

/// A candidate with this id and ballot name.
fn candidate(candidate_id: u64, ballot_name: &str) -> Candidate {
    Candidate {
        election_year: ELECTION_YEAR,
        round_number: 1,
        election_code: 1,
        state_abbreviation: "BR".into(),
        electoral_unit_abbreviation: "BR".into(),
        electoral_unit_name: "BRASIL".into(),
        office_code: 1,
        office_name: "PRESIDENTE".into(),
        candidate_id,
        ballot_number: 13,
        candidate_name: ballot_name.into(),
        ballot_name: ballot_name.into(),
        social_name: None,
        party_number: 13,
        party_abbreviation: "PT".into(),
        party_name: "PARTIDO".into(),
        federation_number: None,
        federation_abbreviation: None,
        gender: "MASCULINO".into(),
        education_level: "SUPERIOR".into(),
        occupation: "OUTROS".into(),
        round_result_code: None,
        round_result: None,
        elected: false,
    }
}

/// An ad on `page_id`, linked by its disclaimer to `disclaimer_candidate` if given.
fn political_ad(ad_id: u64, page_id: u64, disclaimer_candidate: Option<u64>) -> PoliticalAd {
    PoliticalAd {
        ad_id,
        sample: "president_2026_round_1".into(),
        page_id,
        page_name: "Página".into(),
        disclaimer: Some("Pago por alguém".into()),
        candidate_id: disclaimer_candidate,
        link_method: disclaimer_candidate.map(|_| AdvertiserLinkMethod::CampaignCnpj),
        creation_date: "2026-08-20".into(),
        delivery_start_date: "2026-08-20".into(),
        delivery_stop_date: None,
        spend_lower_reais: Some(100),
        spend_upper_reais: Some(199),
        spend_currency: Some("BRL".into()),
        spend_lower_reais_estimated: None,
        spend_upper_reais_estimated: None,
        impressions_lower: Some(1000),
        impressions_upper: Some(1999),
        audience_size_lower: None,
        audience_size_upper: None,
        platforms: "facebook".into(),
        languages: "pt".into(),
    }
}

/// `page_id` linked by the Report to `candidate_id`.
fn advertiser(page_id: u64, candidate_id: u64) -> CandidateAdvertiser {
    CandidateAdvertiser {
        candidate_id,
        page_id,
        page_name: "Página".into(),
        disclaimer: "ELEICAO 2026".into(),
        link_method: AdvertiserLinkMethod::CandidateName,
        page_shared_with_other_candidates: false,
        spend_lower_reais: 0,
        spend_upper_reais: 0,
        ad_count: 1,
        report_date: "2026-11-17".into(),
    }
}

/// The body of `ad_id`.
fn ad_text(ad_id: u64, text: &str) -> AdText {
    AdText {
        ad_id,
        text_kind: AdTextKind::Body,
        position: 0,
        text: text.into(),
    }
}

/// `ad_id` found by searching `LULA`.
fn lula_hit(ad_id: u64) -> AdNameSearchResult {
    AdNameSearchResult {
        ad_id,
        candidate_id: LULA,
        search_terms: "LULA".into(),
    }
}

/// Lula's page (10) and Cadu's page (20); ad 1 is Lula's pre-campaign ad, ad 2 Cadu's, ad 3 a
/// stranger's naming Lula.
fn example_data_folder() -> tempfile::TempDir {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let candidates = [candidate(LULA, "LULA"), candidate(CADU_DE_LULA, "CADU DE LULA")];
    write_table(&root, ELECTION_YEAR, &candidates).unwrap();
    let advertisers = [advertiser(10, LULA), advertiser(20, CADU_DE_LULA)];
    write_table(&root, ELECTION_YEAR, &advertisers).unwrap();
    let ads = [
        political_ad(1, 10, None),
        political_ad(2, 20, Some(CADU_DE_LULA)),
        political_ad(3, 30, None),
    ];
    write_table(&root, ELECTION_YEAR, &ads).unwrap();
    let texts = [
        ad_text(2, "Cadu de Lula, 13"),
        ad_text(3, "Lula presidente"),
        ad_text(9, "Lula"),
    ];
    write_table(&root, ELECTION_YEAR, &texts).unwrap();
    write_table(&root, ELECTION_YEAR, &[lula_hit(2), lula_hit(3)]).unwrap();
    temporary_folder
}

#[test]
fn step_12b_writes_the_own_ads_and_the_mentions() {
    let temporary_folder = example_data_folder();
    let root = temporary_folder.path().canonicalize().unwrap();
    assert_eq!(link_ads(&root, ELECTION_YEAR).unwrap(), (2, 1));
    let own: Vec<CandidateOwnAd> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    assert_eq!(
        own,
        vec![
            CandidateOwnAd {
                ad_id: 1,
                candidate_id: LULA,
                link_method: OwnAdLinkMethod::OwnPage
            },
            CandidateOwnAd {
                ad_id: 2,
                candidate_id: CADU_DE_LULA,
                link_method: OwnAdLinkMethod::CampaignCnpj
            },
        ]
    );
    let mentions: Vec<CandidateMention> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    assert_eq!(
        mentions,
        vec![CandidateMention {
            ad_id: 3,
            candidate_id: LULA,
            search_terms: "LULA".into(),
            by_candidate_id: None,
            name_in_text: true,
        }]
    );
}

#[test]
fn a_missing_table_stops_the_run() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    assert!(link_ads(&root, ELECTION_YEAR).is_err());
}
