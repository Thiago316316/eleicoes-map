//! ingest-tse: download one TSE ZIP (only if it changed on the server) and
//! unzip it (step 2), read its Latin-1 CSV into typed structs (step 3), and
//! extract Instagram usernames from the declared links (step 4), and write
//! the results as Parquet under data/processed/tse/ (step 5); then the
//! candidates and the votes per municipality and zone (step 6).
//! Security measures: see docs/security_risc_to_evaluate.md.

mod candidatos;
mod download;
mod extract;
mod instagram;
mod output;
mod parquet_sink;
mod rede_social;
mod safe_fs;
mod tse_csv;
mod votos;

use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use download::Outcome;

use candidatos::Candidato;
use instagram::Extraction;
use parquet_sink::ParquetSink;
use rede_social::RedeSocial;
use votos::VotoMunZona;

const TSE_CDN: &str = "https://cdn.tse.jus.br/estatistica/sead/odsele";

/// Declared social networks (steps 2–5).
const REDE_SOCIAL: &str = "consulta_cand/rede_social_candidato_2026.zip";
/// Candidates: name, party, office, result (step 6).
const CANDIDATES: &str = "consulta_cand/consulta_cand_2026.zip";
/// Votes per candidate, municipality and electoral zone (step 6). ~450 MB.
const VOTES_MUNZONA: &str = "votacao_candidato_munzona/votacao_candidato_munzona_2026.zip";

fn main() -> Result<()> {
    let root = data_root()?;

    let brasil = fetch_brasil_csv(&root, REDE_SOCIAL)?;
    let rows: Vec<RedeSocial> = tse_csv::read_all(&brasil)?;
    let extractions: Vec<Extraction> = rows.iter().map(|r| instagram::extract(&r.ds_url)).collect();
    let usernames = output::usernames(&rows, &extractions);

    // Step 5: Parquet files, to inspect with DuckDB.
    let processed = root.join("processed/tse");
    output::write_rede_social(
        &root,
        &processed.join("rede_social_candidato_2026.parquet"),
        &rows,
        &extractions,
    )?;
    output::write_usernames(
        &root,
        &processed.join("instagram_usernames_2026.parquet"),
        &usernames,
    )?;

    print_summary(&rows, &extractions, &usernames);

    // Step 6: candidates and votes per municipality/zone.
    let csv = fetch_brasil_csv(&root, CANDIDATES)?;
    let mut sink = ParquetSink::<Candidato>::create(&root, &processed.join("candidatos_2026.parquet"))?;
    for row in tse_csv::rows::<Candidato>(&csv)? {
        let mut c = row?;
        c.fill_derived();
        sink.push(&c)?;
    }
    sink.finish()?;

    let csv = fetch_brasil_csv(&root, VOTES_MUNZONA)?;
    let mut sink = ParquetSink::<VotoMunZona>::create(&root, &processed.join("votos_munzona_2026.parquet"))?;
    for row in tse_csv::rows::<VotoMunZona>(&csv)? {
        sink.push(&row?)?;
    }
    sink.finish()?;
    Ok(())
}

/// Downloads a TSE ZIP if it changed, extracts only its `_BRASIL.csv` (which
/// already holds every state plus `_BR`), and returns that file's path.
///
/// `consulta_cand/x.zip` -> `data/raw/tse/consulta_cand/x.zip`, extracted to
/// `data/raw/tse/consulta_cand/x/`.
fn fetch_brasil_csv(root: &Path, file: &str) -> Result<PathBuf> {
    let url = format!("{TSE_CDN}/{file}");
    let zip_path = root.join("raw/tse").join(file);
    let out_dir = zip_path.with_extension("");

    let (outcome, _meta) = download::fetch(root, &url, &zip_path)?;
    let fresh = outcome == Outcome::Downloaded;
    let is_brasil = |p: &Path| {
        p.file_stem()
            .is_some_and(|s| s.to_string_lossy().ends_with("_BRASIL"))
    };
    let files = extract::extract(
        root,
        &zip_path,
        &out_dir,
        fresh,
        extract::DEFAULT_LIMITS,
        is_brasil,
    )?;
    match files.as_slice() {
        [one] => Ok(one.clone()),
        _ => bail!(
            "expected one _BRASIL.csv in {}, found {}",
            zip_path.display(),
            files.len()
        ),
    }
}

/// A short check in the terminal; detailed questions go to DuckDB.
/// Set `IG_SAMPLES=<n>` to also print n example values for each outcome.
fn print_summary(rows: &[RedeSocial], extractions: &[Extraction], usernames: &[output::UsernameRow]) {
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

/// The data folder: `$ELEICOES_DATA_DIR` if set, otherwise `<workspace>/data`
/// (#9: no longer depends on the directory the command is run from).
/// It may itself be a symlink; it is resolved once here and everything below
/// it must be real folders (see `safe_fs`).
fn data_root() -> Result<PathBuf> {
    let dir = match env::var_os("ELEICOES_DATA_DIR") {
        Some(d) => PathBuf::from(d),
        None => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"),
    };
    // The one exception: creating the data root itself. safe_fs checks paths
    // *below* the root, so the root has to exist (and be resolved) first.
    #[allow(clippy::disallowed_methods)]
    fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    dir.canonicalize()
        .with_context(|| format!("resolving {}", dir.display()))
}
