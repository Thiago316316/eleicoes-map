//! The samples: which races each fetch asks about, the dates, and the folders.
//!
//! # What this file does, function by function
//!
//! 1. [`sample_named`]: the sample a `--sample <name>` asks for.
//! 2. [`Sample::name_search`]: the same races and dates, in the name search's folder; refused for
//!    the deputies.
//! 3. [`whole_office`]: the round-1 sample of one office, every candidate (step 14).
//! 4. [`elected_and_runners_up`]: the round-1 sample of one office, cut (step 14).
//!
//! # Two kinds of samples
//!
//! - **Round 2** (steps 9–11): the races with a 2nd round, a few candidates, to fix the tables on.
//! - **Round 1, one per office** (step 14): everyone runs in the 1st round. President and governor
//!   take every candidate; senator and the deputies only those elected plus the 2 most voted who
//!   weren't, per state (decided 03/12/2026: Instagram allows ~70 calls/hour, so everyone would
//!   take months). They include the round-2 candidates again (their ads are kept once).
//!
//! **Name search only for president, governor and senator** (decided 2026-12-02): a deputy's
//! ballot name is often common (`JOÃO DA SAÚDE`), so searching it brings mostly other people's ads.

use anyhow::{Context, Result};
use tables::race_selection::CandidateSelection;

/// The dates every sample asks for: from the start of the year, so the months before the
/// campaign (2026-08-16) can be compared with it, to a month after the 2nd round (2026-10-25),
/// to catch thank-you and post-election ads.
const DELIVERY_DATE_MIN: &str = "2026-01-01";
const DELIVERY_DATE_MAX: &str = "2026-11-25";

/// One sample to fetch: its folder names, its races, and the dates the ads must have run in.
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    /// Folder under `data/raw/meta/ads/`.
    pub name: &'static str,
    /// The folder of the same races' name search (step 11c); `None` where it isn't done.
    pub name_search_name: Option<&'static str>,
    /// The races: every candidate of this office (`tables::tse::Candidate::office_code`) in this
    /// round, in every state.
    pub office_code: u8,
    pub round_number: u8,
    /// Everyone in the races, or a cut ([`CandidateSelection`]).
    pub selection: CandidateSelection,
    /// Ads delivered on or after this day...
    pub delivery_date_min: &'static str,
    /// ...and on or before this one.
    pub delivery_date_max: &'static str,
}

/// The first sample race: president, 2nd round.
pub const PRESIDENT_ROUND_2: Sample = Sample {
    name: "president_2026_round_2",
    name_search_name: Some("president_2026_round_2_name_search"),
    office_code: 1,
    round_number: 2,
    selection: CandidateSelection::Everyone,
    delivery_date_min: DELIVERY_DATE_MIN,
    delivery_date_max: DELIVERY_DATE_MAX,
};

/// Step 11g: the six governor races with a 2nd round (AC, AM, DF, ES, RN, TO), 12 candidates.
pub const GOVERNOR_ROUND_2: Sample = Sample {
    name: "governor_2026_round_2",
    name_search_name: Some("governor_2026_round_2_name_search"),
    office_code: 3,
    ..PRESIDENT_ROUND_2
};

/// How many of the most voted who weren't elected the cut samples keep, per race.
const RUNNERS_UP: usize = 2;

/// Every sample `--sample <name>` knows: the round-2 ones, then one per office (step 14).
const SAMPLES: &[&Sample] = &[
    &PRESIDENT_ROUND_2,
    &GOVERNOR_ROUND_2,
    &whole_office("president_2026_round_1", "president_2026_round_1_name_search", 1),
    &whole_office("governor_2026_round_1", "governor_2026_round_1_name_search", 3),
    &elected_and_runners_up(
        "senator_2026_round_1_elected_and_runners_up",
        Some("senator_2026_round_1_elected_and_runners_up_name_search"),
        5,
    ),
    &elected_and_runners_up("federal_deputy_2026_round_1_elected_and_runners_up", None, 6),
    &elected_and_runners_up("state_deputy_2026_round_1_elected_and_runners_up", None, 7),
    &elected_and_runners_up("district_deputy_2026_round_1_elected_and_runners_up", None, 8),
];

/// Every candidate of one office (round 1, where everyone runs), with its name search, in the
/// usual dates.
const fn whole_office(name: &'static str, name_search_name: &'static str, office_code: u8) -> Sample {
    Sample {
        name,
        name_search_name: Some(name_search_name),
        office_code,
        round_number: 1,
        selection: CandidateSelection::Everyone,
        delivery_date_min: DELIVERY_DATE_MIN,
        delivery_date_max: DELIVERY_DATE_MAX,
    }
}

/// Those elected in one office (round 1), plus the [`RUNNERS_UP`] most voted who weren't, per state.
const fn elected_and_runners_up(
    name: &'static str,
    name_search_name: Option<&'static str>,
    office_code: u8,
) -> Sample {
    Sample {
        name,
        name_search_name,
        office_code,
        round_number: 1,
        selection: CandidateSelection::ElectedAndRunnersUp(RUNNERS_UP),
        delivery_date_min: DELIVERY_DATE_MIN,
        delivery_date_max: DELIVERY_DATE_MAX,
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

impl Sample {
    /// The same races and dates, saved in the name search's folder (step 11c). A sample without
    /// one (the deputies) stops the run, saying why.
    pub fn name_search(&self) -> Result<Self> {
        let name = self.name_search_name.with_context(|| {
            format!(
                "no name search for {}: only president, governor and senator are searched by name \
                 (a deputy's ballot name is often common, so it finds mostly other people)",
                self.name
            )
        })?;
        Ok(Self { name, ..*self })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The samples are built at compile time; called here, the builders run in a test too.
    #[test]
    fn round_1_samples_take_everyone_or_the_cut() {
        let governors = whole_office("governor_2026_round_1", "governor_name_search", 3);
        assert_eq!(
            governors.selection,
            sample_named("governor_2026_round_1").unwrap().selection
        );
        assert_eq!(governors.name_search().unwrap().name, "governor_name_search");
        let deputies = elected_and_runners_up("deputies", None, 6);
        assert_eq!(
            deputies.selection,
            CandidateSelection::ElectedAndRunnersUp(RUNNERS_UP)
        );
        assert!(deputies.name_search().is_err());
    }
}
