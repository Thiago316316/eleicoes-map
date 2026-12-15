//! A candidate's demography card (`docs/site_data.md` §5): where their votes came from, said as
//! *places*, never *people*.
//!
//! # What this file does, function by function
//!
//! 1. [`demography`]: the card, from the candidate's last round with votes; none for offices without
//!    votes of their own.
//!    1. [`votes_by_major_region`]: votes summed per IBGE major region.
//!    2. [`top_municipalities`]: the 10 municipalities with most votes, their name, and the share there.
//!    3. [`census_relations`]: per variable, the voter-weighted correlation between the candidate's
//!       share and the variable, over every municipality of the race.
//!       - [`race_municipalities`]: the race's municipalities (the state, or Brazil for president).
//!       - [`race_shares`]: the candidate's share in each of them.
//!       - [`variable_points`]: (share, variable, voters) where both are known.
//!       - [`weighted_correlation`]: Pearson's correlation with weights.
//!       - [`rounded`]: 3 decimals.
//!
//! # The correlation
//!
//! Over every municipality of the race, a municipality without votes for the candidate counting as 0%,
//! each weighted by its registered voters, so small towns don't decide it. A variable missing in a
//! municipality leaves that municipality out of that variable only. No correlation when the race has
//! fewer than [`MINIMUM_MUNICIPALITIES`] (decided 2026-12-10: DF, RR, AP and AC are left out), or when
//! the share or the variable doesn't vary.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use tables::tse::Candidate;

use super::card::{self, rounded_share};
use super::municipality_profiles::{MunicipalityProfile, VARIABLES};
use super::vote_totals::{CandidateVotes, VoteTotals};

/// Below this many municipalities in the race, no correlation is shown.
const MINIMUM_MUNICIPALITIES: usize = 30;
/// How many municipalities `top_municipalities` lists.
const TOP_MUNICIPALITIES: usize = 10;

/// The demography card.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Demography {
    pub votes_by_major_region: BTreeMap<String, u64>,
    pub top_municipalities: Vec<TopMunicipality>,
    pub census_relations: Vec<CensusRelation>,
}

/// One of the municipalities with most votes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TopMunicipality {
    pub ibge_municipality_code: u32,
    /// From the census table; `None` for a municipality not in it (Boa Esperança do Norte, newer).
    pub municipality_name: Option<String>,
    pub state_abbreviation: Option<String>,
    pub votes: u64,
    pub share: f64,
}

/// One variable's correlation with the candidate's share, over `municipalities` municipalities.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CensusRelation {
    pub variable: &'static str,
    pub correlation: f64,
    pub municipalities: usize,
}

/// The card from the last voted round the candidate has votes in; none when they have none.
pub fn demography(
    rounds_run: &[Candidate],
    vote_totals: &VoteTotals,
    profiles: &HashMap<u32, MunicipalityProfile>,
) -> Option<Demography> {
    let (row, votes) = rounds_run.iter().rev().find_map(|row| {
        let votes = vote_totals.candidate_votes(row.candidate_id, row.round_number)?;
        card::is_voted_office(row.office_code).then_some((row, votes))
    })?;
    Some(Demography {
        votes_by_major_region: votes_by_major_region(votes, profiles),
        top_municipalities: top_municipalities((row, votes), vote_totals, profiles),
        census_relations: census_relations(row, votes, vote_totals, profiles),
    })
}

/// Major region → the candidate's votes there (municipalities not in the census are left out).
fn votes_by_major_region(
    votes: &CandidateVotes,
    profiles: &HashMap<u32, MunicipalityProfile>,
) -> BTreeMap<String, u64> {
    let mut by_region = BTreeMap::new();
    for (code, municipality_votes) in &votes.by_municipality {
        if let Some(profile) = profiles.get(code) {
            *by_region.entry(profile.major_region.clone()).or_default() += municipality_votes;
        }
    }
    by_region
}

/// The municipalities with most votes (ties: lower code first), with their name and votes ÷ valid votes there.
fn top_municipalities(
    (row, votes): (&Candidate, &CandidateVotes),
    vote_totals: &VoteTotals,
    profiles: &HashMap<u32, MunicipalityProfile>,
) -> Vec<TopMunicipality> {
    let mut ranked: Vec<(&u32, &u64)> = votes.by_municipality.iter().collect();
    ranked.sort_by_key(|(code, municipality_votes)| (Reverse(**municipality_votes), **code));
    ranked
        .into_iter()
        .take(TOP_MUNICIPALITIES)
        .map(|(code, municipality_votes)| {
            let valid = vote_totals.office_valid_votes_in(row.office_code, row.round_number, *code);
            let profile = profiles.get(code);
            TopMunicipality {
                ibge_municipality_code: *code,
                municipality_name: profile.map(|found| found.municipality_name.clone()),
                state_abbreviation: profile.map(|found| found.state_abbreviation.clone()),
                votes: *municipality_votes,
                share: rounded_share(*municipality_votes, valid),
            }
        })
        .collect()
}

