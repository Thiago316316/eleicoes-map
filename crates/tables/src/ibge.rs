//! Tables built from IBGE files by `ingest-ibge`, under `data/processed/ibge/`.
//! The year in the file name is the year of the IBGE mesh (e.g. 2025).

use serde::{Deserialize, Serialize};

use crate::Table;

/// One municipality of the IBGE municipal mesh (`BR_Municipios_<year>`): its
/// attributes, without the shape. The shapes go to the map tiles.
///
/// Join with votes through `tse::MunicipioTseIbge` (`cd_mun` = `cd_municipio_ibge`).
/// The 2025 mesh also has two "operational areas" that aren't municipalities,
/// the lagoons `4300001` (Lagoa Mirim) and `4300002` (Lagoa dos Patos): no votes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Municipio {
    /// IBGE code, 7 digits (3550308 = São Paulo).
    pub cd_mun: u32,
    pub nm_mun: String,
    pub sg_uf: String,
    /// Immediate geographic region (small groups of municipalities around a city).
    /// `None` only for the two lagoons, which belong to no region.
    pub cd_rgi: Option<u32>,
    pub nm_rgi: Option<String>,
    /// Intermediate geographic region (groups of immediate regions). `None` for the lagoons.
    pub cd_rgint: Option<u32>,
    pub nm_rgint: Option<String>,
    /// `Norte`, `Nordeste`, `Centro-oeste`, `Sudeste`, `Sul`.
    pub nm_regiao: String,
    pub area_km2: f64,
}

impl Table for Municipio {
    const NAME: &'static str = "ibge/municipios";
}
