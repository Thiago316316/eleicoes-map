//! Tests of [`super`]: the candidate files' card, timeline end and votes per municipality, written to
//! a temporary data folder and read back as JSON.
//!
//! # What this file does, function by function
//!
//! 1. [`candidate_row`]: one row of `candidates`.
//! 2. [`vote`]: one row of the votes table.
//! 3. [`write_vote_and_place_tables`]: the votes, and São Paulo's and Rio's codes, census, mesh and
//!    electorate (also used by `main`'s tests).
//!    - [`census_row`]: one municipality of the census.
//!    - [`mesh_row`]: one municipality of the mesh.
//!    - [`electorate_row`]: one group of voters.
//!    - [`write_rows`]: any rows as their table.
//! 4. [`written_file`]: a candidate's file, read back.
//! 5. [`example_folder`]: two presidential candidates over two rounds, and a vice.
//! 6. [`write_example_files`]: their files, from Lula's own ads, a mention of Flávio and one term.
//!
//! The spending test and its tables are in [`money_tables`], the items tests and their tables in
//! [`item_tables`], the demography tests in [`demography_cases`].
#![allow(clippy::disallowed_methods)] // tests read the files they made in a temporary folder

use serde_json::{Value, json};
use tables::ibge::{CensusMunicipality, Municipality};
use tables::tse::{ElectorateProfile, MunicipalityCodes, VotesByMunicipalityZone};
use tables::{ParquetSink, Table};

mod demography_cases;
mod item_tables;
mod money_tables;
pub(crate) use item_tables::write_empty_tables_of_step_12d;

use super::*;

pub(crate) const LULA: u64 = 1;
pub(crate) const FLAVIO: u64 = 2;
const VICE: u64 = 3;
const YEAR: u16 = 2026;

/// `candidate_id` running for `office_code` in `round_number`, with that TSE result code.
fn candidate_row(
    candidate_id: u64,
    (office_code, round_number): (u8, u8),
    result_code: Option<u32>,
) -> Candidate {
    let mut row: Candidate = crate::tests::candidate(candidate_id, "NOME");
    (row.office_code, row.round_number, row.round_result_code) = (office_code, round_number, result_code);
    row.elected = matches!(result_code, Some(1..=3));
    row
}

/// `votes` valid votes for `candidate_id` (president) in `round_number`, in TSE municipality `tse_code`.
fn vote(
    round_number: u8,
    (state, tse_code): (&str, u32),
    candidate_id: u64,
    votes: u32,
) -> VotesByMunicipalityZone {
    VotesByMunicipalityZone {
        round_number,
        office_code: 1,
        state_abbreviation: state.into(),
        tse_municipality_code: tse_code,
        municipality_name: "CIDADE".into(),
        electoral_zone_number: 1,
        candidate_id,
        ballot_number: 13,
        nominal_votes: votes,
        valid_nominal_votes: votes,
        vote_destination_type: "Válido".into(),
    }
}

/// Writes `votes`, and São Paulo's (TSE 100) and Rio de Janeiro's (TSE 200) codes, census, mesh and
/// electorate.
pub(crate) fn write_vote_and_place_tables(root: &Path, votes: &[VotesByMunicipalityZone]) {
    let places = [("SP", 100, 3_550_308), ("RJ", 200, 3_304_557)];
    let codes = places.map(|(state, tse, ibge)| MunicipalityCodes {
        state_abbreviation: state.into(),
        ibge_state_code: 0,
        tse_municipality_code: tse,
        tse_municipality_name: "CIDADE".into(),
        ibge_municipality_code: ibge,
        ibge_municipality_name: "CIDADE".into(),
    });
    write_rows(root, YEAR, &codes);
    write_rows(root, YEAR, votes);
    write_rows(
        root,
        2022,
        &places.map(|(state, _, ibge)| census_row(ibge, state)),
    );
    write_rows(
        root,
        MESH_YEAR,
        &places.map(|(state, _, ibge)| mesh_row(ibge, state)),
    );
    write_rows(
        root,
        YEAR,
        &places.map(|(state, tse, _)| electorate_row(tse, state)),
    );
}

/// Municipality `code` of `state` in the census: 100 people, 80 of them 15 or older.
fn census_row(code: u32, state: &str) -> CensusMunicipality {
    CensusMunicipality {
        ibge_municipality_code: code,
        municipality_name: "CIDADE".into(),
        state_abbreviation: state.into(),
        population: 100,
        urban_population: 90,
        rural_population: 10,
        people_15_or_older: 80,
        catholic: 40,
        evangelical: 20,
        spiritist: 2,
        umbanda_candomble: 1,
        indigenous_traditions: 0,
        other_religions: 3,
        no_religion: 10,
        religion_unknown: 2,
        religion_undeclared: 2,
        literacy_rate_percent: Some(95.0),
        household_income_per_person_mean: Some(2000.0),
        household_income_per_person_median: None,
    }
}

/// Municipality `code` of `state`, in the Sudeste.
fn mesh_row(code: u32, state: &str) -> Municipality {
    Municipality {
        ibge_municipality_code: code,
        municipality_name: "CIDADE".into(),
        state_abbreviation: state.into(),
        immediate_region_code: None,
        immediate_region_name: None,
        intermediate_region_code: None,
        intermediate_region_name: None,
        major_region_name: "Sudeste".into(),
        area_square_kilometres: 1.0,
    }
}

