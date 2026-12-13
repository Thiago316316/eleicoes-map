//! Rows for the tests: a candidate, an ad, a Report page, an ad text, a name search hit, a post.
//!
//! # What this file does, function by function
//!
//! 1. [`candidate`]: one candidate row.
//! 2. [`political_ad`]: one ad row.
//! 3. [`advertiser`]: one Report link of a page to a candidate.
//! 4. [`ad_text`]: one ad text row.
//! 5. [`lula_hit`]: an ad found by searching `LULA`.
//! 6. [`post`]: one Instagram post row.

use tables::instagram::InstagramPost;
use tables::meta::{
    AdNameSearchResult, AdText, AdTextKind, AdvertiserLinkMethod, CandidateAdvertiser, PoliticalAd,
};
use tables::tse::Candidate;

use super::{ELECTION_YEAR, LULA};

/// A candidate with this id and ballot name.
pub(crate) fn candidate(candidate_id: u64, ballot_name: &str) -> Candidate {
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
pub(crate) fn political_ad(ad_id: u64, page_id: u64, disclaimer_candidate: Option<u64>) -> PoliticalAd {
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
pub(crate) fn advertiser(page_id: u64, candidate_id: u64) -> CandidateAdvertiser {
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
pub(crate) fn ad_text(ad_id: u64, text: &str) -> AdText {
    AdText {
        ad_id,
        text_kind: AdTextKind::Body,
        position: 0,
        text: text.into(),
    }
}

/// `ad_id` found by searching `LULA`.
pub(crate) fn lula_hit(ad_id: u64) -> AdNameSearchResult {
    AdNameSearchResult {
        ad_id,
        candidate_id: LULA,
        search_terms: "LULA".into(),
    }
}

/// Post `post_id` of `lulaoficial`, of that media type and product type, with that caption.
pub(crate) fn post(
    post_id: u64,
    (media_type, media_product_type): (&str, &str),
    caption: Option<&str>,
) -> InstagramPost {
    InstagramPost {
        post_id,
        username: "lulaoficial".into(),
        sample: "president_2026_round_1".into(),
        published_at: "2026-09-12T18:55:36+0000".into(),
        published_date: "2026-09-12".into(),
        media_type: media_type.into(),
        media_product_type: Some(media_product_type.into()),
        like_count: Some(10),
        comments_count: Some(1),
        view_count: None,
        caption: caption.map(str::to_owned),
        permalink: None,
        carousel_item_count: None,
        carousel_media_types: None,
    }
}
