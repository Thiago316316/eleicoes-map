//! The samples: which races each fetch asks about, how far back, and the folder.
//!
//! # What this file does, function by function
//!
//! 1. [`sample_named`]: the sample a `--sample <name>` asks for.
//! 2. [`whole_office`]: the round-1 sample of one office (every candidate of it, step 14).
//!
//! # Two kinds of samples
//!
//! - **Round 2** (steps 10–11): the races with a 2nd round, a few candidates, to fix the tables on.
//! - **Round 1, one per office** (step 14): everyone runs in the 1st round, so these hold every
//!   candidate of the office. Fetched office by office (governor and senator first, decided
//!   2026-12-02): the first big run measures Meta's real hourly limit before the deputies.
//!   They ask the round-2 accounts again; the tables keep each post once.

use anyhow::{Context, Result};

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
    /// Posts are fetched newest first until one older than this day (`yyyy-mm-dd`).
    pub posts_since: &'static str,
}

/// The president's 2nd round, like the ads sample.
pub const PRESIDENT_ROUND_2: Sample = Sample {
    name: "president_2026_round_2",
    office_code: 1,
    round_number: 2,
    posts_since: POSTS_SINCE,
};

/// Step 11g: the six governor races with a 2nd round (AC, AM, DF, ES, RN, TO), 12 candidates.
pub const GOVERNOR_ROUND_2: Sample = Sample {
    name: "governor_2026_round_2",
    office_code: 3,
    round_number: 2,
    posts_since: POSTS_SINCE,
};

/// Every sample `fetch-sample --sample <name>` knows: the round-2 ones, then one per office.
const SAMPLES: &[&Sample] = &[
    &PRESIDENT_ROUND_2,
    &GOVERNOR_ROUND_2,
    &whole_office("president_2026_round_1", 1),
    &whole_office("governor_2026_round_1", 3),
    &whole_office("senator_2026_round_1", 5),
    &whole_office("federal_deputy_2026_round_1", 6),
    &whole_office("state_deputy_2026_round_1", 7),
    &whole_office("district_deputy_2026_round_1", 8),
];

/// Every candidate of one office (round 1, where everyone runs), posts since [`POSTS_SINCE`].
const fn whole_office(name: &'static str, office_code: u8) -> Sample {
    Sample {
        name,
        office_code,
        round_number: 1,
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
