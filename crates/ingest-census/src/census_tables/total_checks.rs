//! The checks that stop the run when the census answers don't add up.
//!
//! # What this file does, function by function
//!
//! 1. [`check_urban_plus_rural_is_population`]: the two parts add up exactly.
//! 2. [`check_religions_add_up_to_people_15_or_older`]: the parts add up, give or take rounding.
//!    - [`sum_of_religions`]: every religion group added.
//! 3. [`check_every_answer_has_every_municipality`]: no answer has extra municipalities.

use anyhow::{Result, ensure};
use tables::ibge::CensusMunicipality;

use super::CensusColumns;

/// Religion comes from a sample: each estimate is rounded on its own, so the religions may add up to
/// a few people more or less than the total (2022: at most 3, in 1 of 5,570 municipalities).
pub(super) const MOST_ROUNDING_GAP: u64 = 5;

/// Urban and rural are counted in full (not a sample), so they add up to the population exactly.
pub(super) fn check_urban_plus_rural_is_population(row: &CensusMunicipality) -> Result<()> {
    ensure!(
        row.urban_population + row.rural_population == row.population,
        "{}: urban + rural != population",
        row.ibge_municipality_code
    );
    Ok(())
}

/// The religions add up to the people aged 15+, give or take [`MOST_ROUNDING_GAP`].
pub(super) fn check_religions_add_up_to_people_15_or_older(row: &CensusMunicipality) -> Result<()> {
    let religions = sum_of_religions(row);
    ensure!(
        religions.abs_diff(row.people_15_or_older) <= MOST_ROUNDING_GAP,
        "{}: the religions add up to {religions}, the total is {} (more than rounding)",
        row.ibge_municipality_code,
        row.people_15_or_older
    );
    Ok(())
}

/// Every religion group of the row, added.
fn sum_of_religions(row: &CensusMunicipality) -> u64 {
    row.catholic
        + row.evangelical
        + row.spiritist
        + row.umbanda_candomble
        + row.indigenous_traditions
        + row.other_religions
        + row.no_religion
        + row.religion_unknown
        + row.religion_undeclared
}

/// The population answer sets the list of municipalities; the other answers must have as many.
/// (A missing one would already have stopped [`super::build_row`]; this catches extra ones.)
pub(super) fn check_every_answer_has_every_municipality(columns: &CensusColumns) -> Result<()> {
    let expected = columns.population.len();
    for (column, what) in [
        (&columns.people_15_or_older, "religion"),
        (&columns.literacy, "literacy"),
        (&columns.income_mean, "income"),
    ] {
        ensure!(
            column.len() == expected,
            "{what} has {} municipalities, population {expected}",
            column.len()
        );
    }
    Ok(())
}
