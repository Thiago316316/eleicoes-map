//! `consulta_cand_<year>`: one row per candidate **per round** (a governor or
//! president in the 2nd round appears twice). 21,017 rows for 2026.
//!
//! Privacy (risk #11 / LGPD): the TSE file also has the candidate's full CPF,
//! voter ID (título), e-mail, birth date, race and marital status. None of that
//! is needed for the map, so those columns are simply **not declared here**:
//! they are never read into memory and never reach `data/processed/`. The raw
//! CSV stays in `data/raw/` (git-ignored). Race is "sensitive personal data"
//! under LGPD art. 5 II; add it only with a decision documented first.

use serde::{Deserialize, Serialize};

use crate::tse_csv::{null_code, null_text};

/// Read from the CSV (lowercased headers) and written to Parquet as is,
/// except `eleito`, which we compute.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Candidato {
    pub ano_eleicao: u16,
    pub nr_turno: u8,
    pub cd_eleicao: u32,
    pub sg_uf: String,
    /// Electoral unit: the state for most offices, `BR` for president.
    pub sg_ue: String,
    pub nm_ue: String,
    /// 1 president, 2 vice-president, 3 governor, 4 vice-governor, 5 senator,
    /// 6 federal deputy, 7 state deputy, 8 district deputy (DF), 9/10 senator's substitutes.
    pub cd_cargo: u8,
    pub ds_cargo: String,
    /// Candidate ID: joins with votes, social networks and finance.
    pub sq_candidato: u64,
    /// The number voters type in the voting machine (e.g. 13, 4510).
    pub nr_candidato: u32,
    pub nm_candidato: String,
    pub nm_urna_candidato: String,
    #[serde(deserialize_with = "null_text")]
    pub nm_social_candidato: Option<String>,
    pub nr_partido: u16,
    pub sg_partido: String,
    pub nm_partido: String,
    /// Party federation, if any (e.g. "13-PT/65-PC do B/43-PV").
    #[serde(deserialize_with = "null_code")]
    pub nr_federacao: Option<u32>,
    #[serde(deserialize_with = "null_text")]
    pub sg_federacao: Option<String>,
    pub ds_genero: String,
    pub ds_grau_instrucao: String,
    pub ds_ocupacao: String,
    /// Result: 1 elected, 2 elected by party quotient (QP), 3 elected by average,
    /// 4 not elected, 5 substitute (suplente), 6 goes to 2nd round; none = no result
    /// (vices and senate substitutes, who aren't voted on directly).
    #[serde(deserialize_with = "null_code")]
    pub cd_sit_tot_turno: Option<u32>,
    #[serde(deserialize_with = "null_text")]
    pub ds_sit_tot_turno: Option<String>,
    /// Computed from `cd_sit_tot_turno` (1, 2 or 3). There is no such column in
    /// the CSV, so reading fills it with `false` and [`Candidato::fill_derived`] sets it.
    #[serde(default)]
    pub eleito: bool,
}

impl Candidato {
    pub fn fill_derived(&mut self) {
        self.eleito = matches!(self.cd_sit_tot_turno, Some(1..=3));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tse_csv;

    #[test]
    fn reads_a_real_shaped_row_and_drops_personal_data() {
        // Real header names; values shortened. CPF/e-mail present in the input.
        // A byte string, because the input is Latin-1 (\xC3 = Ã, \xC1 = Á).
        let csv: &[u8] = b"\"ANO_ELEICAO\";\"NR_TURNO\";\"CD_ELEICAO\";\"SG_UF\";\"SG_UE\";\"NM_UE\";\"CD_CARGO\";\
                   \"DS_CARGO\";\"SQ_CANDIDATO\";\"NR_CANDIDATO\";\"NM_CANDIDATO\";\"NM_URNA_CANDIDATO\";\
                   \"NM_SOCIAL_CANDIDATO\";\"NR_CPF_CANDIDATO\";\"DS_EMAIL\";\"NR_PARTIDO\";\"SG_PARTIDO\";\
                   \"NM_PARTIDO\";\"NR_FEDERACAO\";\"SG_FEDERACAO\";\"DS_GENERO\";\"DS_GRAU_INSTRUCAO\";\
                   \"DS_OCUPACAO\";\"CD_SIT_TOT_TURNO\";\"DS_SIT_TOT_TURNO\"\r\n\
                   2026;1;6259;\"SP\";\"SP\";\"S\xC3O PAULO\";6;\"DEPUTADO FEDERAL\";250002538911;4510;\
                   \"ANA\";\"ANA\";\"#NULO\";\"00011122233\";\"N\xC3O DIVULG\xC1VEL\";45;\"PSDB\";\"PSDB\";\
                   100;\"45-PSDB/23-CIDADANIA\";\"FEMININO\";\"SUPERIOR COMPLETO\";\"ADVOGADO\";2;\"ELEITO POR QP\"\r\n";
        let mut rows: Vec<Candidato> = tse_csv::read_from(csv).unwrap();
        rows[0].fill_derived();
        let c = &rows[0];
        assert_eq!(c.nm_ue, "SÃO PAULO");
        assert_eq!(c.nm_social_candidato, None);
        assert_eq!(c.nr_federacao, Some(100));
        assert!(c.eleito);

        // The CPF and e-mail don't exist anywhere in what we keep.
        let written = serde_json::to_string(c).unwrap();
        assert!(!written.contains("00011122233") && !written.contains("cpf") && !written.contains("email"));
    }
}
