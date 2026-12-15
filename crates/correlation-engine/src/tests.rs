//! Tests of `main.rs`: every step on a small data folder, from the tables and a themes file to the
//! tables and files they write.
//!
//! # What this file does, function by function
//!
//! 1. [`example_data_folder`]: a temporary data folder with the tables, and [`EXAMPLE_THEMES`].
//!    - [`write_ad_tables`]: the ads, their texts and the name search hits.
//! 2. [`run_example_engine`]: every step on that folder.
//! 3. [`expected_item_elements`]: the rows step 12c must write for it.
//!
//! The rows come from [`row_builders`].
#![allow(clippy::disallowed_methods)] // tests write their themes file in a temporary folder

use tables::engine::{ItemKind, OwnAdLinkMethod};

use super::*;

mod row_builders;
pub(crate) use row_builders::{ad_text, candidate, political_ad, post};
use row_builders::{advertiser, lula_hit};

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

pub(crate) const LULA: u64 = 1;
const CADU_DE_LULA: u64 = 2;

/// Lula's page (10) and Cadu's page (20); post 100 read three times (one row without its caption); ad 1 is Lula's pre-campaign ad, ad 2 Cadu's, ad 3 a
/// stranger's naming Lula.
fn example_data_folder() -> tempfile::TempDir {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let candidates = [candidate(LULA, "LULA"), candidate(CADU_DE_LULA, "CADU DE LULA")];
    write_table(&root, ELECTION_YEAR, &candidates).unwrap();
    let advertisers = [advertiser(10, LULA), advertiser(20, CADU_DE_LULA)];
    write_table(&root, ELECTION_YEAR, &advertisers).unwrap();
    write_ad_tables(&root);
    let caption = "Trabalhadoras e trabalhadores! Salários mínimos 🙏🏽 #DeusAcimaDeTodos @LulaOficial";
    // Post 100 twice, as when an account is fetched in round 1 and round 2: its terms count once.
    let posts = [
        post(100, ("VIDEO", "REELS"), None),
        post(100, ("VIDEO", "REELS"), Some(caption)),
        post(100, ("VIDEO", "REELS"), Some(caption)),
        post(101, ("IMAGE", "FEED"), None),
        post(102, ("CAROUSEL_ALBUM", "FEED"), None),
        post(103, ("VIDEO", "FEED"), None),
    ];
    write_table(&root, ELECTION_YEAR, &posts).unwrap();
    std::fs::write(root.join("themes.toml"), EXAMPLE_THEMES).unwrap();
    crate::candidate_files::tests::write_vote_and_place_tables(&root, &[]);
    crate::candidate_files::tests::write_empty_tables_of_step_12d(&root);
    temporary_folder
}

/// Ads 1 (Lula's page), 2 (Cadu's, by its disclaimer) and 3 (a stranger's), their texts, and the hits
/// of the search for `LULA`.
fn write_ad_tables(root: &Path) {
    let ads = [
        political_ad(1, 10, None),
        political_ad(2, 20, Some(CADU_DE_LULA)),
        political_ad(3, 30, None),
    ];
    write_table(root, ELECTION_YEAR, &ads).unwrap();
    let texts = [
        ad_text(2, "Cadu de Lula, 13"),
        ad_text(3, "Lula, presidente dos trabalhadores 🇧🇷"),
        ad_text(9, "Lula trabalhador"),
    ];
    write_table(root, ELECTION_YEAR, &texts).unwrap();
    write_table(root, ELECTION_YEAR, &[lula_hit(2), lula_hit(3)]).unwrap();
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
fn step_12d_writes_a_file_per_candidate() {
    let (_temporary_folder, root, counts) = run_example_engine();
    assert_eq!(counts.candidate_files, 2);
    assert!(root.join("processed/engine/candidates/1.json").is_file());
}

#[test]
fn step_12e_writes_a_map_per_office_and_round() {
    let (_temporary_folder, root, counts) = run_example_engine();
    assert_eq!(counts.map_files, 1);
    assert!(
        root.join("processed/engine/site/maps/president_round_1.json")
            .is_file()
    );
}

#[test]
fn step_12f_writes_the_search_index() {
    let (_temporary_folder, root, counts) = run_example_engine();
    assert_eq!(counts.search_entries, counts.candidate_files);
    assert!(root.join("processed/engine/site/search.json").is_file());
}

#[test]
fn step_13a_writes_the_site_copies_and_the_themes() {
    let (_temporary_folder, root, counts) = run_example_engine();
    assert_eq!(counts.theme_terms, 4);
    let site_folder = root.join("processed/engine/site");
    assert!(site_folder.join("themes.json").is_file());
    let lula: serde_json::Value =
        serde_json::from_slice(&std::fs::read(site_folder.join("candidates/1.json")).unwrap()).unwrap();
    assert_eq!(lula["mentions_by_day"], serde_json::json!({ "2026-08-20": 1 }));
}

#[test]
fn step_13c_writes_the_settings() {
    let (_temporary_folder, root, counts) = run_example_engine();
    let expected_dates = site_settings::DataDates {
        tse: None,
        meta_ads: Some("2026-08-20".into()),
        instagram: None,
    };
    assert_eq!(counts.data_dates, expected_dates);
    let settings: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("processed/engine/site/settings.json")).unwrap())
            .unwrap();
    assert_eq!(
        settings["growth_curve"],
        serde_json::json!({ "alpha": 0.5, "tau_hours": 1.17 })
    );
    assert_eq!(
        settings["periods"]["between_rounds"],
        serde_json::json!(["2026-10-05", "2026-10-24"])
    );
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
