//! build-site: makes `data/site/`, the folder the website is served from.
//!
//! # What this file does, function by function
//!
//! 1. [`main`]: the data folder, `web/` and the built WASM module, then [`build_site`].
//! 2. [`build_site`]: the steps below, in order.
//!    1. [`start_empty_site_folder`]: the previous site is deleted.
//!    2. [`site_files::copy_page`]: the page and its hash-checked libraries ([`site_files`]).
//!       Then [`site_files::copy_wasm_module`]: the page's WASM module and its JS glue (step 13c).
//!    3. [`copy_tiles`]: the map tiles.
//!    4. [`president_round_2_results`]: the votes per municipality ([`race_results`]).
//!    5. [`print_results_summary`]: each candidate's votes, and the municipalities.
//!    6. [`write_results`]: the results JSON (the page of step 7; step 13d moves it to the files below).
//!    7. [`municipality_names::write_municipality_names`]: municipality names for the page's CSV downloads
//!       ([`municipality_names`], UI round 7).
//!    8. [`engine_files::copy_engine_files`]: the engine's site files, by an allowlist of names
//!       ([`engine_files`], step 13a).
//!    9. [`manifest::write_manifest`]: the SHA-256 of every file above ([`manifest`]).
//!
//! # The folder
//!
//! Deployment rule #12: only this folder is ever deployed, never the repository.
//! So everything the page needs is copied or generated into it, and nothing
//! else may be put there (no raw data, no `declared_url`, no personal data).
//!
//! ```text
//! data/site/
//!   index.html, style.css, *.js          the page (from web/: main.js and its modules, step 13d)
//!   vendor/                              MapLibre + PMTiles (hash-checked)
//!   tiles/municipalities_2025.pmtiles    the shapes (from ingest-ibge)
//!   results/president_2026_round_2.json  the votes (made here)
//!   wasm/site_engine_bg.wasm, .js        the WASM module and its glue (`just build-wasm`, step 13c)
//!   search.json, themes.json,            from the engine (`just engine`, docs/site_data.md)
//!   settings.json
//!   municipalities.json                  IBGE code → name and state, for the CSV downloads (made here)
//!   maps/<office>_round_<n>.json         from the engine
//!   candidates/<candidate_id>.json       from the engine: texts cut, the most seen mentions only
//!   manifest.sha256                      the hash of every file above (security #13)
//! ```
//!
//! The folder is rebuilt from scratch on every run, so a file removed from the
//! list above disappears from the site too.

mod engine_files;
mod manifest;
mod municipality_names;
mod race_results;
mod site_files;

use std::path::{Path, PathBuf};

use anyhow::Result;
use files::safe_fs;
use tables::tse::{Candidate, MunicipalityCodes, VotesByMunicipalityZone};

use race_results::{Race, RaceResults};

const ELECTION_YEAR: u16 = 2026;
/// The IBGE mesh the tiles were made from (see ingest-ibge).
const MESH_YEAR: u16 = 2025;
const PRESIDENT_ROUND_2: Race = Race {
    office_code: 1,
    round_number: 2,
};

/// Rebuilds `data/site/` from the data folder and the repository's `web/`.
fn main() -> Result<()> {
    // `web/` is in the repository: <workspace>/web. `just build-wasm` writes the module to
    // <workspace>/target/site-engine.
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (web_folder, wasm_folder) = (workspace.join("web"), workspace.join("target/site-engine"));
    build_site(&files::data_root()?, (&web_folder, &wasm_folder))?;
    Ok(())
}

/// `<root>/site/`: the page and libraries from `web_folder`, the WASM module from `wasm_folder`, the tiles,
/// the results, the engine's files and the manifest. Returns the site folder.
fn build_site(root: &Path, (web_folder, wasm_folder): (&Path, &Path)) -> Result<PathBuf> {
    let site_folder = root.join("site");
    start_empty_site_folder(root, &site_folder)?;
    site_files::copy_page(root, web_folder, &site_folder)?;
    site_files::copy_wasm_module(root, wasm_folder, &site_folder)?;
    copy_tiles(root, &site_folder)?;
    let results = president_round_2_results(root)?;
    print_results_summary(&results);
    write_results(root, &site_folder, &results)?;
    let municipality_count = municipality_names::write_municipality_names(root, &site_folder, ELECTION_YEAR)?;
    println!("municipality names: {municipality_count}");
    let engine_counts = engine_files::copy_engine_files(root, &site_folder)?;
    let manifest_files = manifest::write_manifest(root, &site_folder)?;
    println!(
        "engine files: {} maps, {} candidates; manifest: {manifest_files} files",
        engine_counts.map_files, engine_counts.candidate_files
    );
    println!("wrote {}", site_folder.display());
    Ok(site_folder)
}

/// Deletes the previous `data/site/` and makes it again, empty.
fn start_empty_site_folder(root: &Path, site_folder: &Path) -> Result<()> {
    if site_folder.exists() {
        safe_fs::remove_dir_all(root, site_folder)?;
    }
    safe_fs::create_dir_all(root, site_folder)
}

/// The map tiles ingest-ibge made → `tiles/`.
fn copy_tiles(root: &Path, site_folder: &Path) -> Result<()> {
    let tiles_name = format!("municipalities_{MESH_YEAR}.pmtiles");
    site_files::copy_file(
        root,
        &root.join("processed/tiles").join(&tiles_name),
        &site_folder.join("tiles").join(&tiles_name),
    )
}

/// The president's 2nd round from the TSE tables.
fn president_round_2_results(root: &Path) -> Result<RaceResults> {
    let candidates: Vec<Candidate> = tables::read_all(root, ELECTION_YEAR)?;
    let municipality_codes: Vec<MunicipalityCodes> = tables::read_all(root, ELECTION_YEAR)?;
    let vote_batches = tables::read_batches::<VotesByMunicipalityZone>(root, ELECTION_YEAR)?;
    race_results::race_results(PRESIDENT_ROUND_2, &candidates, &municipality_codes, vote_batches)
}

/// Each candidate's valid votes, and the number of municipalities.
fn print_results_summary(results: &RaceResults) {
    for candidate in &results.candidates {
        println!(
            "{} ({}): {} valid votes",
            candidate.ballot_name, candidate.party_abbreviation, candidate.valid_votes
        );
    }
    println!("{} municipalities", results.votes_by_municipality.len());
}

/// The results → `results/president_<year>_round_2.json`.
fn write_results(root: &Path, site_folder: &Path, results: &RaceResults) -> Result<()> {
    let results_path = site_folder.join(format!("results/president_{ELECTION_YEAR}_round_2.json"));
    safe_fs::create_dir_all(root, &site_folder.join("results"))?;
    // serde_json escapes every text value, so names can't break the file.
    safe_fs::write_atomic(root, &results_path, &serde_json::to_vec(results)?)
}

#[cfg(test)]
mod tests;
