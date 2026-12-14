//! Step 12e: what the map shows with no candidate chosen, one file per voted office and round,
//! `engine/site/maps/<office>_round_<n>.json` (`docs/site_data.md` §4): the elected and the valid votes per
//! state, the most voted candidate and the valid votes per municipality. Names are left to `search.json`.
//!
//! # What this file does, function by function
//!
//! 1. [`write_map_files`]: every office and round that has candidates, into a folder that replaces the
//!    last one only once complete; returns how many files.
//!    1. [`races`]: each voted office and round, with its candidates' rows.
//!    2. [`map_file`]: one office and round.
//!       1. [`states`]: the elected (most voted first) and valid votes of each state.
//!       2. [`municipalities`]: the most voted candidate and valid votes of each municipality.
//!          - [`more_voted`]: which of two (votes, id) wins: more votes, then the lower id.
//!    3. [`candidate_files::write_json`]: one file, through `safe_fs`.
//!
//! Tests in `map_files/tests.rs`.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use files::safe_fs;
use serde::Serialize;
use tables::tse::Candidate;

use crate::candidate_files::vote_totals::VoteTotals;
use crate::candidate_files::{self, ElectionResults};

/// The folder of the files, under `data/`.
const MAPS_FOLDER: &str = "processed/engine/site/maps";

/// One office and round (`docs/site_data.md` §4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapFile {
    pub version: u32,
    pub office: &'static str,
    pub round_number: u8,
    pub states: BTreeMap<String, StateResult>,
    pub municipalities: BTreeMap<String, MunicipalityResult>,
}

/// The elected and the valid votes of a state (`BR` for president).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StateResult {
    pub elected: Vec<u64>,
    pub valid_votes: u64,
}

/// The most voted candidate of a municipality, and its valid votes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MunicipalityResult {
    pub most_voted: u64,
    pub most_voted_votes: u64,
    pub valid_votes: u64,
}

/// Writes the map files of `results`; the last complete folder stays in place on an error.
pub fn write_map_files(root: &Path, results: &ElectionResults) -> Result<usize> {
    let races = races(results);
    let folder = root.join(MAPS_FOLDER);
    let part = safe_fs::start_folder_replacement(root, &folder)?;
    for ((office_code, round_number), rows) in &races {
        let file = map_file((*office_code, *round_number), rows, &results.vote_totals);
        let name = format!("{}_round_{round_number}.json", file.office);
        candidate_files::write_json(root, &part.join(name), &file)?;
    }
    safe_fs::replace_folder(root, &part, &folder)?;
    println!("map files: {} in {}", races.len(), folder.display());
    Ok(races.len())
}

/// (office code, round) → the rows of its candidates, for the offices with votes of their own.
fn races(results: &ElectionResults) -> BTreeMap<(u8, u8), Vec<&Candidate>> {
    let mut races: BTreeMap<(u8, u8), Vec<&Candidate>> = BTreeMap::new();
    let rows = results.candidates.values().flatten();
    for row in rows.filter(|row| candidate_files::is_voted_office(row.office_code)) {
        races
            .entry((row.office_code, row.round_number))
            .or_default()
            .push(row);
    }
    races
}

/// The map of one office and round.
fn map_file((office_code, round_number): (u8, u8), rows: &[&Candidate], vote_totals: &VoteTotals) -> MapFile {
    MapFile {
        version: candidate_files::SITE_DATA_VERSION,
        office: candidate_files::office_key(office_code),
        round_number,
        states: states((office_code, round_number), rows, vote_totals),
        municipalities: municipalities((office_code, round_number), rows, vote_totals),
    }
}

/// State (the candidates' electoral unit) → its elected, most voted first, and its valid votes.
fn states(
    (office_code, round_number): (u8, u8),
    rows: &[&Candidate],
    vote_totals: &VoteTotals,
) -> BTreeMap<String, StateResult> {
    let mut elected_by_state: BTreeMap<&str, Vec<(u64, u64)>> = BTreeMap::new();
    for row in rows {
        let elected = elected_by_state.entry(&row.state_abbreviation).or_default();
        if row.elected {
            let votes = vote_totals
                .candidate_votes(row.candidate_id, round_number)
                .map_or(0, |votes| votes.total);
            elected.push((votes, row.candidate_id));
        }
    }
    let results = elected_by_state.into_iter().map(|(state, mut elected)| {
        elected.sort_by(|first, second| more_voted(*first, *second));
        let valid_votes = vote_totals.office_valid_votes(office_code, round_number, state);
        (
            state.to_owned(),
            StateResult {
                elected: elected
                    .into_iter()
                    .map(|(_, candidate_id)| candidate_id)
                    .collect(),
                valid_votes,
            },
        )
    });
    results.collect()
}

/// IBGE code → the most voted candidate there, their votes, and the office's valid votes there.
fn municipalities(
    (office_code, round_number): (u8, u8),
    rows: &[&Candidate],
    vote_totals: &VoteTotals,
) -> BTreeMap<String, MunicipalityResult> {
    let mut best: BTreeMap<u32, (u64, u64)> = BTreeMap::new();
    for row in rows {
        let Some(votes) = vote_totals.candidate_votes(row.candidate_id, round_number) else {
            continue;
        };
        for (&code, &count) in &votes.by_municipality {
            let challenger = (count, row.candidate_id);
            let leader = best.entry(code).or_insert(challenger);
            if more_voted(challenger, *leader).is_lt() {
                *leader = challenger;
            }
        }
    }
    let results = best.into_iter().map(|(code, (most_voted_votes, most_voted))| {
        let valid_votes = vote_totals.office_valid_votes_in(office_code, round_number, code);
        (
            code.to_string(),
            MunicipalityResult {
                most_voted,
                most_voted_votes,
                valid_votes,
            },
        )
    });
    results.collect()
}

/// Orders (votes, candidate id) pairs: more votes first, then the lower id.
fn more_voted(
    (first_votes, first_id): (u64, u64),
    (second_votes, second_id): (u64, u64),
) -> std::cmp::Ordering {
    second_votes.cmp(&first_votes).then(first_id.cmp(&second_id))
}

#[cfg(test)]
mod tests;
