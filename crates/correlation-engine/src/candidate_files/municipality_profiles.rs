//! What the demography card compares votes with, per IBGE municipality: its name, state, major region,
//! registered voters, and 25 variables from the 2022 census and the 2026 electorate profile.
//!
//! # What this file does, function by function
//!
//! 1. [`read_municipality_profiles`]: the three tables → one profile per municipality of the census.
//!    1. [`read_major_regions`]: IBGE code → major region (`Nordeste`), from the mesh table.
//!    2. [`read_electorate_counts`]: IBGE code → its voters, by age group, gender and schooling.
//!       - [`age_group`]: a TSE age band (`21 a 24 anos`) → one of [`AGE_GROUPS`].
//!    3. [`census_variables`]: the census's 10 variables of a municipality.
//!       - [`share`]: a count over a total.
//!    4. [`electorate_variables`]: the electorate's 15 variables of a municipality.
//!
//! # The variables
//!
//! Religions are shares of the people aged 15 or more (the only census table by religion per
//! municipality); `other_religions_share` includes indigenous traditions. The TSE's 22 age bands are
//! merged into 6 groups. The schooling levels are the TSE's 8 (not informed left out). A variable the
//! IBGE didn't publish for a municipality (`literacy`, `income`) is missing there, not 0.

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;
use tables::ibge::{CensusMunicipality, Municipality};
use tables::tse::{ElectorateProfile, MunicipalityCodes};

/// The variable keys, in the order of [`MunicipalityProfile::variables`].
pub const VARIABLES: [&str; 25] = [
    "catholic_share",
    "evangelical_share",
    "spiritist_share",
    "umbanda_candomble_share",
    "other_religions_share",
    "no_religion_share",
    "urban_share",
    "literacy_rate",
    "income_per_person_mean",
    "income_per_person_median",
    "voters_aged_16_17_share",
    "voters_aged_18_24_share",
    "voters_aged_25_34_share",
    "voters_aged_35_44_share",
    "voters_aged_45_59_share",
    "voters_aged_60_or_more_share",
    "women_share",
    "schooling_illiterate_share",
    "schooling_reads_and_writes_share",
    "schooling_elementary_incomplete_share",
    "schooling_elementary_complete_share",
    "schooling_high_school_incomplete_share",
    "schooling_high_school_complete_share",
    "schooling_college_incomplete_share",
    "schooling_college_complete_share",
];
/// The first age of each group, oldest last.
const AGE_GROUPS: [u32; 6] = [16, 18, 25, 35, 45, 60];
/// The census year (`ibge/census_municipalities_2022`).
const CENSUS_YEAR: u16 = 2022;
/// TSE schooling codes 1 to 8 (0 is "not informed").
const SCHOOLING_LEVELS: usize = 8;

/// One municipality's place, weight and variables.
#[derive(Debug, Clone, PartialEq)]
pub struct MunicipalityProfile {
    pub ibge_municipality_code: u32,
    pub municipality_name: String,
    pub state_abbreviation: String,
    pub major_region: String,
    pub voters: u64,
    pub variables: [Option<f64>; 25],
}

/// One municipality's registered voters, in total and by group.
#[derive(Debug, Clone, Default)]
struct ElectorateCounts {
    voters: u64,
    by_age_group: [u64; 6],
    women: u64,
    by_schooling: [u64; SCHOOLING_LEVELS],
}

/// A profile per municipality of the census, by IBGE code; a missing table stops the run.
pub fn read_municipality_profiles(
    root: &Path,
    year: u16,
    mesh_year: u16,
) -> Result<HashMap<u32, MunicipalityProfile>> {
    let regions = read_major_regions(root, mesh_year)?;
    let electorate = read_electorate_counts(root, year)?;
    let census: Vec<CensusMunicipality> = tables::read_all(root, CENSUS_YEAR)?;
    Ok(census
        .iter()
        .map(|municipality| {
            let code = municipality.ibge_municipality_code;
            let counts = electorate.get(&code).cloned().unwrap_or_default();
            let mut variables = [None; 25];
            variables[..10].copy_from_slice(&census_variables(municipality));
            variables[10..].copy_from_slice(&electorate_variables(&counts));
            let profile = MunicipalityProfile {
                ibge_municipality_code: code,
                municipality_name: municipality.municipality_name.clone(),
                state_abbreviation: municipality.state_abbreviation.clone(),
                major_region: regions.get(&code).cloned().unwrap_or_default(),
                voters: counts.voters,
                variables,
            };
            (code, profile)
        })
        .collect())
}

