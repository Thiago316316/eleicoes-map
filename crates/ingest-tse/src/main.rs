//! ingest-tse: the TSE pipeline. For each dataset:
//!
//! 1. download the ZIP if it changed and extract its `_BRASIL.csv` (`files` crate);
//! 2. read the Latin-1 CSV row by row into a struct ([`tse_csv`]);
//! 3. for social networks, find the Instagram usernames ([`instagram`]);
//! 4. write each table as Parquet under `data/processed/tse/` (`tables` crate).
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

use std::collections::{BTreeMap, HashSet};
use std::env;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use files::download::{self, Outcome};
use files::extract;
use tables::ParquetSink;
use tables::tse::{
    CampaignExpense, CampaignExpensePayment, Candidate, ElectorateProfile, InstagramUsername,
    MunicipalityCodes, VotesByMunicipalityZone,
};

use campaign_finance_csv::{ExpenseCsvRow, PaymentCsvRow};
use electorate_profile_csv::{ProfileCsvRow, ProfileSums};

use instagram::Extraction;
use social_network_csv::SocialNetworkCsvRow;

/// The only host we download from (#1, #2).
const TSE_HOST: &str = "cdn.tse.jus.br";
const TSE_CDN_BASE_URL: &str = "https://cdn.tse.jus.br/estatistica/sead/odsele";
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
/// The CSV to extract from most ZIPs: `<name>_BRASIL.csv` (every state plus `_BR`).
const WHOLE_COUNTRY_SUFFIX: &str = "_BRASIL";