/// 1,000 women aged 25 to 29 with complete high school, in TSE municipality `tse_code`.
fn electorate_row(tse_code: u32, state: &str) -> ElectorateProfile {
    ElectorateProfile {
        state_abbreviation: state.into(),
        tse_municipality_code: tse_code,
        municipality_name: "CIDADE".into(),
        electoral_zone_number: 1,
        gender_code: 4,
        gender: "FEMININO".into(),
        age_band_code: 2529,
        age_band: "25 a 29 anos".into(),
        schooling_code: 6,
        schooling: "ENSINO MÉDIO COMPLETO".into(),
        voter_count: 1000,
    }
}

/// `rows` as their table for `year`.
fn write_rows<Row: Table>(root: &Path, year: u16, rows: &[Row]) {
    let mut sink = ParquetSink::<Row>::for_table(root, year).unwrap();
    rows.iter().for_each(|row| sink.push(row).unwrap());
    sink.finish().unwrap();
}

/// The file of `candidate_id`, as JSON.
fn written_file(root: &Path, candidate_id: u64) -> Value {
    let path = root.join(CANDIDATES_FOLDER).join(format!("{candidate_id}.json"));
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// Lula and Flávio in both rounds (Lula elected), a vice without votes; votes in SP, RJ, abroad, in an
/// unknown municipality, and an annulled one.
pub(crate) fn example_folder() -> tempfile::TempDir {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let rows = [
        candidate_row(LULA, (1, 2), Some(1)),
        candidate_row(LULA, (1, 1), Some(6)),
        candidate_row(FLAVIO, (1, 1), Some(6)),
        candidate_row(FLAVIO, (1, 2), Some(4)),
        candidate_row(VICE, (2, 1), None),
    ];
    write_rows(&root, YEAR, &rows);
    let mut annulled = vote(1, ("SP", 100), LULA, 0);
    annulled.nominal_votes = 50;
    let votes = [
        vote(1, ("SP", 100), LULA, 60),
        vote(1, ("RJ", 200), LULA, 30),
        vote(1, ("ZZ", 900), LULA, 10),
        vote(1, ("SP", 100), FLAVIO, 40),
        vote(1, ("RJ", 200), FLAVIO, 70),
        vote(1, ("SP", 555), FLAVIO, 5),
        vote(2, ("SP", 100), LULA, 70),
        vote(2, ("RJ", 200), LULA, 20),
        vote(2, ("SP", 100), FLAVIO, 30),
        vote(2, ("RJ", 200), FLAVIO, 80),
        annulled,
    ];
    write_vote_and_place_tables(&root, &votes);
    money_tables::write_money_tables(&root);
    item_tables::write_item_tables(&root);
    temporary_folder
}

/// [`write_candidate_files`] on [`example_folder`]'s `root`; returns how many files.
fn write_example_files(root: &Path) -> usize {
    let mentions = [item_tables::flavio_mention()];
    let results = read_election_results(root, YEAR).unwrap();
    write_candidate_files(
        (root, YEAR),
        &results,
        (&money_tables::lula_own_ads(), &mentions),
        &item_tables::worker_terms(),
    )
    .unwrap()
}

#[test]
fn the_card_and_the_votes_per_municipality_add_up_every_zone() {
    let temporary_folder = example_folder();
    let root = temporary_folder.path().canonicalize().unwrap();
    assert_eq!(write_example_files(&root), 3);
    let lula = written_file(&root, LULA);
    assert_eq!(lula["timeline_end"], "2026-10-24");
    // Round 1: 100 of 215 valid votes (abroad and the unknown municipality count in the totals).
    let expected_card = json!({
        "ballot_name": "NOME", "office": "president", "state_abbreviation": "BR",
        "party_abbreviation": "PT", "result": "elected",
        "rounds": [
            { "round_number": 1, "votes": 100, "valid_votes_share": 0.4651 },
            { "round_number": 2, "votes": 90, "valid_votes_share": 0.45 }
        ]
    });
    assert_eq!(lula["card"], expected_card);
    let expected_votes = json!({
        "1": { "3304557": [30, 100], "3550308": [60, 100] },
        "2": { "3304557": [20, 100], "3550308": [70, 100] }
    });
    assert_eq!(lula["votes_by_municipality"], expected_votes);
    assert_eq!(written_file(&root, FLAVIO)["card"]["result"], "not_elected");
}

#[test]
fn a_vice_has_a_file_without_rounds_or_result() {
    let temporary_folder = example_folder();
    let root = temporary_folder.path().canonicalize().unwrap();
    write_example_files(&root);
    let vice = written_file(&root, VICE);
    assert_eq!(
        (vice["version"].clone(), vice["candidate_id"].clone()),
        (json!(1), json!(VICE))
    );
    assert_eq!(vice["timeline_start"], "2026-01-01");
    assert_eq!(vice["timeline_end"], "2026-10-03");
    assert_eq!(vice["card"]["office"], "vice_president");
    assert_eq!(vice["card"]["result"], Value::Null);
    assert_eq!(vice["card"]["rounds"], json!([]));
    assert_eq!(vice["votes_by_municipality"], json!({}));
    assert_eq!(
        (vice["spending"].clone(), vice["items"].clone()),
        (Value::Null, json!([]))
    );
}

#[test]
fn every_office_has_a_key_and_an_empty_whole_has_no_share() {
    let keys: Vec<&str> = (1..=11).map(card::office_key).collect();
    assert_eq!(
        keys[3..10],
        [
            "vice_governor",
            "senator",
            "federal_deputy",
            "state_deputy",
            "district_deputy",
            "first_senate_substitute",
            "second_senate_substitute"
        ]
    );
    assert_eq!((keys[2], keys[10]), ("governor", "other"));
    assert!(
        read_election_results(&tempfile::tempdir().unwrap().path().canonicalize().unwrap(), YEAR).is_err()
    );
}
