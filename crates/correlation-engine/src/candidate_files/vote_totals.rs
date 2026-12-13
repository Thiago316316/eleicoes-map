//! The valid votes, added up the ways the candidate files need: per candidate and round (in total and
//! per IBGE municipality), and per office and round (per electoral unit and per municipality).
//!
//! # What this file does, function by function
//!
//! 1. [`read_vote_totals`]: the votes table (6.7 million rows, in batches) → the totals.
//!    - [`read_ibge_codes`]: TSE municipality code → IBGE code.
//!    - [`VoteTotals::add`]: one vote row into every total it belongs to.
//!      - [`electoral_unit`]: `BR` for president, else the state.
//! 2. [`VoteTotals::candidate_votes`]: one candidate's votes in a round.
//! 3. [`VoteTotals::office_valid_votes`]: an office's valid votes in a unit (state or `BR`).
//! 4. [`VoteTotals::office_valid_votes_in`]: an office's valid votes in a municipality.
//!
//! Only `valid_nominal_votes` count (votes annulled or for a party only have none). Votes abroad (state
//! `ZZ`) count in the totals (president) but have no municipality on the map.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use anyhow::Result;
use tables::tse::{MunicipalityCodes, VotesByMunicipalityZone};

/// The state of votes cast abroad.
const ABROAD: &str = "ZZ";
/// The president's office code, the only one elected by the whole country.
const PRESIDENT: u8 = 1;

/// One candidate's valid votes in one round.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CandidateVotes {
    pub total: u64,
    pub by_municipality: BTreeMap<u32, u64>,
}

/// Every total, keyed by round.
#[derive(Debug, Default)]
pub struct VoteTotals {
    by_candidate: HashMap<(u64, u8), CandidateVotes>,
    office_by_unit: HashMap<(u8, u8, String), u64>,
    office_by_municipality: HashMap<(u8, u8, u32), u64>,
}

/// Reads the votes of `year`; a missing table stops the run.
pub fn read_vote_totals(root: &Path, year: u16) -> Result<VoteTotals> {
    let ibge_codes = read_ibge_codes(root, year)?;
    let mut totals = VoteTotals::default();
    for batch in tables::read_batches::<VotesByMunicipalityZone>(root, year)? {
        for vote in batch?.iter().filter(|vote| vote.valid_nominal_votes > 0) {
            totals.add(vote, ibge_codes.get(&vote.tse_municipality_code).copied());
        }
    }
    Ok(totals)
}

/// TSE municipality code → IBGE municipality code.
fn read_ibge_codes(root: &Path, year: u16) -> Result<HashMap<u32, u32>> {
    Ok(tables::read_all::<MunicipalityCodes>(root, year)?
        .into_iter()
        .map(|codes| (codes.tse_municipality_code, codes.ibge_municipality_code))
        .collect())
}

/// `BR` for the president; the state for every other office.
fn electoral_unit(office_code: u8, state_abbreviation: &str) -> String {
    if office_code == PRESIDENT {
        "BR".to_owned()
    } else {
        state_abbreviation.to_owned()
    }
}

impl VoteTotals {
    /// Adds the row's valid votes to its candidate and office, in total and in its IBGE municipality
    /// (none abroad, or when the code is unknown).
    pub(super) fn add(&mut self, vote: &VotesByMunicipalityZone, ibge_code: Option<u32>) {
        let votes = u64::from(vote.valid_nominal_votes);
        let (office, round) = (vote.office_code, vote.round_number);
        let candidate = self.by_candidate.entry((vote.candidate_id, round)).or_default();
        candidate.total += votes;
        let unit = electoral_unit(office, &vote.state_abbreviation);
        *self.office_by_unit.entry((office, round, unit)).or_default() += votes;
        if let Some(code) = ibge_code.filter(|_| vote.state_abbreviation != ABROAD) {
            *candidate.by_municipality.entry(code).or_default() += votes;
            *self
                .office_by_municipality
                .entry((office, round, code))
                .or_default() += votes;
        }
    }

    /// The candidate's votes in `round_number`; none when they got no valid vote.
    pub fn candidate_votes(&self, candidate_id: u64, round_number: u8) -> Option<&CandidateVotes> {
        self.by_candidate.get(&(candidate_id, round_number))
    }

    /// The office's valid votes in `unit` (a state, or `BR`) in `round_number`; 0 when none.
    pub fn office_valid_votes(&self, office_code: u8, round_number: u8, unit: &str) -> u64 {
        let key = (office_code, round_number, unit.to_owned());
        self.office_by_unit.get(&key).copied().unwrap_or_default()
    }

    /// The office's valid votes in municipality `code` in `round_number`; 0 when none.
    pub fn office_valid_votes_in(&self, office_code: u8, round_number: u8, code: u32) -> u64 {
        let key = (office_code, round_number, code);
        self.office_by_municipality.get(&key).copied().unwrap_or_default()
    }
}