fn main() -> Result<()> {
    let root = files::data_root()?;

    let social_networks_csv = fetch_csv(&root, SOCIAL_NETWORKS_ZIP, WHOLE_COUNTRY_SUFFIX)?;
    let links: Vec<SocialNetworkCsvRow> = tse_csv::read_all(&social_networks_csv)?;
    let extractions: Vec<Extraction> = links
        .iter()
        .map(|link| instagram::extract(&link.declared_url))
        .collect();
    let usernames = instagram_tables::usernames(&links, &extractions);

    // Step 5: Parquet files, to inspect with DuckDB (`just check`).
    instagram_tables::write_social_links(&root, ELECTION_YEAR, &links, &extractions)?;
    instagram_tables::write_usernames(&root, ELECTION_YEAR, &usernames)?;

    print_summary(&links, &extractions, &usernames);

    // Step 6: candidates and votes per municipality/zone.
    let candidates_csv = fetch_csv(&root, CANDIDATES_ZIP, WHOLE_COUNTRY_SUFFIX)?;
    let mut sink = ParquetSink::<Candidate>::for_table(&root, ELECTION_YEAR)?;
    for row in tse_csv::rows::<Candidate>(&candidates_csv)? {
        let mut candidate = row?;
        candidate.fill_derived();
        sink.push(&candidate)?;
    }
    sink.finish()?;

    let votes_csv = fetch_csv(&root, VOTES_BY_MUNICIPALITY_ZONE_ZIP, WHOLE_COUNTRY_SUFFIX)?;
    let mut sink = ParquetSink::<VotesByMunicipalityZone>::for_table(&root, ELECTION_YEAR)?;
    for row in tse_csv::rows::<VotesByMunicipalityZone>(&votes_csv)? {
        sink.push(&row?)?;
    }
    sink.finish()?;

    // Step 7a: TSE <-> IBGE municipality codes. This ZIP has a single CSV (no _BRASIL).
    let codes_csv = fetch_csv(&root, MUNICIPALITY_CODES_ZIP, "municipio_tse_ibge")?;
    let mut sink = ParquetSink::<MunicipalityCodes>::for_table(&root, ELECTION_YEAR)?;
    for row in tse_csv::rows::<MunicipalityCodes>(&codes_csv)? {
        sink.push(&row?)?;
    }
    sink.finish()?;

    // Campaign finance: contracted expenses and their payments.
    let [contracted_csv, paid_csv] = fetch_csvs(
        &root,
        CAMPAIGN_FINANCE_ZIP,
        [CONTRACTED_EXPENSES_CSV, PAID_EXPENSES_CSV],
    )?;
    let mut sink = ParquetSink::<CampaignExpense>::for_table(&root, ELECTION_YEAR)?;
    let mut placeholders = 0;
    for row in tse_csv::rows::<ExpenseCsvRow>(&contracted_csv)? {
        match row?.into_expense()? {
            Some(expense) => sink.push(&expense)?,
            None => placeholders += 1,
        }
    }
    sink.finish()?;
    println!("  skipped {placeholders} \"no expenses declared\" placeholder rows");
    let mut sink = ParquetSink::<CampaignExpensePayment>::for_table(&root, ELECTION_YEAR)?;
    for row in tse_csv::rows::<PaymentCsvRow>(&paid_csv)? {
        sink.push(&CampaignExpensePayment::from(row?))?;
    }
    sink.finish()?;

    // Step 11d: the electorate profile, summed a state at a time.
    let state_csvs = fetch_matching_csvs(&root, ELECTORATE_PROFILE_ZIP, |stem| {
        stem.strip_prefix(ELECTORATE_PROFILE_STEM)
            .is_some_and(|state| state.len() == 2)
    })?;
    if state_csvs.len() < 27 {
        bail!(
            "{ELECTORATE_PROFILE_ZIP}: expected a CSV per state (27, plus ZZ abroad), found {}",
            state_csvs.len()
        );
    }
    let mut sink = ParquetSink::<ElectorateProfile>::for_table(&root, ELECTION_YEAR)?;
    let (mut rows_read, mut groups, mut voters) = (0, 0, 0);
    for state_csv in &state_csvs {
        let mut sums = ProfileSums::default();
        for row in tse_csv::rows::<ProfileCsvRow>(state_csv)? {
            sums.add(row?);
        }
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

/// Downloads a TSE ZIP if it changed, extracts only the one CSV whose name
/// (without `.csv`) ends with `stem_ends_with`, and returns that file's path.
/// For most ZIPs that's [`WHOLE_COUNTRY_SUFFIX`]: the `_BRASIL.csv` already holds every state plus `_BR`.
///
/// `consulta_cand/x.zip` -> `data/raw/tse/consulta_cand/x.zip`, extracted to
/// `data/raw/tse/consulta_cand/x/`.
fn fetch_csv(root: &Path, file: &str, stem_ends_with: &str) -> Result<PathBuf> {
    let [only_csv] = fetch_csvs(root, file, [stem_ends_with])?;
    Ok(only_csv)
}

/// Same as [`fetch_csv`] for a ZIP we need several CSVs from: one download, and
/// exactly one CSV per entry of `stems_end_with`, returned in that order.
fn fetch_csvs<const COUNT: usize>(
    root: &Path,
    file: &str,
    stems_end_with: [&str; COUNT],
) -> Result<[PathBuf; COUNT]> {
    let stem_matches = |path: &Path, stem_end: &str| {
        path.file_stem()
            .is_some_and(|stem| stem.to_string_lossy().ends_with(stem_end))
    };
    let extracted = fetch_matching_csvs(root, file, |stem| {
        stems_end_with.iter().any(|stem_end| stem.ends_with(stem_end))
    })?;
    let mut found = Vec::with_capacity(COUNT);
    for stem_end in stems_end_with {
        match extracted
            .iter()
            .filter(|path| stem_matches(path, stem_end))
            .collect::<Vec<_>>()
            .as_slice()
        {
            [only_csv] => found.push((*only_csv).clone()),
            matches => bail!("expected one *{stem_end}.csv in {file}, found {}", matches.len()),
        }
    }
    found
        .try_into()
        .map_err(|_| anyhow::anyhow!("one CSV per name was checked above"))
}

/// Downloads a TSE ZIP if it changed and extracts every CSV whose name (without `.csv`)
/// `wanted_stem` accepts. Returns their paths, sorted.
fn fetch_matching_csvs(root: &Path, file: &str, wanted_stem: impl Fn(&str) -> bool) -> Result<Vec<PathBuf>> {
    let url = format!("{TSE_CDN_BASE_URL}/{file}");
    let zip_path = root.join("raw/tse").join(file);
    let extract_folder = zip_path.with_extension("");

    let (outcome, _download_record) = download::fetch(root, TSE_HOST, &url, &zip_path)?;
    let freshly_downloaded = outcome == Outcome::Downloaded;
    // `extension() == "csv"` also skips the `leiame.pdf` that every TSE ZIP has.
    let wanted = |path: &Path| {
        path.extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("csv"))
            && path
                .file_stem()
                .is_some_and(|stem| wanted_stem(&stem.to_string_lossy()))
    };
    let mut extracted = extract::extract(
        root,
        &zip_path,
        &extract_folder,
        freshly_downloaded,
        extract::DEFAULT_LIMITS,
        wanted,
    )?;
    extracted.sort();
    Ok(extracted)
}

/// A short check in the terminal; detailed questions go to DuckDB.
/// Set `INSTAGRAM_SAMPLES=<n>` to also print n example values for each outcome.
fn print_summary(links: &[SocialNetworkCsvRow], extractions: &[Extraction], usernames: &[InstagramUsername]) {
    let candidates: HashSet<u64> = links.iter().map(|link| link.candidate_id).collect();
    let with_username: HashSet<u64> = usernames.iter().map(|username| username.candidate_id).collect();
    println!("{} links from {} candidates", links.len(), candidates.len());

    let samples: usize = env::var("INSTAGRAM_SAMPLES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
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
    println!(
        "{} usernames for {} candidates",
        usernames.len(),
        with_username.len()
    );
}
