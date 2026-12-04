//! The samples: which races each fetch asks about, how far back, and the folder.
//!
//! # What this file does, function by function
//!
//! 1. [`sample_named`]: the sample a `--sample <name>` asks for.
//! 2. [`whole_office`]: the round-1 sample of one office, every candidate (step 14).
//! 3. [`elected_and_runners_up`]: the round-1 sample of one office, cut (step 14).
//!
//! # Two kinds of samples
//!
//! - **Round 2** (steps 10–11): the races with a 2nd round, a few candidates, to fix the tables on.
//! - **Round 1, one per office** (step 14): everyone runs in the 1st round. President and governor
//!   take every candidate; senator and the deputies only those elected plus the 2 most voted who
//!   weren't, per state (decided 03/12/2026: Business Discovery allows ~70 calls/hour, so
//!   everyone would take months). Fetched office by office, governor and senator first. They ask
//!   the round-2 accounts again; the tables keep each post once.

use anyhow::{Context, Result};
use tables::race_selection::CandidateSelection;

/// Posts back to the start of the year, so the campaign (from 2026-08-16) can be compared with
/// the months before it.
const POSTS_SINCE: &str = "2026-01-01";

/// One sample to fetch: its folder name, its races, and how far back to go.
pub struct Sample {
    pub name: &'static str,
    /// The races: every candidate of this office (`tables::tse::Candidate::office_code`) in this
    /// round, in every state.
    pub office_code: u8,
    pub round_number: u8,
    /// Everyone in the races, or a cut ([`CandidateSelection`]).
    pub selection: CandidateSelection,
    /// Posts are fetched newest first until one older than this day (`yyyy-mm-dd`).
    pub posts_since: &'static str,
}

/// The president's 2nd round, like the ads sample.
pub const PRESIDENT_ROUND_2: Sample = Sample {
    name: "president_2026_round_2",
    office_code: 1,
    round_number: 2,
    selection: CandidateSelection::Everyone,
    posts_since: POSTS_SINCE,
};

/// Step 11g: the six governor races with a 2nd round (AC, AM, DF, ES, RN, TO), 12 candidates.
pub const GOVERNOR_ROUND_2: Sample = Sample {
    name: "governor_2026_round_2",
    office_code: 3,
    round_number: 2,
    selection: CandidateSelection::Everyone,
    posts_since: POSTS_SINCE,
};

/// Every sample `fetch-sample --sample <name>` knows: the round-2 ones, then one per office.
const SAMPLES: &[&Sample] = &[
    &PRESIDENT_ROUND_2,
    &GOVERNOR_ROUND_2,
    &whole_office("president_2026_round_1", 1),
    &whole_office("governor_2026_round_1", 3),
    &elected_and_runners_up("senator_2026_round_1_elected_and_runners_up", 5),
    &elected_and_runners_up("federal_deputy_2026_round_1_elected_and_runners_up", 6),
    &elected_and_runners_up("state_deputy_2026_round_1_elected_and_runners_up", 7),
    &elected_and_runners_up("district_deputy_2026_round_1_elected_and_runners_up", 8),
];

/// How many of the most voted who weren't elected the cut samples keep, per race.
const RUNNERS_UP: usize = 2;

/// Every candidate of one office (round 1, where everyone runs), posts since [`POSTS_SINCE`].
const fn whole_office(name: &'static str, office_code: u8) -> Sample {
    Sample {
        name,
        office_code,
        round_number: 1,
        selection: CandidateSelection::Everyone,
        posts_since: POSTS_SINCE,
    }
}

/// Those elected in one office (round 1), plus the [`RUNNERS_UP`] most voted who weren't, per state.
const fn elected_and_runners_up(name: &'static str, office_code: u8) -> Sample {
    Sample {
        name,
        office_code,
        round_number: 1,
        selection: CandidateSelection::ElectedAndRunnersUp(RUNNERS_UP),
        posts_since: POSTS_SINCE,
    }
}

/// The sample with that folder name; an unknown name stops the run, listing the known ones.
pub fn sample_named(name: &str) -> Result<&'static Sample> {
    SAMPLES
        .iter()
        .copied()
        .find(|sample| sample.name == name)
        .with_context(|| {
            let known: Vec<&str> = SAMPLES.iter().map(|sample| sample.name).collect();
            format!("no sample {name:?}; the samples are {}", known.join(", "))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The samples are built at compile time; called here, the builders run in a test too.
    #[test]
    fn round_1_samples_take_everyone_or_the_cut() {
        let governors = whole_office("governor_2026_round_1", 3);
        assert_eq!(
            governors.selection,
            sample_named("governor_2026_round_1").unwrap().selection
        );
        let senators = elected_and_runners_up("senator", 5);
        assert_eq!(senators.selection, CandidateSelection::ElectedAndRunnersUp(2));
        assert_eq!((senators.round_number, senators.posts_since), (1, POSTS_SINCE));
    }
}
