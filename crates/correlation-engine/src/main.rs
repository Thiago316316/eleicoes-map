//! correlation-engine: the engine's offline steps (roadmap 12b–12f, 13a and 13c's settings), from the tables in
//! `data/processed/` to what each candidate's page shows. No network: every input is a table the
//! ingest crates already wrote, plus the hand-written lists in `config/`. Everything the site gets is
//! written under `data/processed/engine/site/`, which `build-site` copies (step 13a).
//!
//! # What this file does, function by function
//!
//! 1. [`main`]: the data folder and [`themes_file`], then [`run_engine`].
//! 2. [`run_engine`]: the steps in order; returns how many rows each wrote.
//!    1. [`link_ads`]: step 12b, which ads are a candidate's own and which only mention them.
//!       1. [`link_inputs::read_link_inputs`]: the ads, pages, hits, texts and ballot names.
//!       2. [`links::own_ads`]: each ad that is one candidate's own.
//!       3. [`links::mentions`]: each name search hit that only mentions the candidate.
//!       4. [`write_table`]: the rows → `engine/candidate_own_ads` and `engine/candidate_mentions`.
//!       5. [`print_link_counts`]: own ads per link method, and the mentions.
//!    2. [`theme_lists::read_theme_lists`]: the terms of `config/themes.toml`, checked.
//!    3. [`find_elements`]: step 12c, what each post and ad has → `engine/item_elements`.
//!       1. [`chosen_ads`]: the own ads and the mentions of step 12b.
//!       2. [`item_texts::read_post_texts`] and [`item_texts::read_ad_texts`]: what to search.
//!       3. [`write_item_elements`]: each item's elements ([`elements::ElementFinder`]) → the table.
//!       4. [`print_element_counts`]: rows per element kind, and items with a theme.
//!    4. [`candidate_files::read_election_results`]: the candidates and their votes, for 12d and 12e.
//!    5. [`candidate_files::write_candidate_files`]: step 12d, one file per candidate, and step 13a,
//!       its site copy (texts cut, the most seen mentions only).
//!    6. [`map_files::write_map_files`]: step 12e, one map file per office and round.
//!    7. [`search_index::write_search_index`]: step 12f, every candidate for the search box.
//!    8. [`site_themes::write_site_themes`]: step 13a, the themes, bubbles and terms the site shows.
//!    9. [`site_settings::write_site_settings`]: step 13c, the growth curve, periods and data dates.

mod candidate_files;
mod elements;
mod item_texts;
mod link_inputs;
mod links;
mod map_files;
mod search_index;
mod site_settings;
mod site_texts;
mod site_themes;
mod theme_lists;

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::Result;
use tables::engine::{CandidateMention, CandidateOwnAd, ElementKind, ItemElement};
use tables::{ParquetSink, Table};

use crate::elements::ElementFinder;
use crate::item_texts::ItemTexts;
use crate::theme_lists::ThemeTerm;

const ELECTION_YEAR: u16 = 2026;

/// Rows written by each step.
#[derive(Debug, Clone, PartialEq, Eq)]
struct EngineCounts {
    own_ads: usize,
    mentions: usize,
    item_elements: usize,
    candidate_files: usize,
    map_files: usize,
    search_entries: usize,
    theme_terms: usize,
    data_dates: site_settings::DataDates,
}

/// Step 12b's results, which step 12c reads.
struct AdLinks {
    own: Vec<CandidateOwnAd>,
    mentions: Vec<CandidateMention>,
}

/// Every step on the data folder.
fn main() -> Result<()> {
    run_engine(&files::data_root()?, ELECTION_YEAR, &themes_file())?;
    Ok(())
}

/// `config/themes.toml` of the workspace (this crate is `<workspace>/crates/correlation-engine`).
fn themes_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/themes.toml")
}

