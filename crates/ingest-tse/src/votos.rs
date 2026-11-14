//! `votacao_candidato_munzona_<year>`: votes per candidate, **municipality and
//! electoral zone**, per round. 6.7 million rows for 2026 (3.2 GB of CSV), so
//! it is streamed row by row into Parquet, never held in memory.
//!
//! Checked with DuckDB (2026-11-14): (round, candidate, municipality, zone) is
//! unique; no negative or non-numeric vote counts.

use serde::{Deserialize, Serialize};

/// One row: how many votes one candidate got in one zone of one municipality.
/// Names, party details, etc. are left out: join with `candidatos` on `sq_candidato`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VotoMunZona {
    pub nr_turno: u8,
    pub cd_cargo: u8,
    /// State, or `ZZ` for votes cast **abroad** (cities like Caracas or Geneva),
    /// which can't go on the Brazil map.
    pub sg_uf: String,
    /// TSE municipality code (5 digits). Not the IBGE code: step 7 builds the lookup.
    pub cd_municipio: u32,
    pub nm_municipio: String,
    pub nr_zona: u16,
    pub sq_candidato: u64,
    pub nr_candidato: u32,
    /// All nominal votes, including annulled ones.
    pub qt_votos_nominais: u32,
    /// Only the votes that count. 0 when the votes were annulled.
    pub qt_votos_nominais_validos: u32,
    /// `Válido`, `Anulado`, `Anulado sub judice` (pending in court) or `Válido (legenda)`.
    pub nm_tipo_destinacao_votos: String,
}
