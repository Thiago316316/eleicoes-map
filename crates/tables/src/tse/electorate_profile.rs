//! `perfil_eleitorado_<year>`: the registered voters per municipality and electoral zone, by
//! gender, age band and schooling (roadmap step 11d). The roll closed for the election; the
//! 2026 file was generated on 2026-07-14.
//!
//! # What this file holds, type by type
//!
//! 1. [`ElectorateProfile`]: the voters of one municipality, zone, gender, age band and
//!    schooling.
//!
//! The TSE's file has one row per combination of many characteristics (also marital status,
//! race, gender identity, quilombola, sign-language interpreter). Those are **not read**
//! (deployment rule: race and marital status never reach `data/processed/`, even as totals),
//! and the rows that differ only in them are summed: one row here is one combination of
//! municipality, zone, gender, age band and schooling.

use serde::{Deserialize, Serialize};

/// One group of voters. Join with `votes` on (`tse_municipality_code`, `electoral_zone_number`),
/// or sum per municipality for the map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElectorateProfile {
    /// State, or `ZZ` for voters registered **abroad**.
    pub state_abbreviation: String,
    /// TSE municipality code (5 digits). Not the IBGE code: see `MunicipalityCodes`.
    pub tse_municipality_code: u32,
    pub municipality_name: String,
    pub electoral_zone_number: u16,
    /// The TSE's code (`CD_GENERO`) and text (`MASCULINO`, `FEMININO`, `NÃO INFORMADO`).
    pub gender_code: i32,
    pub gender: String,
    /// The TSE's code, which sorts the bands: `3034` is `30 a 34 anos`, `2000` is `20 anos`.
    pub age_band_code: i32,
    pub age_band: String,
    /// The TSE's code (1 `ANALFABETO` .. 8 `SUPERIOR COMPLETO`; 0 `NÃO INFORMADO`), which sorts the levels.
    pub schooling_code: i32,
    pub schooling: String,
    /// Registered voters in this group (`QT_ELEITORES`, summed).
    pub voter_count: u64,
}
