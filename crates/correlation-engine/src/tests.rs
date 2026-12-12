//! Tests of `main.rs`: steps 12b and 12c on a small data folder, from the tables and a themes file to
//! the three tables they write.
//!
//! # What this file does, function by function
//!
//! 1. [`candidate`]: one candidate row.
//! 2. [`political_ad`]: one ad row.
//! 3. [`advertiser`]: one Report link of a page to a candidate.
//! 4. [`ad_text`]: one ad text row.
//! 5. [`lula_hit`]: an ad found by searching `LULA`.
//! 6. [`post`]: one Instagram post row.
//! 7. [`example_data_folder`]: a temporary data folder with those tables, and [`EXAMPLE_THEMES`].
//! 8. [`run_example_engine`]: every step on that folder.
//! 9. [`expected_item_elements`]: the rows step 12c must write for it.
#![allow(clippy::disallowed_methods)] // tests write their themes file in a temporary folder

use tables::engine::{ItemKind, OwnAdLinkMethod};
use tables::instagram::InstagramPost;
use tables::meta::{
    AdNameSearchResult, AdText, AdTextKind, AdvertiserLinkMethod, CandidateAdvertiser, PoliticalAd,
};
use tables::tse::Candidate;

use super::*;

/// A small `config/themes.toml`.
const EXAMPLE_THEMES: &str = r##"
version = 2
[bubbles.leftist]
label = "Esquerda"
description = "..."
[themes.workers]
label = "Trabalhadores"
leftist = ["trabalhador", "salário mínimo"]
[themes.religion]
label = "Religião"
unlabeled = ["🙏", "#deusacimadetodos"]
"##;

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

/// Post `post_id` of `lulaoficial`, of that media type and product type, with that caption.
fn post(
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
        ad_text(3, "Lula, presidente dos trabalhadores 🇧🇷"),
        ad_text(9, "Lula trabalhador"),
    ];
    write_table(&root, ELECTION_YEAR, &texts).unwrap();
    write_table(&root, ELECTION_YEAR, &[lula_hit(2), lula_hit(3)]).unwrap();
    let caption = "Trabalhadoras e trabalhadores! Salários mínimos 🙏🏽 #DeusAcimaDeTodos @LulaOficial";
    let posts = [
        post(100, ("VIDEO", "REELS"), Some(caption)),
        post(101, ("IMAGE", "FEED"), None),
        post(102, ("CAROUSEL_ALBUM", "FEED"), None),
        post(103, ("VIDEO", "FEED"), None),
    ];
    write_table(&root, ELECTION_YEAR, &posts).unwrap();
    std::fs::write(root.join("themes.toml"), EXAMPLE_THEMES).unwrap();
    temporary_folder
}

/// [`run_engine`] on [`example_data_folder`]; returns the folder (kept until dropped) and its root.
fn run_example_engine() -> (tempfile::TempDir, std::path::PathBuf, EngineCounts) {
    let temporary_folder = example_data_folder();
    let root = temporary_folder.path().canonicalize().unwrap();
    let counts = run_engine(&root, ELECTION_YEAR, &root.join("themes.toml")).unwrap();
    (temporary_folder, root, counts)
}

#[test]
fn step_12b_writes_the_own_ads_and_the_mentions() {
    let (_temporary_folder, root, counts) = run_example_engine();
    assert_eq!((counts.own_ads, counts.mentions), (2, 1));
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

/// The rows step 12c writes for [`example_data_folder`], as (kind, id, element kind, element, count).
fn expected_item_elements() -> Vec<(ItemKind, u64, ElementKind, &'static str, u32)> {
    let mut expected = vec![
        (ItemKind::Post, 100, ElementKind::Term, "#deusacimadetodos", 1),
        (ItemKind::Post, 100, ElementKind::Term, "salário mínimo", 1),
        (ItemKind::Post, 100, ElementKind::Term, "trabalhador", 2),
        (ItemKind::Post, 100, ElementKind::Term, "🙏", 1),
        (ItemKind::Post, 100, ElementKind::Theme, "religion", 1),
        (ItemKind::Post, 100, ElementKind::Theme, "workers", 1),
        (ItemKind::Post, 100, ElementKind::Hashtag, "#deusacimadetodos", 1),
        (
            ItemKind::Post,
            100,
            ElementKind::AccountMention,
            "@lulaoficial",
            1,
        ),
        (ItemKind::Post, 100, ElementKind::Emoji, "🙏", 1),
        (ItemKind::Post, 100, ElementKind::Format, "reel", 1),
        (ItemKind::Post, 101, ElementKind::Format, "image", 1),
        (ItemKind::Post, 102, ElementKind::Format, "carousel", 1),
        (ItemKind::Post, 103, ElementKind::Format, "video", 1),
    ];
    // Ad 9 is nobody's and no mention: not read. Ad 2 (Cadu's own) has no element.
    expected.extend([
        (ItemKind::PoliticalAd, 3, ElementKind::Term, "trabalhador", 1),
        (ItemKind::PoliticalAd, 3, ElementKind::Theme, "workers", 1),
        (ItemKind::PoliticalAd, 3, ElementKind::Emoji, "🇧🇷", 1),
    ]);
    expected
}

#[test]
fn step_12c_writes_the_elements_of_posts_and_chosen_ads() {
    let (_temporary_folder, root, counts) = run_example_engine();
    let rows: Vec<ItemElement> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    assert_eq!(counts.item_elements, rows.len());
    let summary: Vec<(ItemKind, u64, ElementKind, &str, u32)> = rows
        .iter()
        .map(|row| {
            (
                row.item_kind,
                row.item_id,
                row.element_kind,
                row.element.as_str(),
                row.occurrences,
            )
        })
        .collect();
    assert_eq!(summary, expected_item_elements());
}

#[test]
fn the_project_themes_file_reads_and_passes_its_checks() {
    let terms = theme_lists::read_theme_lists(&themes_file()).unwrap();
    assert!(terms.len() > 100);
    assert!(terms.iter().any(|term| term.term == "salário mínimo"));
}

#[test]
fn a_missing_table_or_themes_file_stops_the_run() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    assert!(run_engine(&root, ELECTION_YEAR, &themes_file()).is_err());
    let example = example_data_folder();
    let example_root = example.path().canonicalize().unwrap();
    assert!(run_engine(&example_root, ELECTION_YEAR, &example_root.join("missing.toml")).is_err());
}
