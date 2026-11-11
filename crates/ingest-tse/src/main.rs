//! ingest-tse: download one TSE ZIP (only if it changed on the server) and
//! unzip it (step 2), then read its Latin-1 CSV into typed structs (step 3).
//! Security measures: see docs/security_risc_to_evaluate.md.

mod download;
mod extract;
mod rede_social;
mod safe_fs;
mod tse_csv;

use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use download::Outcome;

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

/// A quick look at what was read, to check the types and decoding by eye.
fn print_summary(rows: &[RedeSocial]) {
    let candidates: HashSet<u64> = rows.iter().map(|r| r.sq_candidato).collect();
    let instagram = rows.iter().filter(|r| r.ds_url.to_uppercase().contains("INSTAGRAM")).count();
    let accented = rows.iter().filter(|r| !r.ds_url.is_ascii()).count();

    println!("{} links from {} candidates", rows.len(), candidates.len());
    println!("{instagram} links mention INSTAGRAM");
    println!("{accented} links have non-ASCII characters, e.g.:");
    for r in rows.iter().filter(|r| !r.ds_url.is_ascii()).take(3) {
        println!("  {} {} {:?}", r.sg_uf, r.sq_candidato, r.ds_url);
    }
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
