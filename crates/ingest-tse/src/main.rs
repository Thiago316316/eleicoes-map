//! ingest-tse: the TSE pipeline, one dataset after another → Parquet tables under
//! `data/processed/tse/`.
//!
//! # What this file does, function by function
//!
//! 1. [`main`]: every CSV, then every dataset.
//! 2. [`fetch_every_csv`]: downloads each ZIP if it changed and extracts the CSVs the steps read
//!    ([`tse_zip`]); the only part that goes online.
//!    - [`fetch_state_profile_csvs`]: the profile's CSVs, one per state.
//!      - [`check_a_csv_per_state`]: fewer than [`FEWEST_STATE_CSVS`] stops the run.
//! 3. [`ingest_every_dataset`]: the six datasets below, in order, from those CSVs.
//!    1. [`ingest_social_networks`]: declared social networks → links and Instagram usernames
//!       (steps 2–5).
//!       - [`print_summary`]: links, candidates and usernames found, in the terminal.
//!         - [`sample_count_from_environment`]: `INSTAGRAM_SAMPLES`, examples to print.
//!         - [`print_links_by_outcome`]: how many links had each outcome, with examples.
//!    2. [`ingest_candidates`]: candidates (step 6).
//!       - [`with_derived_fields`]: fills `elected` from the round result.
//!    3. [`ingest_votes`]: votes per candidate, municipality and zone (step 6).
//!    4. [`ingest_municipality_codes`]: TSE ↔ IBGE municipality codes (step 7a).
//!    5. [`ingest_campaign_finance`]: contracted expenses and their payments.
//!       - [`write_expenses`]: the expenses, without the "no expenses declared" placeholders.
//!    6. [`ingest_electorate_profile`]: the registered voters' profile, summed (step 11d).
//!       - [`sum_state_profile`]: one state's rows summed into groups.
//! 4. [`write_table`]: writes rows as the table of [`ELECTION_YEAR`] (used by every step).
//!
//! # Where each step's work happens
//!
//! - [`tse_zip`]: downloads a ZIP if it changed and extracts its CSVs (`files` crate);
//! - [`tse_csv`]: reads a Latin-1 CSV row by row into a struct;
//! - [`instagram`], [`instagram_tables`]: the Instagram usernames in the declared links;
//! - [`campaign_finance_csv`], [`electorate_profile_csv`]: the CSV rows of those datasets.
//!
//! The table structs live in `tables::tse`, so other crates can read them.
//! Security measures: see docs/security_risc_to_evaluate.md.

mod campaign_finance_csv;
mod electorate_profile_csv;
mod instagram;
mod instagram_tables;
mod social_network_csv;
mod tse_csv;
mod tse_values;
mod tse_zip;

use std::collections::{BTreeMap, HashSet};
use std::env;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use tables::tse::{
    CampaignExpense, CampaignExpensePayment, Candidate, ElectorateProfile, InstagramUsername,
    MunicipalityCodes, VotesByMunicipalityZone,
};
use tables::{ParquetSink, Table};

use campaign_finance_csv::{ExpenseCsvRow, PaymentCsvRow};
use electorate_profile_csv::{ProfileCsvRow, ProfileSums};
use instagram::Extraction;
use social_network_csv::SocialNetworkCsvRow;
use tse_zip::WHOLE_COUNTRY_SUFFIX;

/// The election year of every file below.
const ELECTION_YEAR: u16 = 2026;

/// Declared social networks (steps 2–5).
const SOCIAL_NETWORKS_ZIP: &str = "consulta_cand/rede_social_candidato_2026.zip";
/// Candidates: name, party, office, result (step 6).
const CANDIDATES_ZIP: &str = "consulta_cand/consulta_cand_2026.zip";
/// Votes per candidate, municipality and electoral zone (step 6). ~450 MB.
const VOTES_BY_MUNICIPALITY_ZONE_ZIP: &str = "votacao_candidato_munzona/votacao_candidato_munzona_2026.zip";
/// TSE municipality code -> IBGE code, for the map (step 7a). One file for all years,
/// republished by the TSE; we save the copy used for `ELECTION_YEAR`.
const MUNICIPALITY_CODES_ZIP: &str = "municipio_tse_ibge/municipio_tse_ibge.zip";
/// Candidates' campaign finance accounts ("prestação de contas"). ~394 MB; the TSE
/// republishes it daily while accounts are reviewed. We read two of its CSVs.
const CAMPAIGN_FINANCE_ZIP: &str = "prestacao_contas/prestacao_de_contas_eleitorais_candidatos_2026.zip";
const CONTRACTED_EXPENSES_CSV: &str = "despesas_contratadas_candidatos_2026_BRASIL";
const PAID_EXPENSES_CSV: &str = "despesas_pagas_candidatos_2026_BRASIL";
/// Registered voters by municipality, zone, gender, age, schooling... (step 11d). ~408 MB, about
/// 6 GB once extracted, with **one CSV per state** (`perfil_eleitorado_2026_SP.csv`) and no `_BRASIL`.
const ELECTORATE_PROFILE_ZIP: &str = "perfil_eleitorado/perfil_eleitorado_2026.zip";
const ELECTORATE_PROFILE_STEM: &str = "perfil_eleitorado_2026_";
/// The profile must have at least a CSV per state (27, plus ZZ abroad).
const FEWEST_STATE_CSVS: usize = 27;

