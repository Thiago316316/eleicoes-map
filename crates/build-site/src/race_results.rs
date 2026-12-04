//! One race's votes per IBGE municipality: the data the map colours by.
//!
//! # What this file does, function by function
//!
//! 1. [`race_results`]: the race's candidates and their votes per municipality, most voted first.
//!    1. [`race_candidates`]: the candidates of the race.
//!    2. [`sum_votes_by_municipality`]: every zone's votes added up per IBGE municipality.
//!       - [`is_in_race_in_brazil`]: the vote row counts for this map.
//!       - [`vote_place`]: its IBGE code and its candidate's position.
//!    3. [`candidate_totals`]: each candidate's total.
//!    4. [`most_voted_first`]: the order of the candidates in the file.
//!    5. [`ordered_candidates`]: the candidates in that order, with their totals.
//!
//! # How
//!
//! The votes table is per municipality **and electoral zone**, with TSE codes.
//! The map tiles use IBGE codes. So for one race we:
//! 1. pick its candidates (office + round) from the candidates table;
//! 2. turn each vote row's TSE code into the IBGE code (`municipality_codes`);
//! 3. add up the valid votes of every zone of the municipality, per candidate.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use tables::tse::{Candidate, MunicipalityCodes, VotesByMunicipalityZone};

/// Which race: e.g. president (`office_code` 1), 2nd round.
#[derive(Debug, Clone, Copy)]
pub struct Race {
    pub office_code: u8,
    pub round_number: u8,
}

