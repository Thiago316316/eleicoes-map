//! Reading TSE CSV files: Latin-1, `;`-separated, quoted fields, CRLF.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use anyhow::{Context, Result};
use encoding_rs_io::{DecodeReaderBytes, DecodeReaderBytesBuilder};
use serde::de::DeserializeOwned;

/// Opens a TSE CSV file and reads every row into `T`.
///
/// Columns are matched by **header name**, not by position, so the struct can
/// declare only the columns it needs, in any order. It stops at the first row
/// that doesn't fit `T` and the error gives that row's line number: we want to
/// hear about surprises in the data, not skip them silently.
pub fn read_all<T: DeserializeOwned>(path: &Path) -> Result<Vec<T>> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    read_from(BufReader::new(file)).with_context(|| format!("reading {}", path.display()))
}

/// Same as [`read_all`], but from any byte source (this is what the tests use).
pub fn read_from<T: DeserializeOwned>(bytes: impl Read) -> Result<Vec<T>> {
    rows_from(bytes)?.collect()
}

/// Reads a TSE CSV **one row at a time**, for files too big to hold in memory
/// (`votacao_candidato_munzona` has 6.7 million rows). Same rules as [`read_all`].
pub fn rows<T: DeserializeOwned>(path: &Path) -> Result<impl Iterator<Item = Result<T>>> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let path = path.display().to_string();
    let rows = rows_from(BufReader::new(file)).with_context(|| format!("reading {path}"))?;
    Ok(rows.map(move |r| r.with_context(|| format!("reading {path}"))))
}

/// Column names are **lowercased** (`SQ_CANDIDATO` -> `sq_candidato`), so a
/// struct's plain field names match both the CSV and the Parquet columns we write.
fn rows_from<T: DeserializeOwned>(bytes: impl Read) -> Result<impl Iterator<Item = Result<T>>> {
    let mut reader = reader(bytes);
    let lower: csv::StringRecord = reader.headers()?.iter().map(str::to_lowercase).collect();
    reader.set_headers(lower);
    // In error messages, trust "record N" (header = record 0, so it's the file's
    // line N+1). The "line:" the csv crate prints comes out one too low on CRLF
    // files like the TSE's (found by the test below).
    Ok(reader
        .into_deserialize()
        .map(|row| row.context("row does not match the expected columns/types")))
}

/// A CSV reader set up for TSE files: Latin-1 decoded to UTF-8 while reading,
/// `;` separator, first line = column names.
fn reader<R: Read>(bytes: R) -> csv::Reader<DecodeReaderBytes<R, Vec<u8>>> {
    // The TSE says "ISO-8859-1". encoding_rs follows the WHATWG standard, which
    // decodes that label as Windows-1252. The two differ only for bytes 0x80–0x9F
    // (control characters in Latin-1, symbols like € in 1252). The 2026 files
    // checked so far contain none of those bytes, so the result is the same.
    let utf8 = DecodeReaderBytesBuilder::new()
        .encoding(Some(encoding_rs::WINDOWS_1252))
        .build(bytes);
    csv::ReaderBuilder::new()
        .delimiter(b';')
        .has_headers(true)
        // The csv crate already accepts both CRLF and LF line endings.
        .from_reader(utf8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use tables::tse::{Candidato, MunicipioTseIbge, null_code, null_text};

    #[derive(Debug, Deserialize, PartialEq)]
    struct Row {
        sq_candidato: u64,
        nm_tipo_eleicao: String,
    }

    #[test]
    fn decodes_latin1_and_matches_columns_by_name() {
        // "ELEIÇÃO" in Latin-1: Ç = 0xC7, Ã = 0xC3. CRLF line endings,
        // and an extra column the struct ignores.
        let bytes: &[u8] = b"\"EXTRA\";\"SQ_CANDIDATO\";\"NM_TIPO_ELEICAO\"\r\n\
                             \"x\";280002542548;\"ELEI\xC7\xC3O ORDIN\xC1RIA\"\r\n";
        let rows: Vec<Row> = read_from(bytes).unwrap();
        assert_eq!(
            rows,
            vec![Row {
                sq_candidato: 280002542548,
                nm_tipo_eleicao: "ELEIÇÃO ORDINÁRIA".into()
            }]
        );
    }

    #[test]
    fn keeps_semicolons_inside_quotes() {
        let bytes: &[u8] = b"\"SQ_CANDIDATO\";\"NM_TIPO_ELEICAO\"\r\n1;\"A; B\"\r\n";
        let rows: Vec<Row> = read_from(bytes).unwrap();
        assert_eq!(rows[0].nm_tipo_eleicao, "A; B");
    }

    #[test]
    fn wrong_type_is_an_error_that_points_at_the_row() {
        // "#NULO#" is how the TSE writes missing values; it isn't a number.
        let bytes: &[u8] = b"\"SQ_CANDIDATO\";\"NM_TIPO_ELEICAO\"\r\n1;\"ok\"\r\n#NULO#;\"bad\"\r\n";
        let err = read_from::<Row>(bytes).unwrap_err();
        assert!(format!("{err:#}").contains("record 2"), "got: {err:#}");
    }

    #[test]
    fn tse_null_markers_become_none() {
        #[derive(Debug, Deserialize)]
        struct Fed {
            #[serde(deserialize_with = "null_text")]
            sg_federacao: Option<String>,
            #[serde(deserialize_with = "null_code")]
            nr_federacao: Option<u32>,
        }
        let bytes: &[u8] =
            b"\"SG_FEDERACAO\";\"NR_FEDERACAO\"\r\n\"#NULO\";-1\r\n\"45-PSDB/23-CIDADANIA\";100\r\n";
        let rows: Vec<Fed> = read_from(bytes).unwrap();
        assert_eq!(
            (rows[0].sg_federacao.as_deref(), rows[0].nr_federacao),
            (None, None)
        );
        assert_eq!(rows[1].sg_federacao.as_deref(), Some("45-PSDB/23-CIDADANIA"));
        assert_eq!(rows[1].nr_federacao, Some(100));
    }

    #[test]
    fn candidato_row_drops_personal_data() {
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
        let mut rows: Vec<Candidato> = read_from(csv).unwrap();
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

    #[test]
    fn municipio_codes_lose_the_leading_zero() {
        // Real first row of municipio_tse_ibge.csv (2026-11-16).
        let csv: &[u8] = b"\"DT_GERACAO\";\"HH_GERACAO\";\"CD_UF_TSE\";\"CD_UF_IBGE\";\"SG_UF\";\"NM_UF\";\
                           \"CD_MUNICIPIO_TSE\";\"NM_MUNICIPIO_TSE\";\"CD_MUNICIPIO_IBGE\";\"NM_MUNICIPIO_IBGE\"\r\n\
                           \"16/11/2026\";\"10:26:32\";24;12;\"AC\";\"Acre\";\"01007\";\"Bujari\";1200138;\"Bujari\"\r\n";
        let rows: Vec<MunicipioTseIbge> = read_from(csv).unwrap();
        assert_eq!(
            (rows[0].cd_municipio_tse, rows[0].cd_municipio_ibge),
            (1007, 1200138)
        );
        assert_eq!(rows[0].cd_uf_ibge, 12);
    }
}
