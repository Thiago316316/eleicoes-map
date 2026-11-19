//! One race's votes per IBGE municipality: the data the map colours by.
//!
//! The votes table is per municipality **and electoral zone**, with TSE codes.
//! The map tiles use IBGE codes. So for one race we:
//! 1. pick its candidates (office + round) from the candidates table;
//! 2. turn each vote row's TSE code into the IBGE code (`municipality_codes`);
//! 3. add up the valid votes of every zone of the municipality, per candidate.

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

/// Adds up the votes of `race`. `vote_batches` is the votes table read in
/// batches (`tables::read_batches`), so the 6.7M rows never sit in memory at once.
pub fn race_results(
    race: Race,
    candidates: &[Candidate],
    municipality_codes: &[MunicipalityCodes],
    vote_batches: impl Iterator<Item = Result<Vec<VotesByMunicipalityZone>>>,
) -> Result<RaceResults> {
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

    let mut votes_by_municipality: BTreeMap<u32, Vec<u64>> = BTreeMap::new();
    for batch in vote_batches {
        for vote in batch? {
            if vote.office_code != race.office_code
                || vote.round_number != race.round_number
                || vote.state_abbreviation == "ZZ"
            {
                continue;
            }
            let position = *position_of.get(&vote.candidate_id).with_context(|| {
                format!(
                    "votes for {}, who is not a candidate in this race",
                    vote.candidate_id
                )
            })?;
            let ibge_code = *ibge_code_of.get(&vote.tse_municipality_code).with_context(|| {
                format!("TSE municipality {} has no IBGE code", vote.tse_municipality_code)
            })?;
            votes_by_municipality
                .entry(ibge_code)
                .or_insert_with(|| vec![0; race_candidates.len()])[position] +=
                u64::from(vote.valid_nominal_votes);
        }
    }

    // Each candidate's total, then the positions sorted most voted first.
    let totals: Vec<u64> = (0..race_candidates.len())
        .map(|position| votes_by_municipality.values().map(|votes| votes[position]).sum())
        .collect();
    let mut order: Vec<usize> = (0..race_candidates.len()).collect();
    order.sort_by_key(|&position| std::cmp::Reverse(totals[position]));

    // Put the candidates and every municipality's vote list in that order.
    let candidates = order
        .iter()
        .map(|&position| RaceCandidate {
            candidate_id: race_candidates[position].candidate_id,
            ballot_name: race_candidates[position].ballot_name.clone(),
            party_abbreviation: race_candidates[position].party_abbreviation.clone(),
            valid_votes: totals[position],
        })
        .collect();
    for votes in votes_by_municipality.values_mut() {
        *votes = order.iter().map(|&position| votes[position]).collect();
    }

    Ok(RaceResults {
        office_name: race_candidates[0].office_name.clone(),
        round_number: race.round_number,
        candidates,
        votes_by_municipality,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(candidate_id: u64, ballot_name: &str) -> Candidate {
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

    fn vote(state: &str, tse_code: u32, zone: u16, candidate_id: u64, valid: u32) -> VotesByMunicipalityZone {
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

    fn codes(tse_code: u32, ibge_code: u32) -> MunicipalityCodes {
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
