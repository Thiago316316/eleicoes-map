//! `municipio_tse_ibge`: the TSE's official table linking its municipality
//! codes to the IBGE codes (step 7a). The votes use the TSE code (5 digits);
//! IBGE's boundary files use the IBGE code (7 digits). This table joins them.
//!
//! Checked with DuckDB (2026-11-16): 5,571 rows, both codes unique, and every
//! municipality in `votos_munzona_2026` (except `ZZ`, abroad) has a match.
//! Municipalities are created over time (Boa Esperança do Norte, MT, in 2025),
//! so the TSE republishes this file; we save the copy used for each year.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MunicipioTseIbge {
    pub sg_uf: String,
    /// IBGE state code (2 digits: 35 = SP). The first 2 digits of `cd_municipio_ibge`.
    pub cd_uf_ibge: u8,
    /// Written `"01007"` in the CSV; as a number the leading zero goes away (1007),
    /// which matches `cd_municipio` in the votes table.
    pub cd_municipio_tse: u32,
    pub nm_municipio_tse: String,
    /// 7 digits, e.g. 3550308 = São Paulo. The key in IBGE's boundary files.
    pub cd_municipio_ibge: u32,
    /// Usually the same name as the TSE's; 45 differ in spelling or accents.
    pub nm_municipio_ibge: String,
}
