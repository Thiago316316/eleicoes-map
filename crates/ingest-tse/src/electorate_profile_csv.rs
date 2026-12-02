//! `perfil_eleitorado_<year>_<state>.csv` (step 11d): the rows as read, and the sums that make
//! the table [`ElectorateProfile`].
//!
//! # What this file does, function by function
//!
//! 1. [`ProfileCsvRow`]: one CSV row, only the columns we keep.
//! 2. [`ProfileSums::add`]: adds one row's voters to its group.
//!    - [`group_key`]: the group a row belongs to.
//! 3. [`ProfileSums::into_groups`]: the groups, sorted, as table rows.
//!
//! A separate CSV struct, like `ExpenseCsvRow`: [`ProfileCsvRow`] lists only the columns we may
//! keep, so marital status, race and the other characteristics are never even read. Rows that
//! differ only in those are added together by [`ProfileSums`].

use std::collections::BTreeMap;

use serde::Deserialize;
use tables::tse::{ElectorateProfile, TseCsvColumns};

/// One row of the CSV, as read (only the columns we keep).
#[derive(Debug, Clone, Deserialize)]
pub struct ProfileCsvRow {
    pub state_abbreviation: String,
    pub tse_municipality_code: u32,
    pub municipality_name: String,
    pub electoral_zone_number: u16,
    pub gender_code: i32,
    pub gender: String,
    pub age_band_code: i32,
    pub age_band: String,
    pub schooling_code: i32,
    pub schooling: String,
    pub voter_count: u64,
}

impl TseCsvColumns for ProfileCsvRow {
    const COLUMNS: &'static [(&'static str, &'static str)] = &[
        ("SG_UF", "state_abbreviation"),
        ("CD_MUNICIPIO", "tse_municipality_code"),
        ("NM_MUNICIPIO", "municipality_name"),
        ("NR_ZONA", "electoral_zone_number"),
        ("CD_GENERO", "gender_code"),
        ("DS_GENERO", "gender"),
        ("CD_FAIXA_ETARIA", "age_band_code"),
        ("DS_FAIXA_ETARIA", "age_band"),
        ("CD_GRAU_ESCOLARIDADE", "schooling_code"),
        ("DS_GRAU_ESCOLARIDADE", "schooling"),
        ("QT_ELEITORES", "voter_count"),
    ];
}

/// Municipality, zone, gender, age band, schooling: what one table row stands for.
type GroupKey = (String, u32, u16, i32, i32, i32);

/// The sums of one state's file (a state at a time keeps the memory small: São Paulo is the biggest).
#[derive(Default)]
pub struct ProfileSums {
    groups: BTreeMap<GroupKey, ElectorateProfile>,
    pub rows_read: u64,
}

impl ProfileSums {
    /// Adds one row to its group (a new group starts with the row's own count).
    pub fn add(&mut self, row: ProfileCsvRow) {
        self.rows_read += 1;
        let key = group_key(&row);
        self.groups
            .entry(key)
            .and_modify(|group| group.voter_count += row.voter_count)
            .or_insert(ElectorateProfile {
                state_abbreviation: row.state_abbreviation,
                tse_municipality_code: row.tse_municipality_code,
                municipality_name: row.municipality_name,
                electoral_zone_number: row.electoral_zone_number,
                gender_code: row.gender_code,
                gender: row.gender,
                age_band_code: row.age_band_code,
                age_band: row.age_band,
                schooling_code: row.schooling_code,
                schooling: row.schooling,
                voter_count: row.voter_count,
            });
    }

    /// The groups, sorted by municipality, zone, gender, age band and schooling.
    pub fn into_groups(self) -> impl Iterator<Item = ElectorateProfile> {
        self.groups.into_values()
    }
}

