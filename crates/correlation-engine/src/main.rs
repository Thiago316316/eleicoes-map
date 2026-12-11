//! correlation-engine: the engine's offline steps (roadmap 12b–12f), from the tables in
//! `data/processed/` to what each candidate's page shows. No network: every input is a table the
//! ingest crates already wrote. So far: step 12b, the links.
//!
//! # What this file does, function by function
//!
//! 1. [`main`]: the data folder, then [`link_ads`].
//! 2. [`link_ads`]: step 12b; returns how many own ads and mentions were written.
//!    1. [`link_inputs::read_link_inputs`]: the ads, pages, hits, texts and ballot names.
//!    2. [`links::own_ads`]: each ad that is one candidate's own.
//!    3. [`links::mentions`]: each name search hit that only mentions the candidate.
//!    4. [`write_table`]: the rows → `engine/candidate_own_ads` and `engine/candidate_mentions`.
//!    5. [`print_link_counts`]: own ads per link method, and the mentions.

mod link_inputs;
mod links;

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use tables::engine::{CandidateMention, CandidateOwnAd};
use tables::{ParquetSink, Table};

const ELECTION_YEAR: u16 = 2026;

/// Step 12b on the data folder.
fn main() -> Result<()> {
    link_ads(&files::data_root()?, ELECTION_YEAR)?;
    Ok(())
}

/// Reads the tables of `year`, links the ads, writes both tables; returns (own ads, mentions).
fn link_ads(root: &Path, year: u16) -> Result<(usize, usize)> {
    let inputs = link_inputs::read_link_inputs(root, year)?;
    let own = links::own_ads(&inputs.ads, &inputs.advertiser_pages);
    let mentions = links::mentions(&inputs.hits, &own, &inputs.visible_texts, &inputs.ballot_names);
    write_table(root, year, &own)?;
    write_table(root, year, &mentions)?;
    print_link_counts(&own, &mentions);
    Ok((own.len(), mentions.len()))
}

/// Writes every row to the table's file for `year`.
fn write_table<Row: Table>(root: &Path, year: u16, rows: &[Row]) -> Result<()> {
    let mut sink = ParquetSink::<Row>::for_table(root, year)?;
    for row in rows {
        sink.push(row)?;
    }
    sink.finish()?;
    Ok(())
}

/// One line per link method with its own ads, then the mentions.
fn print_link_counts(own: &[CandidateOwnAd], mentions: &[CandidateMention]) {
    let mut by_method: BTreeMap<String, usize> = BTreeMap::new();
    for own_ad in own {
        *by_method.entry(format!("{:?}", own_ad.link_method)).or_default() += 1;
    }
    println!("own ads: {}", own.len());
    for (link_method, count) in by_method {
        println!("  {link_method}: {count}");
    }
    let by_a_candidate = mentions
        .iter()
        .filter(|mention| mention.by_candidate_id.is_some())
        .count();
    println!(
        "mentions: {} ({by_a_candidate} by another candidate)",
        mentions.len()
    );
}

#[cfg(test)]
mod tests;
