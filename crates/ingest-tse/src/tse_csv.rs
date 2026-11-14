//! Reading TSE CSV files: Latin-1, `;`-separated, quoted fields, CRLF.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use anyhow::{Context, Result};
use encoding_rs_io::DecodeReaderBytesBuilder;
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
    // The TSE says "ISO-8859-1". encoding_rs follows the WHATWG standard, which
    // decodes that label as Windows-1252. The two differ only for bytes 0x80–0x9F
    // (control characters in Latin-1, symbols like € in 1252). The 2026 files
    // checked so far contain none of those bytes, so the result is the same.
    let utf8 = DecodeReaderBytesBuilder::new()
        .encoding(Some(encoding_rs::WINDOWS_1252))
        .build(bytes);

    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b';')
        .has_headers(true)
        // The csv crate already accepts both CRLF and LF line endings.
        .from_reader(utf8);

    // In error messages, trust "record N" (header = record 0, so it's the file's
    // line N+1). The "line:" the csv crate prints comes out one too low on CRLF
    // files like the TSE's (found by the test below).
    reader
        .deserialize()
        .map(|row| row.context("row does not match the expected columns/types"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Deserialize, PartialEq)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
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
}
