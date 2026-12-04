//! Tests of `main.rs`: the fetch commands' arguments, and the whole offline run on a small
//! Report ZIP, TSE tables and saved API answers in a temporary data folder.
#![allow(clippy::disallowed_methods)] // tests build fixtures in temporary folders

use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

use serde_json::Value;
use tables::meta::CandidateAdvertiserSpendByState;
use tables::tse::CampaignExpense;
use zip::write::SimpleFileOptions;

use super::*;
use crate::ad_library_api::PRESIDENT_ROUND_2;
use crate::ad_library_api::tests::{NO_WAITS, answers_in_order};
use crate::ad_tables::tests::AD_JSON;
use crate::report_files::REGION_STATES;

#[test]
fn the_fetch_arguments_pick_the_races_and_refresh() {
    let default = read_fetch_arguments(&[]).unwrap();
    assert_eq!(
        (default.sample.name, default.refresh),
        ("president_2026_round_2", false)
    );
    let governors = read_fetch_arguments(&["--sample", "governor_2026_round_2", "--refresh"]).unwrap();
    assert_eq!(
        (governors.sample.office_code, governors.sample.round_number),
        (3, 2)
    );
    assert!(governors.refresh);
    assert_eq!(
        governors.sample.name_search().unwrap().name,
        "governor_2026_round_2_name_search"
    );
    let deputies =
        read_fetch_arguments(&["--sample", "federal_deputy_2026_round_1_elected_and_runners_up"]).unwrap();
    assert_eq!(
        (deputies.sample.office_code, deputies.sample.round_number),
        (6, 1)
    );
    assert!(deputies.sample.name_search().is_err());
    assert!(read_fetch_arguments(&["--sample", "federal_deputy_2026_round_1"]).is_err());
    assert!(read_fetch_arguments(&["governor_2026_round_2"]).is_err());
}

/// A presidential candidate of round 2 (the president's sample).
fn candidate(candidate_id: u64, candidate_name: &str, ballot_name: &str) -> Candidate {
    Candidate {
        election_year: ELECTION_YEAR,
        round_number: 2,
        election_code: 6257,
        state_abbreviation: "BR".into(),
        electoral_unit_abbreviation: "BR".into(),
        electoral_unit_name: "BRASIL".into(),
        office_code: 1,
        office_name: "PRESIDENTE".into(),
        candidate_id,
        ballot_number: 13,
        candidate_name: candidate_name.into(),
        ballot_name: ballot_name.into(),
        social_name: None,
        party_number: 13,
        party_abbreviation: "PT".into(),
        party_name: "PARTIDO".into(),
        federation_number: None,
        federation_abbreviation: None,
        gender: "FEMININO".into(),
        education_level: "SUPERIOR".into(),
        occupation: "ADVOGADA".into(),
        round_result_code: None,
        round_result: None,
        elected: false,
    }
}

const REPORT_NAME: &str = "FacebookAdLibraryReport_2026-11-17_BR_lifelong";
/// Ana's page, a page that names no candidate, and a 2026 disclaimer of no candidate.
const ADVERTISERS_CSV: &str =
    "\u{feff}Page ID,Page name,Disclaimer,Amount spent (BRL),Number of ads in Library
111,Ana Maria,ELEICAO 2026 ANA MARIA SILVA PRESIDENTE,5000,3
222,Governo,Governo do Brasil,≤100,1
333,Fulano,ELEICAO 2026 FULANO DE TAL,100,2
";
const REGION_CSV: &str = "Page ID,Disclaimer,Amount spent (BRL)
111,ELEICAO 2026 ANA MARIA SILVA PRESIDENTE,1200
";

/// The Report ZIP: the advertisers CSV and one CSV per region, in `data/raw/ads_report/`.
fn write_report(root: &Path) {
    let folder = root.join("raw/ads_report");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("notes.txt"), "not a Report").unwrap();
    let file = File::create(folder.join(format!("{REPORT_NAME}.zip"))).unwrap();
    let mut zip_writer = zip::ZipWriter::new(file);
    let mut add = |name: String, text: &str| {
        zip_writer.start_file(name, SimpleFileOptions::default()).unwrap();
        zip_writer.write_all(text.as_bytes()).unwrap();
    };
    add(format!("{REPORT_NAME}_advertisers.csv"), ADVERTISERS_CSV);
    for (region, _) in REGION_STATES {
        add(format!("regions/{REPORT_NAME}_{region}.csv"), REGION_CSV);
    }
    zip_writer.finish().unwrap();
}

/// Writes `rows` as their table.
fn write_rows<Row: Table>(root: &Path, rows: &[Row]) {
    write_table(root, rows).unwrap();
}

/// A data folder with the Report and the TSE tables (no expenses: Ana is linked by name).
fn example_data_folder() -> (tempfile::TempDir, PathBuf) {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    write_report(&root);
    write_rows(
        &root,
        &[
            candidate(10, "ANA MARIA SILVA", "ANA"),
            candidate(20, "BIA SOUZA", "BIA"),
        ],
    );
    write_rows::<CampaignExpense>(&root, &[]);
    (temporary_folder, root)
}

#[test]
fn the_report_links_the_candidates_pages_and_their_spend_by_state() {
    let (_temporary_folder, root) = example_data_folder();
    link_report(&root).unwrap();
    let advertisers: Vec<CandidateAdvertiser> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    assert_eq!(advertisers.len(), 1);
    assert_eq!((advertisers[0].candidate_id, advertisers[0].page_id), (10, 111));
    let by_state: Vec<CandidateAdvertiserSpendByState> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    assert!(
        by_state
            .iter()
            .any(|row| row.state_abbreviation.as_deref() == Some("SP"))
    );
}

#[test]
fn the_fetched_answers_become_the_ad_tables() {
    let (_temporary_folder, root) = example_data_folder();
    link_report(&root).unwrap();
    let searches = page_searches_of_sample(&root, &PRESIDENT_ROUND_2).unwrap();
    let flavio_ad: Value = serde_json::from_str(AD_JSON).unwrap();
    let mut ask = answers_in_order(vec![serde_json::json!({"data": [flavio_ad]})]);
    ad_library_api::fetch_sample_with(&root, &PRESIDENT_ROUND_2, &searches, &mut ask, NO_WAITS).unwrap();

    link_report(&root).unwrap();
    let ads: Vec<PoliticalAd> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    assert_eq!(
        (ads.len(), ads[0].candidate_id),
        (1, None),
        "Flávio's ad, not Ana's"
    );
}

#[test]
fn the_name_search_asks_each_candidates_ballot_name() {
    let (_temporary_folder, root) = example_data_folder();
    let sample = PRESIDENT_ROUND_2.name_search().unwrap();
    let searches = name_searches_of_sample(&root, &sample).unwrap();
    let names: Vec<&str> = searches
        .iter()
        .filter_map(|search| match search {
            AdSearch::CandidateName { ballot_name, .. } => Some(ballot_name.as_str()),
            AdSearch::Pages(_) => None,
        })
        .collect();
    assert_eq!(names, ["ANA", "BIA"]);
    assert!(
        page_searches_of_sample(&root, &PRESIDENT_ROUND_2).is_err(),
        "no linked pages yet"
    );
}

#[test]
fn no_report_says_where_to_get_it() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let error = link_report(temporary_folder.path()).unwrap_err();
    assert!(
        error.to_string().contains("facebook.com/ads/library/report"),
        "{error}"
    );
    print_other_currencies(&BTreeMap::from([("EUR".to_owned(), 2)]));
}
