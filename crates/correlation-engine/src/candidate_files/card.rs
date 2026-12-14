//! A candidate's card (who, which office, the result, the votes of each round), the last day of their
//! timeline, and their votes per municipality (`docs/site_data.md` §5).
//!
//! # What this file does, function by function
//!
//! 1. [`card`]: the card, from the candidate's rows (one per round they ran) and the vote totals.
//!    - [`office_key`]: TSE office code → the office key (`president`, `federal_deputy`...).
//!    - [`final_result`]: the last round's result: `elected`, `not_elected`, or none yet.
//!    - [`round_card`]: one round's votes and share of the office's valid votes.
//!      - [`is_voted_office`]: vices and senators' substitutes aren't voted on directly.
//!      - [`rounded_share`]: a share with 4 decimals.
//! 2. [`timeline_end`]: the day before the candidate's last round.
//! 3. [`votes_by_municipality`]: per round, per municipality: `[candidate's votes, office's valid votes]`.
//!    - [`is_voted_office`]: see above.

use std::collections::BTreeMap;

use serde::Serialize;
use tables::tse::Candidate;

use super::vote_totals::VoteTotals;

/// The last day of a round 1 candidate's timeline: the day before the vote (2026-10-04).
const ROUND_1_EVE: &str = "2026-10-03";
/// The same for a round 2 candidate (vote on 2026-10-25).
const ROUND_2_EVE: &str = "2026-10-24";

/// The card of `docs/site_data.md` §5.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Card {
    pub ballot_name: String,
    pub office: &'static str,
    pub state_abbreviation: String,
    pub party_abbreviation: String,
    pub result: Option<&'static str>,
    pub rounds: Vec<RoundCard>,
}

/// One round on the card.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoundCard {
    pub round_number: u8,
    pub votes: u64,
    pub valid_votes_share: f64,
}

/// The card of a candidate; `rounds_run` holds their rows, round 1 first (never empty).
pub fn card(rounds_run: &[Candidate], vote_totals: &VoteTotals) -> Card {
    let last = &rounds_run[rounds_run.len() - 1];
    Card {
        ballot_name: last.ballot_name.clone(),
        office: office_key(last.office_code),
        state_abbreviation: last.electoral_unit_abbreviation.clone(),
        party_abbreviation: last.party_abbreviation.clone(),
        result: final_result(last),
        rounds: rounds_run
            .iter()
            .filter_map(|row| round_card(row, vote_totals))
            .collect(),
    }
}

/// The office key of a TSE office code; `other` for a code the TSE may add.
pub(crate) const fn office_key(office_code: u8) -> &'static str {
    match office_code {
        1 => "president",
        2 => "vice_president",
        3 => "governor",
        4 => "vice_governor",
        5 => "senator",
        6 => "federal_deputy",
        7 => "state_deputy",
        8 => "district_deputy",
        9 => "first_senate_substitute",
        10 => "second_senate_substitute",
        _ => "other",
    }
}

/// `elected` (TSE results 1, 2, 3), `not_elected` (any other), or none (no result: vices, Amapá's deputies).
pub(crate) fn final_result(last_round: &Candidate) -> Option<&'static str> {
    last_round.round_result_code?;
    Some(if last_round.elected {
        "elected"
    } else {
        "not_elected"
    })
}

/// The round's votes and share, for a voted office; a candidate without votes has 0.
fn round_card(row: &Candidate, vote_totals: &VoteTotals) -> Option<RoundCard> {
    if !is_voted_office(row.office_code) {
        return None;
    }
    let votes = vote_totals
        .candidate_votes(row.candidate_id, row.round_number)
        .map_or(0, |votes| votes.total);
    let valid = vote_totals.office_valid_votes(
        row.office_code,
        row.round_number,
        &row.electoral_unit_abbreviation,
    );
    Some(RoundCard {
        round_number: row.round_number,
        votes,
        valid_votes_share: rounded_share(votes, valid),
    })
}

/// President, governor, senator and the three deputies: the offices with votes of their own.
pub(crate) const fn is_voted_office(office_code: u8) -> bool {
    matches!(office_code, 1 | 3 | 5..=8)
}

/// `part` ÷ `whole` with 4 decimals; 0 when the whole is 0.
#[allow(clippy::cast_precision_loss)] // vote counts stay far below 2^52
pub(super) fn rounded_share(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        return 0.0;
    }
    (part as f64 / whole as f64 * 10_000.0).round() / 10_000.0
}

/// The day before the candidate's last round.
pub fn timeline_end(rounds_run: &[Candidate]) -> &'static str {
    if rounds_run.iter().any(|row| row.round_number == 2) {
        ROUND_2_EVE
    } else {
        ROUND_1_EVE
    }
}

/// Round number → IBGE code → `[candidate's votes, office's valid votes there]`; municipalities without
/// votes for the candidate are left out, and so are rounds of offices without votes.
pub fn votes_by_municipality(
    rounds_run: &[Candidate],
    vote_totals: &VoteTotals,
) -> BTreeMap<String, BTreeMap<String, [u64; 2]>> {
    let mut by_round = BTreeMap::new();
    for row in rounds_run.iter().filter(|row| is_voted_office(row.office_code)) {
        let Some(votes) = vote_totals.candidate_votes(row.candidate_id, row.round_number) else {
            continue;
        };
        let municipalities = votes
            .by_municipality
            .iter()
            .map(|(code, candidate_votes)| {
                let valid = vote_totals.office_valid_votes_in(row.office_code, row.round_number, *code);
                (code.to_string(), [*candidate_votes, valid])
            })
            .collect();
        by_round.insert(row.round_number.to_string(), municipalities);
    }
    by_round
}
