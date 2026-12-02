//! `votacao_candidato_munzona_<year>`: votes per candidate, **municipality and
//! electoral zone**, per round. 6.7 million rows for 2026 (3.2 GB of CSV), so
//! it is streamed row by row into Parquet, never held in memory.
//!
//! # What this file holds, type by type
//!
//! 1. [`VotesByMunicipalityZone`]: the votes of one candidate in one municipality and zone,
//!    in one round, and its CSV columns.
//!
//! Checked with DuckDB (2026-11-14): (round, candidate, municipality, zone) is
//! unique; no negative or non-numeric vote counts.

use serde::{Deserialize, Serialize};

use super::TseCsvColumns;

/// One row: how many votes one candidate got in one zone of one municipality.
/// Names, party details, etc. are left out: join with `candidates` on `candidate_id`.
/// TSE columns: [`TseCsvColumns::COLUMNS`] below.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VotesByMunicipalityZone {
    pub round_number: u8,
    pub office_code: u8,
    /// State, or `ZZ` for votes cast **abroad** (cities like Caracas or Geneva),
    /// which can't go on the Brazil map.
    pub state_abbreviation: String,
    /// TSE municipality code (5 digits). Not the IBGE code: see `MunicipalityCodes`.
    pub tse_municipality_code: u32,
    pub municipality_name: String,
    pub electoral_zone_number: u16,
    pub candidate_id: u64,
    pub ballot_number: u32,
    /// All nominal votes, including annulled ones.
    pub nominal_votes: u32,
    /// Only the votes that count. 0 when the votes were annulled.
    pub valid_nominal_votes: u32,
    /// `Válido`, `Anulado`, `Anulado sub judice` (pending in court) or `Válido (legenda)`.
    pub vote_destination_type: String,
}

impl TseCsvColumns for VotesByMunicipalityZone {
    const COLUMNS: &'static [(&'static str, &'static str)] = &[
        ("NR_TURNO", "round_number"),
        ("CD_CARGO", "office_code"),
        ("SG_UF", "state_abbreviation"),
        ("CD_MUNICIPIO", "tse_municipality_code"),
        ("NM_MUNICIPIO", "municipality_name"),
        ("NR_ZONA", "electoral_zone_number"),
        ("SQ_CANDIDATO", "candidate_id"),
        ("NR_CANDIDATO", "ballot_number"),
        ("QT_VOTOS_NOMINAIS", "nominal_votes"),
        ("QT_VOTOS_NOMINAIS_VALIDOS", "valid_nominal_votes"),
        ("NM_TIPO_DESTINACAO_VOTOS", "vote_destination_type"),
    ];
}
