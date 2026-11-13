//! ingest-tse: download one TSE ZIP (only if it changed on the server) and
//! unzip it (step 2), read its Latin-1 CSV into typed structs (step 3), and
//! extract Instagram usernames from the declared links (step 4).
//! Security measures: see docs/security_risc_to_evaluate.md.

mod download;
mod extract;
mod instagram;
mod rede_social;
mod safe_fs;
mod tse_csv;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use download::Outcome;

use instagram::{Extraction, Source};
use rede_social::RedeSocial;

const TSE_CDN: &str = "https://cdn.tse.jus.br/estatistica/sead/odsele";

const FILE: &str = "consulta_cand/rede_social_candidato_2026.zip";

fn main() -> Result<()> {
    let url = format!("{TSE_CDN}/{FILE}");
    let root = data_root()?;
    let zip_path = root.join("raw/tse").join(FILE);
    // data/raw/tse/consulta_cand/rede_social_candidato_2026/  (folder for the CSVs)
    let out_dir = zip_path.with_extension("");

    let (outcome, _meta) = download::fetch(&root, &url, &zip_path)?;
    let fresh = outcome == Outcome::Downloaded;
    let files = extract::extract(&root, &zip_path, &out_dir, fresh, extract::DEFAULT_LIMITS)?;

    println!("{} files in {}", files.len(), out_dir.display());

    // Read only the _BRASIL file: it already holds every state plus _BR (president).
    let brasil = files
        .iter()
        .find(|p| p.file_stem().is_some_and(|s| s.to_string_lossy().ends_with("_BRASIL")))
        .context("no _BRASIL.csv in the ZIP")?;

    let rows: Vec<RedeSocial> = tse_csv::read_all(brasil)?;
    print_summary(&rows);
    Ok(())
}

/// What step 4 extracted, by outcome and source. Set `IG_SAMPLES=<n>` to also
/// print n example values for each outcome, to review the rules by eye.
fn print_summary(rows: &[RedeSocial]) {
    let candidates: HashSet<u64> = rows.iter().map(|r| r.sq_candidato).collect();
    println!("{} links from {} candidates", rows.len(), candidates.len());

    let samples: usize = env::var("IG_SAMPLES").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut by_outcome: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut by_source: BTreeMap<Source, usize> = BTreeMap::new();
    // candidate -> their distinct usernames, and the best source for each candidate
    let mut handles: HashMap<u64, HashSet<String>> = HashMap::new();
    let mut best_source: HashMap<u64, Source> = HashMap::new();

    for r in rows {
        let outcome = instagram::extract(&r.ds_url);
        let label = match &outcome {
            Extraction::Found(_) => "found",
            Extraction::NotInstagram => "not instagram",
            Extraction::PostLink => "post link",
            Extraction::NotProfile => "not a profile",
            Extraction::NoHandle => "no handle",
            Extraction::Invalid(_) => "invalid",
        };
        by_outcome.entry(label).or_default().push(&r.ds_url);
        if let Extraction::Found(found) = outcome {
            for h in found {
                *by_source.entry(h.source).or_default() += 1;
                let best = best_source.entry(r.sq_candidato).or_insert(h.source);
                *best = (*best).min(h.source);
                handles.entry(r.sq_candidato).or_default().insert(h.username);
            }
        }
    }

    println!("\nper DS_URL value:");
    for (label, values) in &by_outcome {
        println!("  {label:<14} {:>6}", values.len());
        for v in values.iter().take(samples) {
            println!("      {v:?}");
        }
    }
    println!("usernames found, by how they were found: {by_source:?}");

    let mut per_source: BTreeMap<Source, usize> = BTreeMap::new();
    for s in best_source.values() {
        *per_source.entry(*s).or_default() += 1;
    }
    let several = handles.values().filter(|h| h.len() > 1).count();
    println!(
        "\ncandidates with at least one username: {} ({several} with more than one)",
        handles.len()
    );
    println!("  by most certain source: {per_source:?}");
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
    fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    dir.canonicalize().with_context(|| format!("resolving {}", dir.display()))
}
