//! Step 5: the two Instagram tables (their structs are in `tables::tse`).
//!
//! - `rede_social_candidato_<year>.parquet`: every declared link plus the
//!   step 4 outcome for it (`ig_outcome`). One row per CSV row.
//! - `instagram_usernames_<year>.parquet`: one row per (candidate, username),
//!   with how it was found. This is the input for the Instagram phase.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use tables::ParquetSink;
use tables::tse::{LinkRow, UsernameRow};

use crate::instagram::Extraction;
use crate::rede_social::RedeSocial;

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
    year: u16,
    rows: &[RedeSocial],
    extractions: &[Extraction],
) -> Result<()> {
    let mut sink = ParquetSink::<LinkRow>::for_table(root, year)?;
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
pub fn write_usernames(root: &Path, year: u16, rows: &[UsernameRow]) -> Result<()> {
    let mut sink = ParquetSink::<UsernameRow>::for_table(root, year)?;
    for row in rows {
        sink.push(row)?;
    }
    sink.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instagram::{Handle, Source};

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
        let rows = [link(280002554490, 1, "instagram.com/ana")];
        let ex = [found("ana", Source::Link)];
        let expected = usernames(&rows, &ex);

        write_usernames(&root, 2026, &expected).unwrap();
        assert_eq!(tables::read_all::<UsernameRow>(&root, 2026).unwrap(), expected);
    }
}
