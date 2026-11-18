//! Tables built from IBGE files by `ingest-ibge`, under `data/processed/ibge/`.
//! The year in the file name is the year of the IBGE mesh (e.g. 2025).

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
