//! Step 5: writing the results as Parquet files, which DuckDB (and pandas,
//! polars, R...) can read directly.
//!
//! Two tables, both under `data/processed/tse/`:
//! - `rede_social_candidato_<year>.parquet`: every declared link, typed, plus
//!   the step 4 outcome for that link (`ig_outcome`). One row per CSV row.
//! - `instagram_usernames_<year>.parquet`: one row per (candidate, username),
//!   with how it was found. This is the input for the Instagram phase.
//!
//! The raw `ds_url` stays in the first table so results can be audited. It is
//! internal data: per risk #11, never show it on the site as a link.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use arrow_array::{ArrayRef, RecordBatch, StringArray, UInt16Array, UInt32Array, UInt64Array};
use arrow_schema::{DataType, Field, Schema};
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;

use crate::instagram::{Extraction, Source};
use crate::rede_social::RedeSocial;
use crate::safe_fs;

/// One row of `instagram_usernames_<year>.parquet`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsernameRow {
    pub sq_candidato: u64,
    pub sg_uf: String,
    pub username: String,
    /// The most certain way this username was found for this candidate.
    pub source: Source,
    /// The first link (by the candidate's own order) where it was found.
    pub nr_ordem_rede_social: u16,
}

/// Collapses the per-link results into one row per (candidate, username).
/// A username declared twice by the same candidate keeps its most certain
/// source and its earliest position. Sorted by candidate, then username.
pub fn usernames(rows: &[RedeSocial], extractions: &[Extraction]) -> Vec<UsernameRow> {
    let mut by_key: BTreeMap<(u64, String), UsernameRow> = BTreeMap::new();
    for (row, extraction) in rows.iter().zip(extractions) {
        let Extraction::Found(handles) = extraction else {
            continue;
        };
        for h in handles {
            by_key
                .entry((row.sq_candidato, h.username.clone()))
                .and_modify(|u| {
                    u.source = u.source.min(h.source);
                    u.nr_ordem_rede_social = u.nr_ordem_rede_social.min(row.nr_ordem_rede_social);
                })
                .or_insert_with(|| UsernameRow {
                    sq_candidato: row.sq_candidato,
                    sg_uf: row.sg_uf.clone(),
                    username: h.username.clone(),
                    source: h.source,
                    nr_ordem_rede_social: row.nr_ordem_rede_social,
                });
        }
    }
    by_key.into_values().collect()
}

/// Writes every link with its step 4 outcome.
pub fn write_rede_social(
    root: &Path,
    path: &Path,
    rows: &[RedeSocial],
    extractions: &[Extraction],
) -> Result<()> {
    let schema = Schema::new(vec![
        Field::new("aa_eleicao", DataType::UInt16, false),
        Field::new("sg_uf", DataType::Utf8, false),
        Field::new("cd_eleicao", DataType::UInt32, false),
        Field::new("sq_candidato", DataType::UInt64, false),
        Field::new("nr_ordem_rede_social", DataType::UInt16, false),
        Field::new("ds_url", DataType::Utf8, false),
        Field::new("ig_outcome", DataType::Utf8, false),
    ]);
    // Arrow stores data by column: one array per field, all the same length.
    let columns: Vec<ArrayRef> = vec![
        Arc::new(UInt16Array::from_iter_values(rows.iter().map(|r| r.aa_eleicao))),
        Arc::new(StringArray::from_iter_values(rows.iter().map(|r| &r.sg_uf))),
        Arc::new(UInt32Array::from_iter_values(rows.iter().map(|r| r.cd_eleicao))),
        Arc::new(UInt64Array::from_iter_values(rows.iter().map(|r| r.sq_candidato))),
        Arc::new(UInt16Array::from_iter_values(
            rows.iter().map(|r| r.nr_ordem_rede_social),
        )),
        Arc::new(StringArray::from_iter_values(rows.iter().map(|r| &r.ds_url))),
        Arc::new(StringArray::from_iter_values(
            extractions.iter().map(Extraction::label),
        )),
    ];
    write(root, path, RecordBatch::try_new(Arc::new(schema), columns)?)
}