/// The extracted CSVs every step reads.
struct TseCsvs {
    social_networks: PathBuf,
    candidates: PathBuf,
    votes_by_municipality_zone: PathBuf,
    municipality_codes: PathBuf,
    contracted_expenses: PathBuf,
    paid_expenses: PathBuf,
    /// One per state, `perfil_eleitorado_2026_<UF>.csv`.
    state_profiles: Vec<PathBuf>,
}

/// Every CSV, then every dataset; the first error stops the run.
fn main() -> Result<()> {
    let root = files::data_root()?;
    let csvs = fetch_every_csv(&root)?;
    ingest_every_dataset(&root, &csvs)
}

/// Downloads each ZIP if it changed and extracts the CSVs the steps read.
fn fetch_every_csv(root: &Path) -> Result<TseCsvs> {
    let social_networks = tse_zip::fetch_csv(root, SOCIAL_NETWORKS_ZIP, WHOLE_COUNTRY_SUFFIX)?;
    let candidates = tse_zip::fetch_csv(root, CANDIDATES_ZIP, WHOLE_COUNTRY_SUFFIX)?;
    let votes_by_municipality_zone =
        tse_zip::fetch_csv(root, VOTES_BY_MUNICIPALITY_ZONE_ZIP, WHOLE_COUNTRY_SUFFIX)?;
    // This ZIP has a single CSV (no `_BRASIL`).
    let municipality_codes = tse_zip::fetch_csv(root, MUNICIPALITY_CODES_ZIP, "municipio_tse_ibge")?;
    let [contracted_expenses, paid_expenses] = tse_zip::fetch_csvs(
        root,
        CAMPAIGN_FINANCE_ZIP,
        [CONTRACTED_EXPENSES_CSV, PAID_EXPENSES_CSV],
    )?;
    Ok(TseCsvs {
        social_networks,
        candidates,
        votes_by_municipality_zone,
        municipality_codes,
        contracted_expenses,
        paid_expenses,
        state_profiles: fetch_state_profile_csvs(root)?,
    })
}

/// The six datasets, in order, from the extracted CSVs.
fn ingest_every_dataset(root: &Path, csvs: &TseCsvs) -> Result<()> {
    ingest_social_networks(root, &csvs.social_networks)?;
    ingest_candidates(root, &csvs.candidates)?;
    ingest_votes(root, &csvs.votes_by_municipality_zone)?;
    ingest_municipality_codes(root, &csvs.municipality_codes)?;
    ingest_campaign_finance(root, &csvs.contracted_expenses, &csvs.paid_expenses)?;
    ingest_electorate_profile(root, &csvs.state_profiles)
}

/// Steps 2–5: every declared link, what [`instagram::extract`] made of it, and the
/// usernames found, as two tables to inspect with DuckDB (`just check`).
fn ingest_social_networks(root: &Path, social_networks_csv: &Path) -> Result<()> {
    let links: Vec<SocialNetworkCsvRow> = tse_csv::read_all(social_networks_csv)?;
    let extractions: Vec<Extraction> = links
        .iter()
        .map(|link| instagram::extract(&link.declared_url))
        .collect();
    let usernames = instagram_tables::usernames(&links, &extractions);
    instagram_tables::write_social_links(root, ELECTION_YEAR, &links, &extractions)?;
    instagram_tables::write_usernames(root, ELECTION_YEAR, &usernames)?;
    print_summary(&links, &extractions, &usernames);
    Ok(())
}

/// A short check in the terminal; detailed questions go to DuckDB.
fn print_summary(links: &[SocialNetworkCsvRow], extractions: &[Extraction], usernames: &[InstagramUsername]) {
    let candidates: HashSet<u64> = links.iter().map(|link| link.candidate_id).collect();
    let with_username: HashSet<u64> = usernames.iter().map(|username| username.candidate_id).collect();
    println!("{} links from {} candidates", links.len(), candidates.len());
    print_links_by_outcome(links, extractions, sample_count_from_environment());
    println!(
        "{} usernames for {} candidates",
        usernames.len(),
        with_username.len()
    );
}