/// Steps 12b to 12f, 13a and 13c's settings on the tables of `year`; a missing table or a bad themes file stops the run.
fn run_engine(root: &Path, year: u16, themes_file: &Path) -> Result<EngineCounts> {
    let links = link_ads(root, year)?;
    let terms = theme_lists::read_theme_lists(themes_file)?;
    let item_elements = find_elements(root, year, &terms, &links)?;
    let results = candidate_files::read_election_results(root, year)?;
    let ad_links = (links.own.as_slice(), links.mentions.as_slice());
    let candidate_files = candidate_files::write_candidate_files((root, year), &results, ad_links, &terms)?;
    let map_files = map_files::write_map_files(root, &results)?;
    let search_entries = search_index::write_search_index(root, &results)?;
    let theme_terms = site_themes::write_site_themes(root, themes_file, &terms)?;
    let data_dates = site_settings::write_site_settings(root, year)?;
    Ok(EngineCounts {
        own_ads: links.own.len(),
        mentions: links.mentions.len(),
        item_elements,
        candidate_files,
        map_files,
        search_entries,
        theme_terms,
        data_dates,
    })
}

/// Reads the tables of `year`, links the ads, writes both tables.
fn link_ads(root: &Path, year: u16) -> Result<AdLinks> {
    let inputs = link_inputs::read_link_inputs(root, year)?;
    let own = links::own_ads(&inputs.ads, &inputs.advertiser_pages);
    let mentions = links::mentions(&inputs.hits, &own, &inputs.visible_texts, &inputs.ballot_names);
    write_table(root, year, &own)?;
    write_table(root, year, &mentions)?;
    print_link_counts(&own, &mentions);
    Ok(AdLinks { own, mentions })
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

/// Reads the items' texts, writes each item's elements of `terms`; returns how many rows.
fn find_elements(root: &Path, year: u16, terms: &[ThemeTerm], links: &AdLinks) -> Result<usize> {
    let mut items = item_texts::read_post_texts(root, year)?;
    items.extend(item_texts::read_ad_texts(root, year, &chosen_ads(links))?);
    let finder = ElementFinder::new(terms);
    let rows_by_kind = write_item_elements(root, year, &finder, &items)?;
    print_element_counts(&rows_by_kind, &items);
    Ok(rows_by_kind.values().map(|(rows, _)| rows).sum())
}

/// The ads step 12c reads: every own ad and every mention.
fn chosen_ads(links: &AdLinks) -> HashSet<u64> {
    let own = links.own.iter().map(|own_ad| own_ad.ad_id);
    own.chain(links.mentions.iter().map(|mention| mention.ad_id))
        .collect()
}

/// Writes the elements of every item, one item at a time; returns, per element kind, (rows, items).
fn write_item_elements(
    root: &Path,
    year: u16,
    finder: &ElementFinder,
    items: &[ItemTexts],
) -> Result<BTreeMap<ElementKind, (usize, usize)>> {
    let mut sink = ParquetSink::<ItemElement>::for_table(root, year)?;
    let mut rows_by_kind: BTreeMap<ElementKind, (usize, usize)> = BTreeMap::new();
    for item in items {
        let rows = finder.item_elements((item.item_kind, item.item_id), &item.texts, item.format);
        let kinds: HashSet<ElementKind> = rows.iter().map(|row| row.element_kind).collect();
        for row in &rows {
            rows_by_kind.entry(row.element_kind).or_default().0 += 1;
            sink.push(row)?;
        }
        for element_kind in kinds {
            rows_by_kind.entry(element_kind).or_default().1 += 1;
        }
    }
    sink.finish()?;
    Ok(rows_by_kind)
}

/// The items read, then one line per element kind: rows, and items that have one.
fn print_element_counts(rows_by_kind: &BTreeMap<ElementKind, (usize, usize)>, items: &[ItemTexts]) {
    let posts = items.iter().filter(|item| item.format.is_some()).count();
    println!(
        "items: {} ({posts} posts, {} ads with texts)",
        items.len(),
        items.len() - posts
    );
    for (element_kind, (rows, items_with_it)) in rows_by_kind {
        println!("  {element_kind:?}: {rows} rows, in {items_with_it} items");
    }
}

#[cfg(test)]
mod tests;