/// Each variable's correlation with the candidate's share; empty for a race under the minimum.
fn census_relations(
    row: &Candidate,
    votes: &CandidateVotes,
    vote_totals: &VoteTotals,
    profiles: &HashMap<u32, MunicipalityProfile>,
) -> Vec<CensusRelation> {
    let race = race_municipalities(row, profiles);
    if race.len() < MINIMUM_MUNICIPALITIES {
        return Vec::new();
    }
    let shares = race_shares(row, votes, vote_totals, &race);
    VARIABLES
        .iter()
        .enumerate()
        .filter_map(|(position, variable)| {
            let points = variable_points(&race, &shares, position);
            let correlation = weighted_correlation(&points)?;
            Some(CensusRelation {
                variable,
                correlation: rounded(correlation),
                municipalities: points.len(),
            })
        })
        .collect()
}

/// The candidate's votes ÷ the office's valid votes in each race municipality (0 without votes for
/// them); none where the office had no valid vote.
#[allow(clippy::cast_precision_loss)] // vote counts stay far below 2^52
fn race_shares(
    row: &Candidate,
    votes: &CandidateVotes,
    vote_totals: &VoteTotals,
    race: &[&MunicipalityProfile],
) -> Vec<Option<f64>> {
    race.iter()
        .map(|profile| {
            let code = profile.ibge_municipality_code;
            let valid = vote_totals.office_valid_votes_in(row.office_code, row.round_number, code);
            let candidate = votes.by_municipality.get(&code).copied().unwrap_or_default();
            (valid > 0).then(|| candidate as f64 / valid as f64)
        })
        .collect()
}

/// (share, variable at `position`, voters) of each race municipality where both are known.
#[allow(clippy::cast_precision_loss)] // voter counts stay far below 2^52
fn variable_points(
    race: &[&MunicipalityProfile],
    shares: &[Option<f64>],
    position: usize,
) -> Vec<(f64, f64, f64)> {
    race.iter()
        .zip(shares)
        .filter_map(|(profile, share)| Some(((*share)?, profile.variables[position]?, profile.voters as f64)))
        .collect()
}

/// The municipalities of the candidate's race: every one for president, else those of their state.
fn race_municipalities<'profiles>(
    row: &Candidate,
    profiles: &'profiles HashMap<u32, MunicipalityProfile>,
) -> Vec<&'profiles MunicipalityProfile> {
    let unit = row.electoral_unit_abbreviation.as_str();
    let mut race: Vec<&MunicipalityProfile> = profiles
        .values()
        .filter(|profile| unit == "BR" || profile.state_abbreviation == unit)
        .collect();
    race.sort_by_key(|profile| profile.ibge_municipality_code);
    race
}

/// Pearson's correlation of (x, y) points weighted by w; none without weight or without variation.
fn weighted_correlation(points: &[(f64, f64, f64)]) -> Option<f64> {
    let total_weight: f64 = points.iter().map(|(_, _, weight)| weight).sum();
    if total_weight <= 0.0 {
        return None;
    }
    let mean_x = points
        .iter()
        .map(|(x_value, _, weight)| x_value * weight)
        .sum::<f64>()
        / total_weight;
    let mean_y = points
        .iter()
        .map(|(_, y_value, weight)| y_value * weight)
        .sum::<f64>()
        / total_weight;
    let (mut covariance, mut variance_x, mut variance_y) = (0.0, 0.0, 0.0);
    for (x_value, y_value, weight) in points {
        let (deviation_x, deviation_y) = (x_value - mean_x, y_value - mean_y);
        covariance += weight * deviation_x * deviation_y;
        variance_x += weight * deviation_x * deviation_x;
        variance_y += weight * deviation_y * deviation_y;
    }
    let spread = (variance_x * variance_y).sqrt();
    (spread > 0.0 && spread.is_finite()).then(|| covariance / spread)
}

/// `value` with 3 decimals.
fn rounded(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}
