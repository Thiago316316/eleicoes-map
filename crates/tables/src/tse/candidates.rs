//! `consulta_cand_<year>`: one row per candidate **per round** (a governor or
//! president in the 2nd round appears twice). 21,017 rows for 2026.
//!
//! # What this file holds, type by type
//!
//! 1. [`Candidate`]: one candidate in one round, and its CSV columns.
//!    - [`Candidate::fill_derived`]: fills `elected` from the round result code (1–3).
//!
//! Privacy (risk #11 / LGPD): the TSE file also has the candidate's full CPF,
//! voter ID (título), e-mail, birth date, race and marital status. None of that
//! is needed for the map, so those columns are simply **not declared here**:
//! they are never read into memory and never reach `data/processed/`. The raw
//! CSV stays in `data/raw/` (git-ignored). Race is "sensitive personal data"
//! under LGPD art. 5 II; add it only with a decision documented first.

use serde::{Deserialize, Serialize};

use super::TseCsvColumns;
use super::null_markers::{null_code, null_text};

/// Read from the CSV and written to Parquet, except `elected`, which we compute.
///
/// The TSE column each field is read from is in [`TseCsvColumns::COLUMNS`] at
/// the end of this file (also in docs/columns.md).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Candidate {
    pub election_year: u16,
    pub round_number: u8,
    pub election_code: u32,
    pub state_abbreviation: String,
    /// Electoral unit: the state for most offices, `BR` for president.
    pub electoral_unit_abbreviation: String,
    pub electoral_unit_name: String,
    /// 1 president, 2 vice-president, 3 governor, 4 vice-governor, 5 senator,
    /// 6 federal deputy, 7 state deputy, 8 district deputy (DF), 9/10 senator's substitutes.
    pub office_code: u8,
    pub office_name: String,
    /// Candidate ID: joins with votes, social networks and finance.
    pub candidate_id: u64,
    /// The number voters type in the voting machine (e.g. 13, 4510).
    pub ballot_number: u32,
    pub candidate_name: String,
    /// The name printed on the voting machine.
    pub ballot_name: String,
    /// The name a transgender candidate asked to be called by ("nome social").
    #[serde(deserialize_with = "null_text")]
    pub social_name: Option<String>,
    pub party_number: u16,
    pub party_abbreviation: String,
    pub party_name: String,
    /// Party federation, if any (e.g. "13-PT/65-PC do B/43-PV").
    #[serde(deserialize_with = "null_code")]
    pub federation_number: Option<u32>,
    #[serde(deserialize_with = "null_text")]
    pub federation_abbreviation: Option<String>,
    pub gender: String,
    pub education_level: String,
    pub occupation: String,
    /// Result: 1 elected, 2 elected by party quotient (QP), 3 elected by average,
    /// 4 not elected, 5 substitute (suplente), 6 goes to 2nd round; none = no result
    /// (vices and senate substitutes, who aren't voted on directly).
    #[serde(deserialize_with = "null_code")]
    pub round_result_code: Option<u32>,
    #[serde(deserialize_with = "null_text")]
    pub round_result: Option<String>,
    /// Computed from `round_result_code` (1, 2 or 3). There is no such column in
    /// the CSV, so reading fills it with `false` and [`Candidate::fill_derived`] sets it.
    #[serde(default)]
    pub elected: bool,
}

impl Candidate {
    pub fn fill_derived(&mut self) {
        self.elected = matches!(self.round_result_code, Some(1..=3));
    }
}

impl TseCsvColumns for Candidate {
    const COLUMNS: &'static [(&'static str, &'static str)] = &[
        ("ANO_ELEICAO", "election_year"),
        ("NR_TURNO", "round_number"),
        ("CD_ELEICAO", "election_code"),
        ("SG_UF", "state_abbreviation"),
        ("SG_UE", "electoral_unit_abbreviation"),
        ("NM_UE", "electoral_unit_name"),
        ("CD_CARGO", "office_code"),
        ("DS_CARGO", "office_name"),
        ("SQ_CANDIDATO", "candidate_id"),
        ("NR_CANDIDATO", "ballot_number"),
        ("NM_CANDIDATO", "candidate_name"),
        ("NM_URNA_CANDIDATO", "ballot_name"),
        ("NM_SOCIAL_CANDIDATO", "social_name"),
        ("NR_PARTIDO", "party_number"),
        ("SG_PARTIDO", "party_abbreviation"),
        ("NM_PARTIDO", "party_name"),
        ("NR_FEDERACAO", "federation_number"),
        ("SG_FEDERACAO", "federation_abbreviation"),
        ("DS_GENERO", "gender"),
        ("DS_GRAU_INSTRUCAO", "education_level"),
        ("DS_OCUPACAO", "occupation"),
        ("CD_SIT_TOT_TURNO", "round_result_code"),
        ("DS_SIT_TOT_TURNO", "round_result"),
    ];
}