/// The group a row belongs to: state, municipality, zone, gender, age band and schooling.
fn group_key(row: &ProfileCsvRow) -> GroupKey {
    (
        row.state_abbreviation.clone(),
        row.tse_municipality_code,
        row.electoral_zone_number,
        row.gender_code,
        row.age_band_code,
        row.schooling_code,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tse_csv;

    #[test]
    fn rows_that_differ_only_in_what_we_dont_keep_are_added() {
        // Real header and the first rows' shape (TO, 2026-07-14): Latin-1 bytes, CRLF.
        let csv: &[u8] = b"\"DT_GERACAO\";\"HH_GERACAO\";\"AA_ELEICAO\";\"SG_UF\";\"CD_MUNICIPIO\";\"NM_MUNICIPIO\";\"NR_ZONA\";\
\"CD_GENERO\";\"DS_GENERO\";\"CD_ESTADO_CIVIL\";\"DS_ESTADO_CIVIL\";\"CD_FAIXA_ETARIA\";\"DS_FAIXA_ETARIA\";\
\"CD_GRAU_ESCOLARIDADE\";\"DS_GRAU_ESCOLARIDADE\";\"CD_RACA_COR\";\"DS_RACA_COR\";\"CD_IDENTIDADE_GENERO\";\
\"DS_IDENTIDADE_GENERO\";\"CD_QUILOMBOLA\";\"DS_QUILOMBOLA\";\"CD_INTERPRETE_LIBRAS\";\"DS_INTERPRETE_LIBRAS\";\
\"QT_ELEITORES\";\"QT_ELEITORES_BIOMETRIA\";\"QT_ELEITORES_DEFICIENCIA\";\"QT_ELEITORES_NOME_SOCIAL\"\r\n\
\"14/07/2026\";\"18:03:33\";2026;\"TO\";\"93238\";\"CRISTAL\xC2NDIA\";13;2;\"MASCULINO\";3;\"CASADO\";3034;\"30 a 34 anos\";\
6;\"ENSINO M\xC9DIO COMPLETO\";\"-1\";\"N\xC3O INFORMADO\";-1;\"N\xC3O INFORMADO\";-1;\"N\xC3O INFORMADO\";-1;\"N\xC3O INFORMADO\";5;1;0;0\r\n\
\"14/07/2026\";\"18:03:33\";2026;\"TO\";\"93238\";\"CRISTAL\xC2NDIA\";13;2;\"MASCULINO\";1;\"SOLTEIRO\";3034;\"30 a 34 anos\";\
6;\"ENSINO M\xC9DIO COMPLETO\";\"1\";\"Branca\";1;\"Cis\";2;\"N\xC3O\";2;\"N\xC3O\";3;3;0;0\r\n\
\"14/07/2026\";\"18:03:33\";2026;\"TO\";\"93238\";\"CRISTAL\xC2NDIA\";13;4;\"FEMININO\";1;\"SOLTEIRO\";3034;\"30 a 34 anos\";\
6;\"ENSINO M\xC9DIO COMPLETO\";\"1\";\"Branca\";1;\"Cis\";2;\"N\xC3O\";2;\"N\xC3O\";2;2;0;0\r\n";
        let mut sums = ProfileSums::default();
        for row in tse_csv::read_from::<ProfileCsvRow>(csv).unwrap() {
            sums.add(row);
        }
        assert_eq!(sums.rows_read, 3);
        let groups: Vec<ElectorateProfile> = sums.into_groups().collect();
        // Married and single men of the same age and schooling: one row of 5 + 3.
        assert_eq!(groups.len(), 2);
        assert_eq!(
            (groups[0].gender.as_str(), groups[0].voter_count),
            ("MASCULINO", 8)
        );
        assert_eq!(
            (groups[1].gender.as_str(), groups[1].voter_count),
            ("FEMININO", 2)
        );
        assert_eq!(groups[0].municipality_name, "CRISTALÂNDIA");
        assert_eq!(groups[0].schooling, "ENSINO MÉDIO COMPLETO");
        // Marital status and race are nowhere in what we keep.
        let written = serde_json::to_string(&groups).unwrap();
        assert!(!written.contains("CASADO") && !written.contains("SOLTEIRO") && !written.contains("Branca"));
    }
}
