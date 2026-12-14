//! Step 12f: the search index, `engine/site/search.json` (`docs/site_data.md` §3): every candidate of the
//! election once, with what the search box and the map's names need.
//!
//! # What this file does, function by function
//!
//! 1. [`write_search_index`]: the index of every candidate, through `safe_fs`; returns how many.
//!    1. [`search_entry`]: one candidate, from their last round.
//!       - [`shown_name`]: the social name when there is one, else the civil name.
//!       - [`search_key`]: ballot name and name, lowercase, accents and punctuation folded.
//!    2. [`candidate_files::write_json`]: the file.
//!
//! The page must fold what is typed the same way as [`search_key`] (`tables::name_text::normalize`,
//! then lowercase): accents and Cyrillic look-alikes to plain letters, every other character a space.

use std::path::Path;

use anyhow::Result;
use serde::Serialize;
use tables::name_text;
use tables::tse::Candidate;

use crate::candidate_files::{self, ElectionResults};

/// The file, under `data/`.
const SEARCH_FILE: &str = "processed/engine/site/search.json";

/// The whole index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchIndex {
    pub version: u32,
    pub candidates: Vec<SearchEntry>,
}

/// One candidate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchEntry {
    pub candidate_id: u64,
    pub ballot_name: String,
    pub name: String,
    pub office: &'static str,
    pub state_abbreviation: String,
    pub party_abbreviation: String,
    pub result: Option<&'static str>,
    pub search_key: String,
}

/// Writes the index of every candidate in `results`, by candidate id.
pub fn write_search_index(root: &Path, results: &ElectionResults) -> Result<usize> {
    let rounds = results.candidates.values();
    let candidates: Vec<SearchEntry> = rounds
        .filter_map(|rounds_run| rounds_run.last())
        .map(search_entry)
        .collect();
    let count = candidates.len();
    let index = SearchIndex {
        version: candidate_files::SITE_DATA_VERSION,
        candidates,
    };
    candidate_files::write_json(root, &root.join(SEARCH_FILE), &index)?;
    println!(
        "search index: {count} candidates in {}",
        root.join(SEARCH_FILE).display()
    );
    Ok(count)
}

/// The entry of a candidate, from the row of their last round.
fn search_entry(last_round: &Candidate) -> SearchEntry {
    let name = shown_name(last_round).to_owned();
    SearchEntry {
        candidate_id: last_round.candidate_id,
        search_key: search_key(&last_round.ballot_name, &name),
        ballot_name: last_round.ballot_name.clone(),
        name,
        office: candidate_files::office_key(last_round.office_code),
        state_abbreviation: last_round.electoral_unit_abbreviation.clone(),
        party_abbreviation: last_round.party_abbreviation.clone(),
        result: candidate_files::final_result(last_round),
    }
}

/// `social_name` when the candidate has a non-blank one, else `candidate_name`.
fn shown_name(row: &Candidate) -> &str {
    let social_name = row
        .social_name
        .as_deref()
        .filter(|social_name| !social_name.trim().is_empty());
    social_name.unwrap_or(&row.candidate_name)
}

/// `"LULA"`, `"LUIZ INÁCIO LULA DA SILVA"` → `"lula luiz inacio lula da silva"`.
fn search_key(ballot_name: &str, name: &str) -> String {
    name_text::normalize(&format!("{ballot_name} {name}")).to_lowercase()
}

#[cfg(test)]
mod tests;
