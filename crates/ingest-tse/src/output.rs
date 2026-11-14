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

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::instagram::{Extraction, Source};
use crate::parquet_sink::ParquetSink;
use crate::rede_social::RedeSocial;

/// One row of `rede_social_candidato_<year>.parquet`: the declared link plus
/// what step 4 made of it. (The struct *is* the schema now: see `parquet_sink`.)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkRow {
    pub aa_eleicao: u16,
    pub sg_uf: String,
    pub cd_eleicao: u32,
    pub sq_candidato: u64,
    pub nr_ordem_rede_social: u16,
    pub ds_url: String,
    /// `found`, `not_instagram`, `post_link`, `not_profile`, `no_handle` or `invalid`.
    pub ig_outcome: String,
}

/// One row of `instagram_usernames_<year>.parquet`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsernameRow {
    pub sq_candidato: u64,
    pub sg_uf: String,
    pub username: String,
    /// The most certain way this username was found for this candidate
    /// (stored as the text `link`, `text` or `bare_at`).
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
    let mut sink = ParquetSink::<LinkRow>::create(root, path)?;
    for (r, e) in rows.iter().zip(extractions) {
        sink.push(&LinkRow {
            aa_eleicao: r.aa_eleicao,
            sg_uf: r.sg_uf.clone(),
            cd_eleicao: r.cd_eleicao,
            sq_candidato: r.sq_candidato,
            nr_ordem_rede_social: r.nr_ordem_rede_social,
            ds_url: r.ds_url.clone(),
            ig_outcome: e.label().to_owned(),
        })?;
    }
    sink.finish()?;
    Ok(())
}

/// Writes the (candidate, username) table.
pub fn write_usernames(root: &Path, path: &Path, rows: &[UsernameRow]) -> Result<()> {
    let mut sink = ParquetSink::<UsernameRow>::create(root, path)?;
    for row in rows {
        sink.push(row)?;
    }
    sink.finish()?;
    Ok(())
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)] // tests build fixtures in temporary folders
mod tests {
    use super::*;
    use crate::instagram::Handle;
    use crate::safe_fs;
    use arrow_array::{RecordBatch, UInt64Array};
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
