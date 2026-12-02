//! Step 5: the two Instagram tables (their structs are in `tables::tse`).
//!
//! # What this file does, function by function
//!
//! 1. [`usernames`]: the step 4 results → one row per (candidate, username).
//! 2. [`write_social_links`]: every declared link, with its step 4 outcome.
//! 3. [`write_usernames`]: the (candidate, username) table.
//!
//! - `declared_social_links_<year>.parquet`: every declared link plus the
//!   step 4 outcome for it (`instagram_outcome`). One row per CSV row.
//! - `instagram_usernames_<year>.parquet`: one row per (candidate, username),
//!   with how it was found. This is the input for the Instagram phase.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use tables::ParquetSink;
use tables::tse::{DeclaredSocialLink, InstagramUsername};

use crate::instagram::Extraction;
use crate::social_network_csv::SocialNetworkCsvRow;

/// Collapses the per-link results into one row per (candidate, username).
/// A username declared twice by the same candidate keeps its most certain
/// source and its earliest position. Sorted by candidate, then username.
pub fn usernames(links: &[SocialNetworkCsvRow], extractions: &[Extraction]) -> Vec<InstagramUsername> {
    let mut by_candidate_and_username: BTreeMap<(u64, String), InstagramUsername> = BTreeMap::new();
    for (link, extraction) in links.iter().zip(extractions) {
        let Extraction::Found(handles) = extraction else {
            continue;
        };
        for handle in handles {
            by_candidate_and_username
                .entry((link.candidate_id, handle.username.clone()))
                .and_modify(|existing| {
                    existing.source = existing.source.min(handle.source);
                    existing.declared_link_order = existing.declared_link_order.min(link.declared_link_order);
                })
                .or_insert_with(|| InstagramUsername {
                    candidate_id: link.candidate_id,
                    state_abbreviation: link.state_abbreviation.clone(),
                    username: handle.username.clone(),
                    source: handle.source,
                    declared_link_order: link.declared_link_order,
                });
        }
    }
    by_candidate_and_username.into_values().collect()
}

/// Writes every link with its step 4 outcome.
pub fn write_social_links(
    root: &Path,
    year: u16,
    links: &[SocialNetworkCsvRow],
    extractions: &[Extraction],
) -> Result<()> {
    let mut sink = ParquetSink::<DeclaredSocialLink>::for_table(root, year)?;
    for (link, extraction) in links.iter().zip(extractions) {
        sink.push(&DeclaredSocialLink {
            election_year: link.election_year,
            state_abbreviation: link.state_abbreviation.clone(),
            election_code: link.election_code,
            candidate_id: link.candidate_id,
            declared_link_order: link.declared_link_order,
            declared_url: link.declared_url.clone(),
            instagram_outcome: extraction.label().to_owned(),
        })?;
    }
    sink.finish()?;
    Ok(())
}

/// Writes the (candidate, username) table.
pub fn write_usernames(root: &Path, year: u16, usernames: &[InstagramUsername]) -> Result<()> {
    let mut sink = ParquetSink::<InstagramUsername>::for_table(root, year)?;
    for username in usernames {
        sink.push(username)?;
    }
    sink.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instagram::{Handle, UsernameSource};

    fn link(candidate_id: u64, declared_link_order: u16, url: &str) -> SocialNetworkCsvRow {
        SocialNetworkCsvRow {
            election_year: 2026,
            state_abbreviation: "SP".into(),
            election_code: 6259,
            candidate_id,
            declared_link_order,
            declared_url: url.into(),
        }
    }

    fn found(username: &str, source: UsernameSource) -> Extraction {
        Extraction::Found(vec![Handle {
            username: username.into(),
            source,
        }])
    }

    #[test]
    fn same_username_twice_keeps_best_source_and_first_position() {
        let links = [
            link(1, 3, "@ana"),
            link(1, 5, "instagram.com/ana"),
            link(2, 1, "x"),
        ];
        let extractions = [
            found("ana", UsernameSource::BareAt),
            found("ana", UsernameSource::Link),
            Extraction::NotInstagram,
        ];
        let result = usernames(&links, &extractions);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].source, UsernameSource::Link);
        assert_eq!(result[0].declared_link_order, 3);
    }

    #[test]
    fn written_file_reads_back_with_same_rows() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let links = [link(280002554490, 1, "instagram.com/ana")];
        let extractions = [found("ana", UsernameSource::Link)];
        let expected = usernames(&links, &extractions);

        write_usernames(&root, 2026, &expected).unwrap();
        assert_eq!(
            tables::read_all::<InstagramUsername>(&root, 2026).unwrap(),
            expected
        );
    }
}
