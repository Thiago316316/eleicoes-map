//! Which candidates of a race a fetch asks about: everyone, or those elected plus the most voted
//! who weren't (the cut for senator and deputies, decided 03/12/2026). Shared by `ingest-ads` and
//! `ingest-ig`, so both fetch exactly the same candidates.
//!
//! # What this file does, function by function
//!
//! 1. [`race_candidates`]: the candidates of one office in one round, after the selection.
//!    1. [`valid_votes_by_candidate`]: each candidate's valid votes in that office and round.
//!    2. [`elected_and_runners_up`]: per race (state, or `BR`), the elected and the runners-up.
//!       - [`runners_up`]: the most voted who weren't elected.
//!
//! # The cut
//!
//! A race is one office in one electoral unit (`electoral_unit_abbreviation`: a state, or `BR`
//! for president). Kept: everyone elected in it, plus the `count` most voted who weren't elected.
//! A candidate with no valid votes is never a runner-up: so a race with no results yet (Amapá's
//! deputies, 2026-11-20) brings no runners-up, only no one.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use anyhow::Result;

use crate::tse::{Candidate, VotesByMunicipalityZone};

/// Who a fetch asks about in a race.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateSelection {
    /// Every candidate (president, governor).
    Everyone,
    /// Those elected, plus this many of the most voted who weren't (senator, deputies).
    ElectedAndRunnersUp(usize),
}

/// The candidates of `office_code` in `round_number`, in every state, kept by `selection`
/// (one row each: the table has a row per round). Sorted by candidate id.
pub fn race_candidates(
    root: &Path,
    year: u16,
    office_code: u8,
    round_number: u8,
    selection: CandidateSelection,
) -> Result<Vec<Candidate>> {
    let candidates: Vec<Candidate> = crate::read_all::<Candidate>(root, year)?
        .into_iter()
        .filter(|candidate| candidate.office_code == office_code && candidate.round_number == round_number)
        .collect();
    let mut selected = match selection {
        CandidateSelection::Everyone => candidates,
        CandidateSelection::ElectedAndRunnersUp(count) => {
            let votes = valid_votes_by_candidate(root, year, office_code, round_number)?;
            elected_and_runners_up(candidates, &votes, count)
        }
    };
    selected.sort_by_key(|candidate| candidate.candidate_id);
    Ok(selected)
}

/// Candidate id → valid nominal votes in that office and round, summed over every zone (votes
/// abroad included). Streamed: the table has 6.7 million rows.
fn valid_votes_by_candidate(
    root: &Path,
    year: u16,
    office_code: u8,
    round_number: u8,
) -> Result<HashMap<u64, u64>> {
    let mut votes: HashMap<u64, u64> = HashMap::new();
    for batch in crate::read_batches::<VotesByMunicipalityZone>(root, year)? {
        for row in batch? {
            if row.office_code == office_code && row.round_number == round_number {
                *votes.entry(row.candidate_id).or_default() += u64::from(row.valid_nominal_votes);
            }
        }
    }
    Ok(votes)
}

/// Per race (electoral unit): every elected candidate, plus [`runners_up`].
fn elected_and_runners_up(
    candidates: Vec<Candidate>,
    votes: &HashMap<u64, u64>,
    count: usize,
) -> Vec<Candidate> {
    let mut races: BTreeMap<String, Vec<Candidate>> = BTreeMap::new();
    for candidate in candidates {
        races
            .entry(candidate.electoral_unit_abbreviation.clone())
            .or_default()
            .push(candidate);
    }
    let mut selected = Vec::new();
    for race in races.into_values() {
        let (elected, not_elected): (Vec<Candidate>, Vec<Candidate>) =
            race.into_iter().partition(|candidate| candidate.elected);
        selected.extend(elected);
        selected.extend(runners_up(not_elected, votes, count));
    }
    selected
}

