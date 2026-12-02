//! Tables built from IBGE files by `ingest-ibge`, under `data/processed/ibge/`.
//! The year in the file name is the year of the IBGE mesh (e.g. 2025).
//!
//! # What this file holds, type by type
//!
//! 1. [`Municipality`]: one municipality of the IBGE mesh (code, name, state, regions, area).
//! 2. [`CensusMunicipality`]: the 2022 census per municipality (step 11e).

use serde::{Deserialize, Serialize};

use crate::Table;

/// One municipality of the IBGE municipal mesh (`BR_Municipios_<year>`): its
/// attributes, without the shape. The shapes go to the map tiles.
///
/// Join with votes through `tse::MunicipalityCodes` (same column, `ibge_municipality_code`).
/// The source `.dbf` columns (`CD_MUN`, `NM_MUN`...) are listed in docs/columns.md.
/// The 2025 mesh also has two "operational areas" that aren't municipalities,
/// the lagoons `4300001` (Lagoa Mirim) and `4300002` (Lagoa dos Patos): no votes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Municipality {
    /// IBGE code, 7 digits (3550308 = São Paulo).
    pub ibge_municipality_code: u32,
    pub municipality_name: String,
    pub state_abbreviation: String,
    /// Immediate geographic region (small groups of municipalities around a city).
    /// `None` only for the two lagoons, which belong to no region.
    pub immediate_region_code: Option<u32>,
    pub immediate_region_name: Option<String>,
    /// Intermediate geographic region (groups of immediate regions). `None` for the lagoons.
    pub intermediate_region_code: Option<u32>,
    pub intermediate_region_name: Option<String>,
    /// IBGE's five major regions ("grandes regiões"): `Norte`, `Nordeste`, `Centro-oeste`, `Sudeste`, `Sul`.
    pub major_region_name: String,
    pub area_square_kilometres: f64,
}

impl Table for Municipality {
    const NAME: &'static str = "ibge/municipalities";
}

/// One municipality in the 2022 census (`ingest-census`, roadmap step 11e), from four IBGE tables
/// (SIDRA numbers in brackets, fetched by the IBGE's tables API). Race is used only as its total.
/// Counts are people; the IBGE writes `-` for zero.
///
/// Join with the map and the votes on `ibge_municipality_code` (through `tse::MunicipalityCodes`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CensusMunicipality {
    /// IBGE code, 7 digits.
    pub ibge_municipality_code: u32,
    /// As the IBGE names it in these tables, without the ` - UF` suffix.
    pub municipality_name: String,
    pub state_abbreviation: String,
    /// Resident population, and by household situation [9923].
    pub population: u64,
    pub urban_population: u64,
    pub rural_population: u64,
    /// People aged 15 or more, by religion [10198]. There's no table by religion for **all ages** per
    /// municipality, so religion is about the 15+. **Preliminary sample results** (IBGE, June 2025):
    /// estimates, less precise in small municipalities.
    pub people_15_or_older: u64,
    pub catholic: u64,
    /// All evangelical churches together (the table doesn't split them per municipality).
    pub evangelical: u64,
    pub spiritist: u64,
    pub umbanda_candomble: u64,
    pub indigenous_traditions: u64,
    pub other_religions: u64,
    pub no_religion: u64,
    /// "Não sabe" and "Sem declaração".
    pub religion_unknown: u64,
    pub religion_undeclared: u64,
    /// Literate share of people aged 15 or more, in % [9543]. `None` where the IBGE gives no value.
    pub literacy_rate_percent: Option<f64>,
    /// Monthly household income per person, mean and median, in reais of 2022 [10295]. `None` where
    /// the IBGE gives no value.
    pub household_income_per_person_mean: Option<f64>,
    pub household_income_per_person_median: Option<f64>,
}

impl Table for CensusMunicipality {
    const NAME: &'static str = "ibge/census_municipalities";
}
