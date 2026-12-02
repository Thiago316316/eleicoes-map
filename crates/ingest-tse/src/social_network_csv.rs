//! `rede_social_candidato_<year>`: one row per social-network link declared by a candidate.
//!
//! # What this file holds, type by type
//!
//! 1. [`SocialNetworkCsvRow`]: one declared link as read from the CSV, and its columns.

use serde::Deserialize;
use tables::tse::TseCsvColumns;

/// One declared link, as read from the CSV. The CSV has more columns
/// (`DT_GERACAO`, `HH_GERACAO`, `NM_TIPO_ELEICAO`...). Their values are the same
/// on every row or they're just labels, so we leave them out.
#[derive(Debug, Clone, Deserialize)]
pub struct SocialNetworkCsvRow {
    /// Election year, e.g. 2026.
    pub election_year: u16,
    /// State abbreviation ("SP", "RJ"...), or "BR" for the presidential race.
    pub state_abbreviation: String,
    /// Election code: 6257 = federal (president), 6259 = state elections (2026).
    pub election_code: u32,
    /// Candidate ID used for joins. Values go past u32 (e.g. 280002554490).
    pub candidate_id: u64,
    /// Position of this link in the candidate's list (1, 2, 3...).
    /// One 2026 candidate has 913 links, so u8 is too small.
    pub declared_link_order: u16,
    /// The URL exactly as typed. It's messy and not always a URL ("NÃO POSSUI",
    /// "INSTAGRAM: @handle"). Cleaning happens in step 4.
    pub declared_url: String,
}

impl TseCsvColumns for SocialNetworkCsvRow {
    const COLUMNS: &'static [(&'static str, &'static str)] = &[
        ("AA_ELEICAO", "election_year"),
        ("SG_UF", "state_abbreviation"),
        ("CD_ELEICAO", "election_code"),
        ("SQ_CANDIDATO", "candidate_id"),
        ("NR_ORDEM_REDE_SOCIAL", "declared_link_order"),
        ("DS_URL", "declared_url"),
    ];
}
