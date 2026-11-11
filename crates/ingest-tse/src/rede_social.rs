//! `rede_social_candidato_<year>`: one row per social-network link declared by a candidate.

use serde::Deserialize;

/// One declared link. Field names map to the CSV headers
/// (`sq_candidato` ↔ `SQ_CANDIDATO`). The CSV has more columns
/// (`DT_GERACAO`, `HH_GERACAO`, `NM_TIPO_ELEICAO`...). Their values are the same
/// on every row or they're just labels, so we leave them out.
// Some fields aren't used yet; Parquet output (step 5) will write all of them.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub struct RedeSocial {
    /// Election year, e.g. 2026.
    pub aa_eleicao: u16,
    /// State abbreviation ("SP", "RJ"...), or "BR" for the presidential race.
    pub sg_uf: String,
    /// Election code: 6257 = federal (president), 6259 = state elections (2026).
    pub cd_eleicao: u32,
    /// Candidate ID used for joins. Values go past u32 (e.g. 280002554490).
    pub sq_candidato: u64,
    /// Position of this link in the candidate's list (1, 2, 3...).
    /// One 2026 candidate has 913 links, so u8 is too small.
    pub nr_ordem_rede_social: u16,
    /// The URL exactly as typed. It's messy and not always a URL ("NÃO POSSUI",
    /// "INSTAGRAM: @handle"). Cleaning happens in step 4.
    pub ds_url: String,
}
