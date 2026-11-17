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
mod output;
mod rede_social;
mod tse_csv;

use std::collections::{BTreeMap, HashSet};
use std::env;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use files::download::{self, Outcome};
use files::extract;
use tables::ParquetSink;
use tables::tse::{Candidato, MunicipioTseIbge, UsernameRow, VotoMunZona};

use instagram::Extraction;
use rede_social::RedeSocial;

/// The only host we download from (#1, #2).
const TSE_HOST: &str = "cdn.tse.jus.br";
const TSE_CDN: &str = "https://cdn.tse.jus.br/estatistica/sead/odsele";
/// The election year of every file below.
const YEAR: u16 = 2026;

/// Declared social networks (steps 2–5).
const REDE_SOCIAL: &str = "consulta_cand/rede_social_candidato_2026.zip";
/// Candidates: name, party, office, result (step 6).
const CANDIDATES: &str = "consulta_cand/consulta_cand_2026.zip";
/// Votes per candidate, municipality and electoral zone (step 6). ~450 MB.
const VOTES_MUNZONA: &str = "votacao_candidato_munzona/votacao_candidato_munzona_2026.zip";
/// TSE municipality code -> IBGE code, for the map (step 7a). One file for all years,
/// republished by the TSE; we save the copy used for `YEAR`.
const MUNICIPIOS: &str = "municipio_tse_ibge/municipio_tse_ibge.zip";
/// The CSV to extract from most ZIPs: `<name>_BRASIL.csv` (every state plus `_BR`).
const BRASIL: &str = "_BRASIL";

fn main() -> Result<()> {
    let root = files::data_root()?;

    let brasil = fetch_csv(&root, REDE_SOCIAL, BRASIL)?;
    let rows: Vec<RedeSocial> = tse_csv::read_all(&brasil)?;
    let extractions: Vec<Extraction> = rows.iter().map(|r| instagram::extract(&r.ds_url)).collect();
    let usernames = output::usernames(&rows, &extractions);

    // Step 5: Parquet files, to inspect with DuckDB (`just check`).
    output::write_rede_social(&root, YEAR, &rows, &extractions)?;
    output::write_usernames(&root, YEAR, &usernames)?;

    print_summary(&rows, &extractions, &usernames);

    // Step 6: candidates and votes per municipality/zone.
    let csv = fetch_csv(&root, CANDIDATES, BRASIL)?;
    let mut sink = ParquetSink::<Candidato>::for_table(&root, YEAR)?;
    for row in tse_csv::rows::<Candidato>(&csv)? {
        let mut c = row?;
        c.fill_derived();
        sink.push(&c)?;
    }
    sink.finish()?;

    let csv = fetch_csv(&root, VOTES_MUNZONA, BRASIL)?;
    let mut sink = ParquetSink::<VotoMunZona>::for_table(&root, YEAR)?;
    for row in tse_csv::rows::<VotoMunZona>(&csv)? {
        sink.push(&row?)?;
    }
    sink.finish()?;

    // Step 7a: TSE <-> IBGE municipality codes. This ZIP has a single CSV (no _BRASIL).
    let csv = fetch_csv(&root, MUNICIPIOS, "municipio_tse_ibge")?;
    let mut sink = ParquetSink::<MunicipioTseIbge>::for_table(&root, YEAR)?;
    for row in tse_csv::rows::<MunicipioTseIbge>(&csv)? {
        sink.push(&row?)?;
    }
    sink.finish()?;
    Ok(())
}

/// Downloads a TSE ZIP if it changed, extracts only the one CSV whose name
/// (without `.csv`) ends with `stem_ends_with`, and returns that file's path.
/// For most ZIPs that's [`BRASIL`]: the `_BRASIL.csv` already holds every state plus `_BR`.
///
/// `consulta_cand/x.zip` -> `data/raw/tse/consulta_cand/x.zip`, extracted to
/// `data/raw/tse/consulta_cand/x/`.
fn fetch_csv(root: &Path, file: &str, stem_ends_with: &str) -> Result<PathBuf> {
    let url = format!("{TSE_CDN}/{file}");
    let zip_path = root.join("raw/tse").join(file);
    let out_dir = zip_path.with_extension("");

    let (outcome, _meta) = download::fetch(root, TSE_HOST, &url, &zip_path)?;
    let fresh = outcome == Outcome::Downloaded;
    // `extension() == "csv"` also skips the `leiame.pdf` that every TSE ZIP has.
    let wanted = |p: &Path| {
        p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv"))
            && p.file_stem()
                .is_some_and(|s| s.to_string_lossy().ends_with(stem_ends_with))
    };
    let files = extract::extract(root, &zip_path, &out_dir, fresh, extract::DEFAULT_LIMITS, wanted)?;
    match files.as_slice() {
        [one] => Ok(one.clone()),
        _ => bail!(
            "expected one *{stem_ends_with}.csv in {}, found {}",
            zip_path.display(),
            files.len()
        ),
    }
}

/// A short check in the terminal; detailed questions go to DuckDB.
/// Set `IG_SAMPLES=<n>` to also print n example values for each outcome.
fn print_summary(rows: &[RedeSocial], extractions: &[Extraction], usernames: &[UsernameRow]) {
    let candidates: HashSet<u64> = rows.iter().map(|r| r.sq_candidato).collect();
    let with_username: HashSet<u64> = usernames.iter().map(|u| u.sq_candidato).collect();
    println!("{} links from {} candidates", rows.len(), candidates.len());

    let samples: usize = env::var("IG_SAMPLES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut by_outcome: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (r, e) in rows.iter().zip(extractions) {
        by_outcome.entry(e.label()).or_default().push(&r.ds_url);
    }
    for (label, values) in &by_outcome {
        println!("  {label:<14} {:>6}", values.len());
        for v in values.iter().take(samples) {
            println!("      {v:?}");
        }
    }
    println!(
        "{} usernames for {} candidates",
        usernames.len(),
        with_username.len()
    );
}
