//! Reading TSE CSV files: Latin-1, `;`-separated, quoted fields, CRLF.
//!
//! # What this file does, function by function
//!
//! 1. [`read_all`]: every row of a CSV file, in memory.
//!    - [`read_from`]: the same from any bytes (the tests use it).
//! 2. [`rows`]: the rows one at a time, for files too big to hold (6.7 million votes).
//!    - [`rows_from`]: the rows of any bytes, columns matched by name (used by all three).
//!      - [`reader`]: a CSV reader for TSE files (Latin-1, `;`).
//!      - [`check_every_column_is_present`]: a missing column stops the run.
//!      - [`renamed_headers`]: TSE column names → our field names.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use anyhow::{Context, Result, ensure};
use encoding_rs_io::{DecodeReaderBytes, DecodeReaderBytesBuilder};
use serde::de::DeserializeOwned;
use tables::tse::TseCsvColumns;

/// Opens a TSE CSV file and reads every row into `Row`.
///
/// Columns are matched by **header name**, not by position, so the struct can
/// declare only the columns it needs, in any order. It stops at the first row
/// that doesn't fit `Row` and the error gives that row's line number: we want to
/// hear about surprises in the data, not skip them silently.
pub fn read_all<Row: DeserializeOwned + TseCsvColumns>(path: &Path) -> Result<Vec<Row>> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    read_from(BufReader::new(file)).with_context(|| format!("reading {}", path.display()))
}

/// Same as [`read_all`], but from any byte source (this is what the tests use).
pub fn read_from<Row: DeserializeOwned + TseCsvColumns>(bytes: impl Read) -> Result<Vec<Row>> {
    rows_from(bytes)?.collect()
}

/// Reads a TSE CSV **one row at a time**, for files too big to hold in memory
/// (`votacao_candidato_munzona` has 6.7 million rows). Same rules as [`read_all`].
pub fn rows<Row: DeserializeOwned + TseCsvColumns>(path: &Path) -> Result<impl Iterator<Item = Result<Row>>> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let path = path.display().to_string();
    let rows = rows_from(BufReader::new(file)).with_context(|| format!("reading {path}"))?;
    Ok(rows.map(move |row| row.with_context(|| format!("reading {path}"))))
}

/// Renames the TSE headers to our field names with `Row::COLUMNS`
/// (`SQ_CANDIDATO` -> `candidate_id`) and checks that every listed column exists.
fn rows_from<Row: DeserializeOwned + TseCsvColumns>(
    bytes: impl Read,
) -> Result<impl Iterator<Item = Result<Row>>> {
    let mut reader = reader(bytes);
    let headers = reader.headers()?.clone();
    check_every_column_is_present::<Row>(&headers)?;
    reader.set_headers(renamed_headers::<Row>(&headers));
    // In error messages, trust "record N" (header = record 0, so it's the file's
    // line N+1). The "line:" the csv crate prints comes out one too low on CRLF
    // files like the TSE's (found by the test below).
    Ok(reader
        .into_deserialize()
        .map(|row| row.context("row does not match the expected columns/types")))
}

/// Every column `Row::COLUMNS` lists is in the header (any case), or the run stops.
fn check_every_column_is_present<Row: TseCsvColumns>(headers: &csv::StringRecord) -> Result<()> {
    for (tse_column, _) in Row::COLUMNS {
        ensure!(
            headers
                .iter()
                .any(|header| header.eq_ignore_ascii_case(tse_column)),
            "column {tse_column} is missing from the CSV (has the TSE changed the file?)"
        );
    }
    Ok(())
}

/// The header with each listed TSE column renamed to its field (`SQ_CANDIDATO` -> `candidate_id`).
fn renamed_headers<Row: TseCsvColumns>(headers: &csv::StringRecord) -> csv::StringRecord {
    headers
        .iter()
        .map(|header| {
            Row::COLUMNS
                .iter()
                .find(|(tse_column, _)| header.eq_ignore_ascii_case(tse_column))
                // A column we don't read keeps its name; serde ignores it.
                .map_or(header, |(_, field_name)| field_name)
        })
        .collect()
}

