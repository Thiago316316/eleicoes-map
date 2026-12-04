//! Tests of `main.rs`: every dataset written from small CSVs in a temporary data folder (the
//! download is `files`'s, tested there), and the ZIP's CSVs picked by name.
#![allow(clippy::disallowed_methods)] // tests build fixtures in temporary folders

use std::fs;

use tables::tse::{CampaignExpensePayment, TseCsvColumns};

use super::*;
use crate::campaign_finance_csv::tests::{HEADER, line};

/// A TSE CSV with `Row`'s columns (in `Row::COLUMNS` order) and these lines, saved as `name`.
fn write_csv<Row: TseCsvColumns>(folder: &Path, name: &str, lines: &[&[&str]]) -> PathBuf {
    let quoted = |values: &mut dyn Iterator<Item = &str>| {
        values
            .map(|value| format!("\"{value}\""))
            .collect::<Vec<_>>()
            .join(";")
            + "\r\n"
    };
    let mut text = quoted(&mut Row::COLUMNS.iter().map(|(column, _)| *column));
    for values in lines {
        text += &quoted(&mut values.iter().copied());
    }
    let path = folder.join(name);
    fs::write(&path, text).unwrap();
    path
}

/// The two campaign finance CSVs: one expense to a company and its one payment.
fn write_campaign_finance_csvs(folder: &Path) -> (PathBuf, PathBuf) {
    let company = [
        "1",
        "PJ",
        "13347016000117",
        "FACEBOOK SERVICOS",
        "FACEBOOK SERVICOS",
    ];
    let expense = line(company, ["79870418", "25/08/2026", "75000,00"]);
    let contracted = folder.join("contracted.csv");
    fs::write(&contracted, format!("{HEADER}\r\n{expense}\r\n")).unwrap();
    let payment: &[&str] = &[
        "6257",
        "1",
        "6814470782",
        "Final",
        "BR",
        "Nota Fiscal",
        "-1",
        "#NULO",
        "#NULO",
        "#NULO",
        "79870418",
        "1",
        "26/08/2026",
        "75000,00",
    ];
    (
        contracted,
        write_csv::<PaymentCsvRow>(folder, "paid.csv", &[payment]),
    )
}

/// One line of each CSV, in its `COLUMNS` order.
const LINK: &[&str] = &["2026", "BR", "6257", "10", "1", "https://instagram.com/ana"];
const NOT_INSTAGRAM: &[&str] = &["2026", "BR", "6257", "10", "2", "NAO POSSUI"];
const CANDIDATE: &[&str] = &[
    "2026",
    "1",
    "6257",
    "BR",
    "BR",
    "BRASIL",
    "1",
    "PRESIDENTE",
    "10",
    "13",
    "ANA SILVA",
    "ANA",
    "#NULO",
    "13",
    "PT",
    "PARTIDO",
    "-1",
    "#NULO",
    "FEMININO",
    "SUPERIOR",
    "ADVOGADA",
    "1",
    "ELEITO",
];
const VOTE: &[&str] = &[
    "1",
    "1",
    "SP",
    "71072",
    "SAO PAULO",
    "1",
    "10",
    "13",
    "400",
    "400",
    "Valido",
];
const CODES: &[&str] = &["SP", "35", "71072", "SAO PAULO", "3550308", "Sao Paulo"];
const PROFILE: &[&str] = &[
    "SP",
    "71072",
    "SAO PAULO",
    "1",
    "2",
    "MASCULINO",
    "2529",
    "25 a 29 anos",
    "8",
    "SUPERIOR",
    "7",
];

/// One CSV per dataset, a line or two each (the profile has the same group twice).
fn example_csvs(folder: &Path) -> TseCsvs {
    let (contracted_expenses, paid_expenses) = write_campaign_finance_csvs(folder);
    TseCsvs {
        social_networks: write_csv::<SocialNetworkCsvRow>(folder, "links.csv", &[LINK, NOT_INSTAGRAM]),
        candidates: write_csv::<Candidate>(folder, "candidates.csv", &[CANDIDATE]),
        votes_by_municipality_zone: write_csv::<VotesByMunicipalityZone>(folder, "votes.csv", &[VOTE]),
        municipality_codes: write_csv::<MunicipalityCodes>(folder, "codes.csv", &[CODES]),
        contracted_expenses,
        paid_expenses,
        state_profiles: vec![write_csv::<ProfileCsvRow>(
            folder,
            "profile_SP.csv",
            &[PROFILE, PROFILE],
        )],
    }
}

#[test]
fn every_dataset_is_written_from_its_csv() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let csvs = example_csvs(&root);
    ingest_every_dataset(&root, &csvs).unwrap();

    let candidates: Vec<Candidate> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    assert!(candidates[0].elected, "result code 1 is elected");
    let usernames: Vec<InstagramUsername> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    assert_eq!(usernames[0].username, "ana");
    let payments: Vec<CampaignExpensePayment> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    assert_eq!(payments[0].paid_amount_cents, 7_500_000);
    let profile: Vec<ElectorateProfile> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    assert_eq!(
        (profile.len(), profile[0].voter_count),
        (1, 14),
        "two equal rows summed"
    );
    let codes: Vec<MunicipalityCodes> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    assert_eq!(codes[0].ibge_municipality_code, 3_550_308);
    let votes: Vec<VotesByMunicipalityZone> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    assert_eq!(votes[0].valid_nominal_votes, 400);
}

#[test]
fn the_profile_needs_a_csv_per_state() {
    let one_per_state: Vec<PathBuf> = (0..FEWEST_STATE_CSVS)
        .map(|state| PathBuf::from(format!("{state}.csv")))
        .collect();
    assert!(check_a_csv_per_state(&one_per_state).is_ok());
    assert!(check_a_csv_per_state(&one_per_state[1..]).is_err());
}