/// Set `INSTAGRAM_SAMPLES=<n>` to also print n example values for each outcome (0 if unset).
fn sample_count_from_environment() -> usize {
    env::var("INSTAGRAM_SAMPLES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

/// One line per extraction outcome with its count, followed by `samples` declared values.
fn print_links_by_outcome(links: &[SocialNetworkCsvRow], extractions: &[Extraction], samples: usize) {
    let mut urls_by_outcome: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (link, extraction) in links.iter().zip(extractions) {
        urls_by_outcome
            .entry(extraction.label())
            .or_default()
            .push(&link.declared_url);
    }
    for (label, urls) in &urls_by_outcome {
        println!("  {label:<14} {:>6}", urls.len());
        for url in urls.iter().take(samples) {
            println!("      {url:?}");
        }
    }
}

/// Step 6: one row per candidate per round.
fn ingest_candidates(root: &Path, candidates_csv: &Path) -> Result<()> {
    let candidates = tse_csv::rows::<Candidate>(candidates_csv)?.map(|row| row.map(with_derived_fields));
    write_table(root, candidates)
}

/// The candidate with `elected` filled in (see [`Candidate::fill_derived`]).
fn with_derived_fields(mut candidate: Candidate) -> Candidate {
    candidate.fill_derived();
    candidate
}

/// Step 6: 6.7 million rows, streamed from the CSV into the table.
fn ingest_votes(root: &Path, votes_csv: &Path) -> Result<()> {
    write_table(root, tse_csv::rows::<VotesByMunicipalityZone>(votes_csv)?)
}

/// Step 7a: TSE <-> IBGE municipality codes.
fn ingest_municipality_codes(root: &Path, codes_csv: &Path) -> Result<()> {
    write_table(root, tse_csv::rows::<MunicipalityCodes>(codes_csv)?)
}

/// Campaign finance: contracted expenses and their payments, two CSVs of one ZIP.
fn ingest_campaign_finance(root: &Path, contracted_csv: &Path, paid_csv: &Path) -> Result<()> {
    let placeholders = write_expenses(root, contracted_csv)?;
    println!("  skipped {placeholders} \"no expenses declared\" placeholder rows");
    let payments = tse_csv::rows::<PaymentCsvRow>(paid_csv)?.map(|row| row.map(CampaignExpensePayment::from));
    write_table(root, payments)
}

/// Writes the expenses; returns how many placeholder rows ("no expenses declared") were skipped.
fn write_expenses(root: &Path, contracted_csv: &Path) -> Result<usize> {
    let mut sink = ParquetSink::<CampaignExpense>::for_table(root, ELECTION_YEAR)?;
    let mut placeholders = 0;
    for row in tse_csv::rows::<ExpenseCsvRow>(contracted_csv)? {
        match row?.into_expense()? {
            Some(expense) => sink.push(&expense)?,
            None => placeholders += 1,
        }
    }
    sink.finish()?;
    Ok(placeholders)
}

/// Step 11d: the electorate profile, summed a state at a time (a state's sums fit in memory,
/// the whole country's 11 million rows needn't).
fn ingest_electorate_profile(root: &Path, state_csvs: &[PathBuf]) -> Result<()> {
    let mut sink = ParquetSink::<ElectorateProfile>::for_table(root, ELECTION_YEAR)?;
    let (mut rows_read, mut groups, mut voters) = (0, 0, 0);
    for state_csv in state_csvs {
        let sums = sum_state_profile(state_csv)?;
        rows_read += sums.rows_read;
        for group in sums.into_groups() {
            groups += 1;
            voters += group.voter_count;
            sink.push(&group)?;
        }
    }
    sink.finish()?;
    println!(
        "electorate profile: {} states, {rows_read} rows summed into {groups} groups, {voters} voters",
        state_csvs.len()
    );
    Ok(())
}

/// The profile's CSVs, `perfil_eleitorado_2026_<UF>.csv`, checked by [`check_a_csv_per_state`].
fn fetch_state_profile_csvs(root: &Path) -> Result<Vec<PathBuf>> {
    let state_csvs = tse_zip::fetch_matching_csvs(root, ELECTORATE_PROFILE_ZIP, |stem| {
        stem.strip_prefix(ELECTORATE_PROFILE_STEM)
            .is_some_and(|state| state.len() == 2)
    })?;
    check_a_csv_per_state(&state_csvs)?;
    Ok(state_csvs)
}

/// Fewer than [`FEWEST_STATE_CSVS`] profile CSVs stops the run.
fn check_a_csv_per_state(state_csvs: &[PathBuf]) -> Result<()> {
    if state_csvs.len() < FEWEST_STATE_CSVS {
        bail!(
            "{ELECTORATE_PROFILE_ZIP}: expected a CSV per state (27, plus ZZ abroad), found {}",
            state_csvs.len()
        );
    }
    Ok(())
}

/// Every row of one state's CSV, added into its group.
fn sum_state_profile(state_csv: &Path) -> Result<ProfileSums> {
    let mut sums = ProfileSums::default();
    for row in tse_csv::rows::<ProfileCsvRow>(state_csv)? {
        sums.add(row?);
    }
    Ok(sums)
}

/// Writes every row as the table `Row` of [`ELECTION_YEAR`]; the first error stops the run.
fn write_table<Row: Table>(root: &Path, rows: impl IntoIterator<Item = Result<Row>>) -> Result<()> {
    let mut sink = ParquetSink::<Row>::for_table(root, ELECTION_YEAR)?;
    for row in rows {
        sink.push(&row?)?;
    }
    sink.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests;