/// What goes into the JSON file. Only public results: names as on the ballot,
/// parties and vote counts.
#[derive(Debug, Serialize, PartialEq)]
pub struct RaceResults {
    pub office_name: String,
    pub round_number: u8,
    /// Most voted first. `votes_by_municipality` lists votes in this order.
    pub candidates: Vec<RaceCandidate>,
    /// IBGE code -> valid votes of each candidate, in the order of `candidates`.
    /// A `BTreeMap` so the file comes out sorted (same input = same file).
    pub votes_by_municipality: BTreeMap<u32, Vec<u64>>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct RaceCandidate {
    pub candidate_id: u64,
    pub ballot_name: String,
    pub party_abbreviation: String,
    /// Valid votes in Brazil (votes cast abroad, state `ZZ`, are not on the map).
    pub valid_votes: u64,
}

/// IBGE code -> valid votes of each candidate, in the order of the race's candidates.
type VotesByMunicipality = BTreeMap<u32, Vec<u64>>;

/// Adds up the votes of `race`. `vote_batches` is the votes table read in
/// batches (`tables::read_batches`), so the 6.7M rows never sit in memory at once.
pub fn race_results(
    race: Race,
    candidates: &[Candidate],
    municipality_codes: &[MunicipalityCodes],
    vote_batches: impl Iterator<Item = Result<Vec<VotesByMunicipalityZone>>>,
) -> Result<RaceResults> {
    let race_candidates = race_candidates(race, candidates)?;
    let mut votes_by_municipality =
        sum_votes_by_municipality(race, &race_candidates, municipality_codes, vote_batches)?;
    let totals = candidate_totals(&votes_by_municipality, race_candidates.len());
    let order = most_voted_first(&totals);
    for votes in votes_by_municipality.values_mut() {
        *votes = order.iter().map(|&position| votes[position]).collect();
    }
    Ok(RaceResults {
        office_name: race_candidates[0].office_name.clone(),
        round_number: race.round_number,
        candidates: ordered_candidates(&race_candidates, &totals, &order),
        votes_by_municipality,
    })
}

/// The race's candidates (office + round), in the table's order; none is an error.
fn race_candidates(race: Race, candidates: &[Candidate]) -> Result<Vec<&Candidate>> {
    let race_candidates: Vec<&Candidate> = candidates
        .iter()
        .filter(|candidate| {
            candidate.office_code == race.office_code && candidate.round_number == race.round_number
        })
        .collect();
    ensure!(
        !race_candidates.is_empty(),
        "no candidates for office {} round {}",
        race.office_code,
        race.round_number
    );
    Ok(race_candidates)
}

/// Every zone's valid votes of the race, added up per IBGE municipality. Votes abroad (`ZZ`)
/// are left out; a vote for someone outside the race, or a TSE code with no IBGE code, is an error.
fn sum_votes_by_municipality(
    race: Race,
    race_candidates: &[&Candidate],
    municipality_codes: &[MunicipalityCodes],
    vote_batches: impl Iterator<Item = Result<Vec<VotesByMunicipalityZone>>>,
) -> Result<VotesByMunicipality> {
    // candidate_id -> position in the vote lists.
    let position_of: HashMap<u64, usize> = race_candidates
        .iter()
        .enumerate()
        .map(|(position, candidate)| (candidate.candidate_id, position))
        .collect();
    let ibge_code_of: HashMap<u32, u32> = municipality_codes
        .iter()
        .map(|codes| (codes.tse_municipality_code, codes.ibge_municipality_code))
        .collect();
    let mut votes_by_municipality = VotesByMunicipality::new();
    for batch in vote_batches {
        for vote in batch? {
            if is_in_race_in_brazil(race, &vote) {
                let (ibge_code, position) = vote_place(&vote, &position_of, &ibge_code_of)?;
                votes_by_municipality
                    .entry(ibge_code)
                    .or_insert_with(|| vec![0; race_candidates.len()])[position] +=
                    u64::from(vote.valid_nominal_votes);
            }
        }
    }
    Ok(votes_by_municipality)
}

/// The vote row is of this race, and cast in Brazil (state `ZZ` is abroad: not on the map).
fn is_in_race_in_brazil(race: Race, vote: &VotesByMunicipalityZone) -> bool {
    vote.office_code == race.office_code
        && vote.round_number == race.round_number
        && vote.state_abbreviation != "ZZ"
}

/// Where the vote is added: its IBGE municipality, and its candidate's position.
fn vote_place(
    vote: &VotesByMunicipalityZone,
    position_of: &HashMap<u64, usize>,
    ibge_code_of: &HashMap<u32, u32>,
) -> Result<(u32, usize)> {
    let position = *position_of.get(&vote.candidate_id).with_context(|| {
        format!(
            "votes for {}, who is not a candidate in this race",
            vote.candidate_id
        )
    })?;
    let ibge_code = *ibge_code_of
        .get(&vote.tse_municipality_code)
        .with_context(|| format!("TSE municipality {} has no IBGE code", vote.tse_municipality_code))?;
    Ok((ibge_code, position))
}

/// Each candidate's total over every municipality, by position.
fn candidate_totals(votes_by_municipality: &VotesByMunicipality, candidate_count: usize) -> Vec<u64> {
    (0..candidate_count)
        .map(|position| votes_by_municipality.values().map(|votes| votes[position]).sum())
        .collect()
}

/// The positions sorted most voted first (a tie keeps the table's order).
fn most_voted_first(totals: &[u64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..totals.len()).collect();
    order.sort_by_key(|&position| Reverse(totals[position]));
    order
}

/// The candidates as they go in the file, in `order`, with their totals.
fn ordered_candidates(race_candidates: &[&Candidate], totals: &[u64], order: &[usize]) -> Vec<RaceCandidate> {
    order
        .iter()
        .map(|&position| RaceCandidate {
            candidate_id: race_candidates[position].candidate_id,
            ballot_name: race_candidates[position].ballot_name.clone(),
            party_abbreviation: race_candidates[position].party_abbreviation.clone(),
            valid_votes: totals[position],
        })
        .collect()
}

/// Example rows, also used by `main.rs`'s tests.
#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn candidate(candidate_id: u64, ballot_name: &str) -> Candidate {
        Candidate {
            election_year: 2026,
            round_number: 2,
            election_code: 6257,
            state_abbreviation: "BR".into(),
            electoral_unit_abbreviation: "BR".into(),
            electoral_unit_name: "BRASIL".into(),
            office_code: 1,
            office_name: "PRESIDENTE".into(),
            candidate_id,
            ballot_number: 0,
            candidate_name: ballot_name.into(),
            ballot_name: ballot_name.into(),
            social_name: None,
            party_number: 0,
            party_abbreviation: "P".into(),
            party_name: "P".into(),
            federation_number: None,
            federation_abbreviation: None,
            gender: String::new(),
            education_level: String::new(),
            occupation: String::new(),
            round_result_code: None,
            round_result: None,
            elected: false,
        }
    }

    pub(crate) fn vote(
        state: &str,
        tse_code: u32,
        zone: u16,
        candidate_id: u64,
        valid: u32,
    ) -> VotesByMunicipalityZone {
        VotesByMunicipalityZone {
            round_number: 2,
            office_code: 1,
            state_abbreviation: state.into(),
            tse_municipality_code: tse_code,
            municipality_name: String::new(),
            electoral_zone_number: zone,
            candidate_id,
            ballot_number: 0,
            nominal_votes: valid,
            valid_nominal_votes: valid,
            vote_destination_type: "Válido".into(),
        }
    }

    pub(crate) fn codes(tse_code: u32, ibge_code: u32) -> MunicipalityCodes {
        MunicipalityCodes {
            state_abbreviation: "SP".into(),
            ibge_state_code: 35,
            tse_municipality_code: tse_code,
            tse_municipality_name: String::new(),
            ibge_municipality_code: ibge_code,
            ibge_municipality_name: String::new(),
        }
    }

    #[test]
    fn adds_zones_maps_to_ibge_and_sorts_by_votes() {
        let candidates = [candidate(10, "ANA"), candidate(20, "BIA")];
        let municipality_codes = [codes(71072, 3550308), codes(1007, 1200138)];
        let votes = vec![
            // Two zones of São Paulo.
            vote("SP", 71072, 1, 10, 100),
            vote("SP", 71072, 2, 10, 50),
            vote("SP", 71072, 1, 20, 400),
            vote("AC", 1007, 9, 10, 7),
            // Abroad: left out.
            vote("ZZ", 99999, 1, 10, 1000),
        ];
        let results = race_results(
            Race {
                office_code: 1,
                round_number: 2,
            },
            &candidates,
            &municipality_codes,
            std::iter::once(Ok(votes)),
        )
        .unwrap();

        // BIA has more votes (400 vs 157), so she comes first.
        assert_eq!(results.candidates[0].ballot_name, "BIA");
        assert_eq!(results.candidates[1].valid_votes, 157);
        assert_eq!(results.votes_by_municipality[&3550308], vec![400, 150]);
        assert_eq!(results.votes_by_municipality[&1200138], vec![0, 7]);
        assert_eq!(results.votes_by_municipality.len(), 2);
    }

    #[test]
    fn a_vote_for_someone_outside_the_race_is_an_error() {
        let error = race_results(
            Race {
                office_code: 1,
                round_number: 2,
            },
            &[candidate(10, "ANA")],
            &[codes(71072, 3550308)],
            std::iter::once(Ok(vec![vote("SP", 71072, 1, 99, 5)])),
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains("not a candidate"), "{error:#}");
    }
}
