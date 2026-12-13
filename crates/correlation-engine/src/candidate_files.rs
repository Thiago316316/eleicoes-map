//! Step 12d: one file per candidate, `engine/candidates/<candidate_id>.json`, in the shape of
//! `docs/site_data.md` §5. Texts are kept whole here; step 13a writes the site's copy (texts cut,
//! `@mentions` removed) into `data/site/`.
//!
//! # What this file does, function by function
//!
//! 1. [`write_candidate_files`]: every candidate's file, into a folder that replaces the last one only
//!    once complete; returns how many.
//!    1. [`read_candidate_rounds`]: each candidate's rows of `candidates`, round 1 first.
//!    2. [`vote_totals::read_vote_totals`]: the valid votes, added up.
//!    3. [`municipality_profiles::read_municipality_profiles`]: census and electorate per municipality.
//!    4. [`spending::read_spending_totals`]: the own ads' money, delivery, audience and themes.
//!    5. [`item_sources::read_item_sources`]: accounts, posts, ads, texts and each item's themes.
//!    6. [`candidate_file`]: one candidate's file.
//!       - [`card::card`], [`card::timeline_end`], [`card::votes_by_municipality`].
//!       - [`demography::demography`] (`null` for offices without votes of their own, and without
//!         any vote), [`spending::SpendingTotals::spending`], [`items::candidate_items`].
//!    7. [`write_json`]: one file, through `safe_fs`.

mod card;
mod demography;
mod item_sources;
mod items;
mod municipality_profiles;
mod spending;
mod vote_totals;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use anyhow::{Context, Result};
use files::safe_fs;
use serde::Serialize;
use tables::engine::{CandidateMention, CandidateOwnAd};
use tables::tse::Candidate;

use crate::theme_lists::ThemeTerm;

use item_sources::ItemSources;
use municipality_profiles::MunicipalityProfile;
use spending::SpendingTotals;
use vote_totals::VoteTotals;

/// The version of `docs/site_data.md` these files follow.
const SITE_DATA_VERSION: u32 = 1;
/// The first day of every timeline.
const TIMELINE_START: &str = "2026-01-01";
/// The year of the IBGE municipal mesh (major regions): the last one before the election.
const MESH_YEAR: u16 = 2025;
/// The folder of the files, under `data/processed/`.
const CANDIDATES_FOLDER: &str = "processed/engine/candidates";

/// One candidate's file (`docs/site_data.md` §5).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CandidateFile {
    pub version: u32,
    pub candidate_id: u64,
    pub timeline_start: &'static str,
    pub timeline_end: &'static str,
    pub card: card::Card,
    pub votes_by_municipality: BTreeMap<String, BTreeMap<String, [u64; 2]>>,
    pub demography: Option<demography::Demography>,
    pub spending: Option<spending::Spending>,
    #[serde(flatten)]
    pub items: items::CandidateItems,
}

/// What the files are made from, read once for every candidate.
struct CandidateSources<'sources> {
    vote_totals: &'sources VoteTotals,
    profiles: &'sources HashMap<u32, MunicipalityProfile>,
    spending_totals: &'sources SpendingTotals,
    item_sources: &'sources ItemSources,
}

/// Writes the file of every candidate of `year`, from step 12b's `own` ads and mentions and the theme
/// list `terms`; a missing table stops the run, and the last complete folder stays in place.
pub fn write_candidate_files(
    root: &Path,
    year: u16,
    (own, mentions): (&[CandidateOwnAd], &[CandidateMention]),
    terms: &[ThemeTerm],
) -> Result<usize> {
    let candidates = read_candidate_rounds(root, year)?;
    let vote_totals = vote_totals::read_vote_totals(root, year)?;
    let profiles = municipality_profiles::read_municipality_profiles(root, year, MESH_YEAR)?;
    let spending_totals = spending::read_spending_totals(root, year, own)?;
    let item_sources = item_sources::read_item_sources(root, year, (own, mentions), terms)?;
    let sources = CandidateSources {
        vote_totals: &vote_totals,
        profiles: &profiles,
        spending_totals: &spending_totals,
        item_sources: &item_sources,
    };
    let folder = root.join(CANDIDATES_FOLDER);
    let part = safe_fs::start_folder_replacement(root, &folder)?;
    for (candidate_id, rounds_run) in &candidates {
        let file = candidate_file(*candidate_id, rounds_run, &sources);
        write_json(root, &part.join(format!("{candidate_id}.json")), &file)?;
    }
    safe_fs::replace_folder(root, &part, &folder)?;
    println!("candidate files: {} in {}", candidates.len(), folder.display());
    Ok(candidates.len())
}

/// Candidate id → their rows, one per round they ran, round 1 first.
fn read_candidate_rounds(root: &Path, year: u16) -> Result<BTreeMap<u64, Vec<Candidate>>> {
    let mut candidates: BTreeMap<u64, Vec<Candidate>> = BTreeMap::new();
    for row in tables::read_all::<Candidate>(root, year)? {
        candidates.entry(row.candidate_id).or_default().push(row);
    }
    for rounds_run in candidates.values_mut() {
        rounds_run.sort_by_key(|row| row.round_number);
    }
    Ok(candidates)
}

/// The file of one candidate.
fn candidate_file(candidate_id: u64, rounds_run: &[Candidate], sources: &CandidateSources) -> CandidateFile {
    let vote_totals = sources.vote_totals;
    let timeline_end = card::timeline_end(rounds_run);
    CandidateFile {
        version: SITE_DATA_VERSION,
        candidate_id,
        timeline_start: TIMELINE_START,
        timeline_end,
        card: card::card(rounds_run, vote_totals),
        votes_by_municipality: card::votes_by_municipality(rounds_run, vote_totals),
        demography: demography::demography(rounds_run, vote_totals, sources.profiles),
        spending: sources.spending_totals.spending(candidate_id),
        items: items::candidate_items(candidate_id, (TIMELINE_START, timeline_end), sources.item_sources),
    }
}

/// `value` as compact JSON at `path`.
fn write_json<Value: Serialize>(root: &Path, path: &Path, value: &Value) -> Result<()> {
    let bytes = serde_json::to_vec(value).with_context(|| format!("encoding {}", path.display()))?;
    safe_fs::write_atomic(root, path, &bytes)
}

#[cfg(test)]
pub(crate) mod tests;