/// The `count` most voted (ties: lower candidate id first); candidates without valid votes left out.
fn runners_up(not_elected: Vec<Candidate>, votes: &HashMap<u64, u64>, count: usize) -> Vec<Candidate> {
    let votes_of = |candidate: &Candidate| votes.get(&candidate.candidate_id).copied().unwrap_or(0);
    let mut with_votes: Vec<Candidate> = not_elected
        .into_iter()
        .filter(|candidate| votes_of(candidate) > 0)
        .collect();
    with_votes.sort_by_key(|candidate| (std::cmp::Reverse(votes_of(candidate)), candidate.candidate_id));
    with_votes.truncate(count);
    with_votes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A candidate of the race `state`, elected or not.
    fn candidate(candidate_id: u64, state: &str, elected: bool) -> Candidate {
        Candidate {
            election_year: 2026,
            round_number: 1,
            election_code: 1,
            state_abbreviation: state.into(),
            electoral_unit_abbreviation: state.into(),
            electoral_unit_name: state.into(),
            office_code: 5,
            office_name: "SENADOR".into(),
            candidate_id,
            ballot_number: 1,
            candidate_name: String::new(),
            ballot_name: String::new(),
            social_name: None,
            party_number: 1,
            party_abbreviation: String::new(),
            party_name: String::new(),
            federation_number: None,
            federation_abbreviation: None,
            gender: String::new(),
            education_level: String::new(),
            occupation: String::new(),
            round_result_code: None,
            round_result: None,
            elected,
        }
    }

    #[test]
    fn each_race_keeps_its_elected_and_its_two_most_voted() {
        let candidates = vec![
            candidate(1, "SP", true),
            candidate(2, "SP", false),
            candidate(3, "SP", false),
            candidate(4, "SP", false),
            candidate(5, "AP", false),
            candidate(6, "AP", false),
        ];
        // SP: 2 has the fewest votes; AP has no results at all.
        let votes = HashMap::from([(1, 900), (2, 10), (3, 500), (4, 300)]);
        let mut kept: Vec<u64> = elected_and_runners_up(candidates, &votes, 2)
            .iter()
            .map(|candidate| candidate.candidate_id)
            .collect();
        kept.sort_unstable();
        assert_eq!(kept, [1, 3, 4]);
    }

    /// One zone's valid votes for a candidate, in round 1 of the senate.
    fn zone_votes(candidate_id: u64, valid_nominal_votes: u32) -> VotesByMunicipalityZone {
        VotesByMunicipalityZone {
            round_number: 1,
            office_code: 5,
            state_abbreviation: "SP".into(),
            tse_municipality_code: 71072,
            municipality_name: "SÃO PAULO".into(),
            electoral_zone_number: 1,
            candidate_id,
            ballot_number: 1,
            nominal_votes: valid_nominal_votes,
            valid_nominal_votes,
            vote_destination_type: "Válido".into(),
        }
    }

    /// Writes `rows` as their table, for 2026, under `root`.
    fn write_rows<Row: crate::Table>(root: &Path, rows: &[Row]) {
        let mut sink = crate::ParquetSink::<Row>::for_table(root, 2026).unwrap();
        for row in rows {
            sink.push(row).unwrap();
        }
        sink.finish().unwrap();
    }

    /// The senate of SP (1 elected, 2 not) and a deputy, with their votes: candidate 2 has two
    /// zones (100 + 150 = 250, more than candidate 3's 200).
    fn write_senate_tables(root: &Path) {
        let mut deputy = candidate(9, "SP", false);
        deputy.office_code = 6;
        let candidates = [
            candidate(1, "SP", true),
            candidate(2, "SP", false),
            candidate(3, "SP", false),
            deputy,
        ];
        write_rows(root, &candidates);
        let votes = [
            zone_votes(1, 900),
            zone_votes(2, 100),
            zone_votes(2, 150),
            zone_votes(3, 200),
        ];
        write_rows(root, &votes);
    }

    #[test]
    fn the_cut_reads_the_candidates_and_votes_tables() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        write_senate_tables(&root);
        let ids = |selection| -> Vec<u64> {
            race_candidates(&root, 2026, 5, 1, selection)
                .unwrap()
                .iter()
                .map(|candidate| candidate.candidate_id)
                .collect()
        };
        assert_eq!(ids(CandidateSelection::Everyone), [1, 2, 3]);
        assert_eq!(ids(CandidateSelection::ElectedAndRunnersUp(1)), [1, 2]);
    }
}
