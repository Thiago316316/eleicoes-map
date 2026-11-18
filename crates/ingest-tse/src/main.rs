//! ingest-tse: the TSE pipeline. For each dataset:
//!
//! 1. download the ZIP if it changed and extract its `_BRASIL.csv` (`files` crate);
//! 2. read the Latin-1 CSV row by row into a struct ([`tse_csv`]);
//! 3. for social networks, find the Instagram usernames ([`instagram`]);
//! 4. write each table as Parquet under `data/processed/tse/` (`tables` crate).
//!
//! The table structs live in `tables::tse`, so other crates can read them.
//! Security measures: see docs/security_risc_to_evaluate.md.

mod instagram;
mod instagram_tables;
mod social_network_csv;
mod tse_csv;

use std::collections::{BTreeMap, HashSet};
use std::env;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use files::download::{self, Outcome};
use files::extract;
use tables::ParquetSink;
use tables::tse::{Candidate, InstagramUsername, MunicipalityCodes, VotesByMunicipalityZone};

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
    Ok(())
}

/// Downloads a TSE ZIP if it changed, extracts only the one CSV whose name
/// (without `.csv`) ends with `stem_ends_with`, and returns that file's path.
/// For most ZIPs that's [`WHOLE_COUNTRY_SUFFIX`]: the `_BRASIL.csv` already holds every state plus `_BR`.
///
/// `consulta_cand/x.zip` -> `data/raw/tse/consulta_cand/x.zip`, extracted to
/// `data/raw/tse/consulta_cand/x/`.
fn fetch_csv(root: &Path, file: &str, stem_ends_with: &str) -> Result<PathBuf> {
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
                .is_some_and(|stem| stem.to_string_lossy().ends_with(stem_ends_with))
    };
    let extracted = extract::extract(
        root,
        &zip_path,
        &extract_folder,
        freshly_downloaded,
        extract::DEFAULT_LIMITS,
        wanted,
    )?;
    match extracted.as_slice() {
        [only_csv] => Ok(only_csv.clone()),
        _ => bail!(
            "expected one *{stem_ends_with}.csv in {}, found {}",
            zip_path.display(),
            extracted.len()
        ),
    }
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