/// Writes the (candidate, username) table.
pub fn write_usernames(root: &Path, path: &Path, rows: &[UsernameRow]) -> Result<()> {
    let schema = Schema::new(vec![
        Field::new("sq_candidato", DataType::UInt64, false),
        Field::new("sg_uf", DataType::Utf8, false),
        Field::new("username", DataType::Utf8, false),
        Field::new("source", DataType::Utf8, false),
        Field::new("nr_ordem_rede_social", DataType::UInt16, false),
    ]);
    let columns: Vec<ArrayRef> = vec![
        Arc::new(UInt64Array::from_iter_values(rows.iter().map(|r| r.sq_candidato))),
        Arc::new(StringArray::from_iter_values(rows.iter().map(|r| &r.sg_uf))),
        Arc::new(StringArray::from_iter_values(rows.iter().map(|r| &r.username))),
        Arc::new(StringArray::from_iter_values(
            rows.iter().map(|r| r.source.as_str()),
        )),
        Arc::new(UInt16Array::from_iter_values(
            rows.iter().map(|r| r.nr_ordem_rede_social),
        )),
    ];
    write(root, path, RecordBatch::try_new(Arc::new(schema), columns)?)
}

/// Writes one batch to `<path>.part`, then renames it into place, so readers
/// never see a half-written file.
fn write(root: &Path, path: &Path, batch: RecordBatch) -> Result<()> {
    if let Some(parent) = path.parent() {
        safe_fs::create_dir_all(root, parent)?;
    }
    let part = safe_fs::part_path(path);
    let out = safe_fs::create_fresh(root, &part)?;
    let props = WriterProperties::builder()
        .set_compression(Compression::SNAPPY)
        .build();
    let mut writer = ArrowWriter::try_new(out, batch.schema(), Some(props))?;
    writer
        .write(&batch)
        .with_context(|| format!("writing {}", part.display()))?;
    // into_inner() writes the Parquet footer and gives the file back.
    let out = writer
        .into_inner()
        .with_context(|| format!("finishing {}", part.display()))?;
    safe_fs::commit(root, out, &part, path)?;
    println!("wrote {} ({} rows)", path.display(), batch.num_rows());
    Ok(())
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)] // tests build fixtures in temporary folders
mod tests {
    use super::*;
    use crate::instagram::Handle;
    use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

    fn link(sq: u64, ordem: u16, url: &str) -> RedeSocial {
        RedeSocial {
            aa_eleicao: 2026,
            sg_uf: "SP".into(),
            cd_eleicao: 6259,
            sq_candidato: sq,
            nr_ordem_rede_social: ordem,
            ds_url: url.into(),
        }
    }

    fn found(u: &str, source: Source) -> Extraction {
        Extraction::Found(vec![Handle {
            username: u.into(),
            source,
        }])
    }

    #[test]
    fn same_username_twice_keeps_best_source_and_first_position() {
        let rows = [
            link(1, 3, "@ana"),
            link(1, 5, "instagram.com/ana"),
            link(2, 1, "x"),
        ];
        let ex = [
            found("ana", Source::BareAt),
            found("ana", Source::Link),
            Extraction::NotInstagram,
        ];
        let out = usernames(&rows, &ex);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].source, Source::Link);
        assert_eq!(out[0].nr_ordem_rede_social, 3);
    }

    #[test]
    fn written_file_reads_back_with_same_rows() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let path = root.join("processed/u.parquet");
        let rows = [link(280002554490, 1, "instagram.com/ana")];
        let ex = [found("ana", Source::Link)];

        write_usernames(&root, &path, &usernames(&rows, &ex)).unwrap();
        assert!(!safe_fs::part_path(&path).exists(), ".part was renamed");

        let reader = ParquetRecordBatchReaderBuilder::try_new(std::fs::File::open(&path).unwrap())
            .unwrap()
            .build()
            .unwrap();
        let batches: Vec<RecordBatch> = reader.map(Result::unwrap).collect();
        assert_eq!(batches[0].num_rows(), 1);
        let sq = batches[0]
            .column(0)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        assert_eq!(sq.value(0), 280002554490);
    }
}