/// IBGE code → major region name.
fn read_major_regions(root: &Path, mesh_year: u16) -> Result<HashMap<u32, String>> {
    Ok(tables::read_all::<Municipality>(root, mesh_year)?
        .into_iter()
        .map(|municipality| {
            (
                municipality.ibge_municipality_code,
                municipality.major_region_name,
            )
        })
        .collect())
}

/// IBGE code → voters, from the electorate profile (per zone, gender, age band and schooling).
fn read_electorate_counts(root: &Path, year: u16) -> Result<HashMap<u32, ElectorateCounts>> {
    let ibge_codes: HashMap<u32, u32> = tables::read_all::<MunicipalityCodes>(root, year)?
        .into_iter()
        .map(|codes| (codes.tse_municipality_code, codes.ibge_municipality_code))
        .collect();
    let mut counts: HashMap<u32, ElectorateCounts> = HashMap::new();
    for batch in tables::read_batches::<ElectorateProfile>(root, year)? {
        for row in batch? {
            let Some(code) = ibge_codes.get(&row.tse_municipality_code) else {
                continue;
            };
            let municipality = counts.entry(*code).or_default();
            municipality.voters += row.voter_count;
            if let Some(group) = age_group(&row.age_band) {
                municipality.by_age_group[group] += row.voter_count;
            }
            if row.gender == "FEMININO" {
                municipality.women += row.voter_count;
            }
            if let Some(level) = usize::try_from(row.schooling_code)
                .ok()
                .filter(|code| (1..=8).contains(code))
            {
                municipality.by_schooling[level - 1] += row.voter_count;
            }
        }
    }
    Ok(counts)
}

/// The group of a TSE age band, by the first number in it; none for `Inválida`.
fn age_group(age_band: &str) -> Option<usize> {
    let first_age: u32 = age_band.split(' ').next()?.parse().ok()?;
    AGE_GROUPS
        .iter()
        .rposition(|group_start| first_age >= *group_start)
}

/// Religion shares (of the 15+), urban share, literacy (0 to 1), mean and median income per person.
fn census_variables(municipality: &CensusMunicipality) -> [Option<f64>; 10] {
    let adults = municipality.people_15_or_older;
    let other = municipality.other_religions + municipality.indigenous_traditions;
    [
        share(municipality.catholic, adults),
        share(municipality.evangelical, adults),
        share(municipality.spiritist, adults),
        share(municipality.umbanda_candomble, adults),
        share(other, adults),
        share(municipality.no_religion, adults),
        share(municipality.urban_population, municipality.population),
        municipality.literacy_rate_percent.map(|percent| percent / 100.0),
        municipality.household_income_per_person_mean,
        municipality.household_income_per_person_median,
    ]
}

/// `part` ÷ `whole`; none when the whole is 0.
#[allow(clippy::cast_precision_loss)] // people and voter counts stay far below 2^52
fn share(part: u64, whole: u64) -> Option<f64> {
    (whole > 0).then(|| part as f64 / whole as f64)
}

/// Shares of the voters: per age group, women, per schooling level.
fn electorate_variables(counts: &ElectorateCounts) -> [Option<f64>; 15] {
    let mut variables = [None; 15];
    for (position, voters) in counts
        .by_age_group
        .iter()
        .chain([&counts.women])
        .chain(&counts.by_schooling)
        .enumerate()
    {
        variables[position] = share(*voters, counts.voters);
    }
    variables
}