/// A CSV reader set up for TSE files: Latin-1 decoded to UTF-8 while reading,
/// `;` separator, first line = column names.
fn reader<Bytes: Read>(bytes: Bytes) -> csv::Reader<DecodeReaderBytes<Bytes, Vec<u8>>> {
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
    use tables::tse::{Candidate, MunicipalityCodes, null_code, null_text};

    #[derive(Debug, Deserialize, PartialEq)]
    struct TestRow {
        candidate_id: u64,
        election_type_name: String,
    }
    impl TseCsvColumns for TestRow {
        const COLUMNS: &'static [(&'static str, &'static str)] = &[
            ("SQ_CANDIDATO", "candidate_id"),
            ("NM_TIPO_ELEICAO", "election_type_name"),
        ];
    }

    #[test]
    fn decodes_latin1_and_matches_columns_by_name() {
        // "ELEIÇÃO" in Latin-1: Ç = 0xC7, Ã = 0xC3. CRLF line endings,
        // and an extra column the struct ignores.
        let bytes: &[u8] = b"\"EXTRA\";\"SQ_CANDIDATO\";\"NM_TIPO_ELEICAO\"\r\n\
                             \"x\";280002542548;\"ELEI\xC7\xC3O ORDIN\xC1RIA\"\r\n";
        let rows: Vec<TestRow> = read_from(bytes).unwrap();
        assert_eq!(
            rows,
            vec![TestRow {
                candidate_id: 280002542548,
                election_type_name: "ELEIÇÃO ORDINÁRIA".into()
            }]
        );
    }

    #[test]
    fn keeps_semicolons_inside_quotes() {
        let bytes: &[u8] = b"\"SQ_CANDIDATO\";\"NM_TIPO_ELEICAO\"\r\n1;\"A; B\"\r\n";
        let rows: Vec<TestRow> = read_from(bytes).unwrap();
        assert_eq!(rows[0].election_type_name, "A; B");
    }

    #[test]
    fn a_missing_column_is_named_in_the_error() {
        let bytes: &[u8] = b"\"SQ_CANDIDATO\"\r\n1\r\n";
        let error = read_from::<TestRow>(bytes).unwrap_err();
        assert!(format!("{error:#}").contains("NM_TIPO_ELEICAO"), "got: {error:#}");
    }

    #[test]
    fn wrong_type_is_an_error_that_points_at_the_row() {
        // "#NULO#" is how the TSE writes missing values; it isn't a number.
        let bytes: &[u8] = b"\"SQ_CANDIDATO\";\"NM_TIPO_ELEICAO\"\r\n1;\"ok\"\r\n#NULO#;\"bad\"\r\n";
        let error = read_from::<TestRow>(bytes).unwrap_err();
        assert!(format!("{error:#}").contains("record 2"), "got: {error:#}");
    }

    #[test]
    fn tse_null_markers_become_none() {
        #[derive(Debug, Deserialize)]
        struct Federation {
            #[serde(deserialize_with = "null_text")]
            federation_abbreviation: Option<String>,
            #[serde(deserialize_with = "null_code")]
            federation_number: Option<u32>,
        }
        impl TseCsvColumns for Federation {
            const COLUMNS: &'static [(&'static str, &'static str)] = &[
                ("SG_FEDERACAO", "federation_abbreviation"),
                ("NR_FEDERACAO", "federation_number"),
            ];
        }
        let bytes: &[u8] =
            b"\"SG_FEDERACAO\";\"NR_FEDERACAO\"\r\n\"#NULO\";-1\r\n\"45-PSDB/23-CIDADANIA\";100\r\n";
        let rows: Vec<Federation> = read_from(bytes).unwrap();
        assert_eq!(
            (
                rows[0].federation_abbreviation.as_deref(),
                rows[0].federation_number
            ),
            (None, None)
        );
        assert_eq!(
            rows[1].federation_abbreviation.as_deref(),
            Some("45-PSDB/23-CIDADANIA")
        );
        assert_eq!(rows[1].federation_number, Some(100));
    }

    #[test]
    fn candidate_row_drops_personal_data() {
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
        let mut rows: Vec<Candidate> = read_from(csv).unwrap();
        rows[0].fill_derived();
        let candidate = &rows[0];
        assert_eq!(candidate.electoral_unit_name, "SÃO PAULO");
        assert_eq!(candidate.social_name, None);
        assert_eq!(candidate.federation_number, Some(100));
        assert!(candidate.elected);

        // The CPF and e-mail don't exist anywhere in what we keep.
        let written = serde_json::to_string(candidate).unwrap();
        assert!(!written.contains("00011122233") && !written.contains("cpf") && !written.contains("email"));
    }

    #[test]
    fn municipality_codes_lose_the_leading_zero() {
        // Real first row of municipio_tse_ibge.csv (2026-11-16).
        let csv: &[u8] = b"\"DT_GERACAO\";\"HH_GERACAO\";\"CD_UF_TSE\";\"CD_UF_IBGE\";\"SG_UF\";\"NM_UF\";\
                           \"CD_MUNICIPIO_TSE\";\"NM_MUNICIPIO_TSE\";\"CD_MUNICIPIO_IBGE\";\"NM_MUNICIPIO_IBGE\"\r\n\
                           \"16/11/2026\";\"10:26:32\";24;12;\"AC\";\"Acre\";\"01007\";\"Bujari\";1200138;\"Bujari\"\r\n";
        let rows: Vec<MunicipalityCodes> = read_from(csv).unwrap();
        assert_eq!(
            (rows[0].tse_municipality_code, rows[0].ibge_municipality_code),
            (1007, 1200138)
        );
        assert_eq!(rows[0].ibge_state_code, 12);
    }
}
