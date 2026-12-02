//! `municipio_tse_ibge`: the TSE's official table linking its municipality
//! codes to the IBGE codes (step 7a). The votes use the TSE code (5 digits);
//! IBGE's boundary files use the IBGE code (7 digits). This table joins them.
//!
//! # What this file holds, type by type
//!
//! 1. [`MunicipalityCodes`]: one municipality's TSE code, IBGE code and name.
//!
//! Checked with DuckDB (2026-11-16): 5,571 rows, both codes unique, and every
//! municipality in the votes table (except `ZZ`, abroad) has a match.
//! Municipalities are created over time (Boa Esperança do Norte, MT, in 2025),
//! so the TSE republishes this file; we save the copy used for each year.

use serde::{Deserialize, Serialize};

use super::TseCsvColumns;

/// One municipality with both codes. TSE columns: [`TseCsvColumns::COLUMNS`] below.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MunicipalityCodes {
    pub state_abbreviation: String,
    /// IBGE state code (2 digits: 35 = SP). The first 2 digits of `ibge_municipality_code`.
    pub ibge_state_code: u8,
    /// Written `"01007"` in the CSV; as a number the leading zero goes away (1007),
    /// which matches `tse_municipality_code` in the votes table.
    pub tse_municipality_code: u32,
    pub tse_municipality_name: String,
    /// 7 digits, e.g. 3550308 = São Paulo. The key in IBGE's boundary files.
    pub ibge_municipality_code: u32,
    /// Usually the same name as the TSE's; 45 differ in spelling or accents.
    pub ibge_municipality_name: String,
}

impl TseCsvColumns for MunicipalityCodes {
    const COLUMNS: &'static [(&'static str, &'static str)] = &[
        ("SG_UF", "state_abbreviation"),
        ("CD_UF_IBGE", "ibge_state_code"),
        ("CD_MUNICIPIO_TSE", "tse_municipality_code"),
        ("NM_MUNICIPIO_TSE", "tse_municipality_name"),
        ("CD_MUNICIPIO_IBGE", "ibge_municipality_code"),
        ("NM_MUNICIPIO_IBGE", "ibge_municipality_name"),
    ];
}
