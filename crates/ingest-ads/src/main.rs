//! ingest-ads: Meta's political ads, linked to TSE candidates (roadmap step 9).
//!
//! # What this file does, function by function
//!
//! 1. [`main`]: picks the command from the arguments.
//!    - [`read_fetch_arguments`]: the sample a `--sample <name>` asks for, and `--refresh`.
//! 2. [`fetch_sample`] (`ingest-ads fetch-sample`, step 9b, online): the sample race's linked
//!    pages → the Ad Library API ([`ad_library_api`]).
//!    - [`page_searches_of_sample`]: those pages, as searches.
//!      1. [`race_candidate_ids`]: the candidates of the sample's race.
//!         - [`race_candidates`]: their rows in `candidates`.
//!      2. [`linked_pages`]: the pages linked to them, each once.
//!      3. [`print_sample_pages`]: the sample and its pages.
//! 3. [`fetch_name_search`] (`ingest-ads fetch-name-search`, step 11c, online): each candidate's
//!    ballot name → the ads that mention it, from any page.
//!    - [`name_searches_of_sample`]: one search per candidate (see [`race_candidates`] above).
//! 4. [`link_report`] (`ingest-ads`, step 9d, offline): the Report → `candidate_advertisers` and
//!    `candidate_advertiser_spend_by_state` ([`report_files`], [`report_links`]).
//!    - [`write_ad_tables`] (step 9c): the saved API answers → the ad tables ([`ad_tables`]).
//!      - [`write_table`]: one table's rows → its Parquet file.
//!      - [`print_ad_tables_summary`]: ads linked, repeated, and regions with no state.
//!        - [`print_other_currencies`]: ads paid in another currency, by currency.
//!
//! # The three commands
//!
//! - `ingest-ads` (`just ingest-ads`), step 9d, offline: from the **Ad Library Report**
//!   1. find the newest Report ZIP in `data/raw/ads_report/` and extract it ([`report_files`]);
//!   2. link each (page, disclaimer) to a candidate by campaign CNPJ or by name
//!      ([`disclaimer_matching`]), using the TSE tables `ingest-tse` wrote;
//!   3. write the linked rows, national and per state, under `data/processed/meta/`.
//! - `ingest-ads fetch-sample` (`just fetch-ads-sample`), step 9b, online: the ads of the
//!   sample race's linked pages from the Ad Library API ([`ad_library_api`]), saved raw
//!   under `data/raw/meta/ads/`. Needs `META_ACCESS_TOKEN`.
//! - `ingest-ads fetch-name-search` (`just fetch-ads-name-search`), step 11c, online: the ads that
//!   mention the sample race's candidates by ballot name, from any page, saved raw the same way.
//!   Needs `META_ACCESS_TOKEN`. `ingest-ads` then writes them into the ad tables, and which
//!   candidate's name found each ad into `ad_name_search_results`.
//!
//! Both fetches take `--sample <name>`: `president_2026_round_2` (the default),
//! `governor_2026_round_2` (step 11g), or one per office for step 14
//! (`senator_2026_round_1_elected_and_runners_up`...; see `ad_library_api::samples`). Name search
//! only for president, governor and senator. A finished sample is refused unless `--refresh`
//! (fetch it all again).
//!
//! Security measures: see docs/security_risc_to_evaluate.md (#11 for privacy, rule 6 for the token).

mod ad_library_api;
mod ad_tables;
mod disclaimer_matching;
mod report_files;
mod report_links;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::path::Path;

use anyhow::{Result, bail};
use tables::meta::{
    AdDeliveryByRegion, AdDemographic, AdNameSearchResult, AdText, CandidateAdvertiser, PoliticalAd,
};
use tables::tse::Candidate;
use tables::{ParquetSink, Table};

use ad_library_api::{AdSearch, Sample};
use ad_tables::AdRows;
use disclaimer_matching::DisclaimerMatcher;

/// The election year of the TSE tables we read, and of the tables we write.
const ELECTION_YEAR: u16 = 2026;
const USAGE: &str = "usage: ingest-ads [fetch-sample | fetch-name-search] [--sample <name>] [--refresh]";

/// What a fetch command was asked: which sample, and whether to fetch a finished one again.
struct FetchArguments {
    sample: &'static Sample,
    refresh: bool,
}

/// `ingest-ads` links the Report; `ingest-ads fetch-sample` and `fetch-name-search` fetch from
/// the API.
fn main() -> Result<()> {
    let root = files::data_root()?;
    let arguments: Vec<String> = env::args().skip(1).collect();
    match arguments
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => link_report(&root),
        ["fetch-sample", fetch_arguments @ ..] => {
            fetch_sample(&root, &read_fetch_arguments(fetch_arguments)?)
        }
        ["fetch-name-search", fetch_arguments @ ..] => {
            fetch_name_search(&root, &read_fetch_arguments(fetch_arguments)?)
        }
        _ => bail!(USAGE),
    }
}

/// `[--sample <name>] [--refresh]` → that sample (the president's by default), and whether to
/// fetch it again if it is finished.
fn read_fetch_arguments(arguments: &[&str]) -> Result<FetchArguments> {
    let (refresh, sample_arguments) = match arguments {
        [sample_arguments @ .., "--refresh"] => (true, sample_arguments),
        sample_arguments => (false, sample_arguments),
    };
    let sample = match sample_arguments {
        [] => &ad_library_api::PRESIDENT_ROUND_2,
        ["--sample", name] => ad_library_api::sample_named(name)?,
        _ => bail!(USAGE),
    };
    Ok(FetchArguments { sample, refresh })
}

/// Step 9b on a sample's races: the pages linked to its candidates in
/// `candidate_advertisers`, fetched from the API.
fn fetch_sample(root: &Path, arguments: &FetchArguments) -> Result<()> {
    let searches = page_searches_of_sample(root, arguments.sample)?;
    ad_library_api::fetch_sample(root, arguments.sample, &searches, arguments.refresh)?;
    Ok(())
}

/// The pages linked to the sample's candidates, as searches; none stops the run.
fn page_searches_of_sample(root: &Path, sample: &Sample) -> Result<Vec<AdSearch>> {
    let race = race_candidate_ids(root, sample)?;
    let pages = linked_pages(root, &race)?;
    if pages.is_empty() {
        bail!("no linked pages for the sample race: run `just ingest-ads` first");
    }
    print_sample_pages(sample, race.len(), &pages);
    let page_ids: Vec<u64> = pages.iter().map(|(page_id, _)| *page_id).collect();
    Ok(ad_library_api::page_searches(&page_ids))
}

/// Step 11c on a sample's races: the ads that mention each candidate's ballot name, from any
/// page, fetched from the API into the sample's name search folder.
fn fetch_name_search(root: &Path, arguments: &FetchArguments) -> Result<()> {
    let sample = arguments.sample.name_search()?;
    let searches = name_searches_of_sample(root, &sample)?;
    ad_library_api::fetch_sample(root, &sample, &searches, arguments.refresh)?;
    Ok(())
}

/// One search per candidate of the name search sample (same races as its sample), by ballot name.
fn name_searches_of_sample(root: &Path, sample: &Sample) -> Result<Vec<AdSearch>> {
    let searches: Vec<AdSearch> = race_candidates(root, sample)?
        .into_iter()
        .map(|candidate| AdSearch::CandidateName {
            candidate_id: candidate.candidate_id,
            ballot_name: candidate.ballot_name,
        })
        .collect();
    println!(
        "{}: ads delivered {} to {} that name",
        sample.name, sample.delivery_date_min, sample.delivery_date_max
    );
    for search in &searches {
        if let AdSearch::CandidateName { ballot_name, .. } = search {
            println!("  {ballot_name:?}");
        }
    }
    Ok(searches)
}

/// The sample's candidates: its office, in its round, in every state, kept by its selection
/// (everyone, or the elected and the runners-up: `tables::race_selection`).
fn race_candidates(root: &Path, sample: &Sample) -> Result<Vec<Candidate>> {
    tables::race_selection::race_candidates(
        root,
        ELECTION_YEAR,
        sample.office_code,
        sample.round_number,
        sample.selection,
    )
}

/// The ids of the sample's candidates.
fn race_candidate_ids(root: &Path, sample: &Sample) -> Result<BTreeSet<u64>> {
    Ok(race_candidates(root, sample)?
        .into_iter()
        .map(|candidate| candidate.candidate_id)
        .collect())
}

/// (page id, page name) of every page linked to the race's candidates, each page once.
fn linked_pages(root: &Path, race: &BTreeSet<u64>) -> Result<Vec<(u64, String)>> {
    let mut pages: Vec<(u64, String)> = tables::read_all::<CandidateAdvertiser>(root, ELECTION_YEAR)?
        .into_iter()
        .filter(|advertiser| race.contains(&advertiser.candidate_id))
        .map(|advertiser| (advertiser.page_id, advertiser.page_name))
        .collect();
    pages.sort();
    pages.dedup_by_key(|(page_id, _)| *page_id);
    Ok(pages)
}

/// The sample, its counts and dates, then one line per page.
fn print_sample_pages(sample: &Sample, candidate_count: usize, pages: &[(u64, String)]) {
    println!(
        "{}: {candidate_count} candidates, {} pages, ads delivered {} to {}",
        sample.name,
        pages.len(),
        sample.delivery_date_min,
        sample.delivery_date_max
    );
    for (page_id, page_name) in pages {
        println!("  {page_id}  {page_name}");
    }
}

/// Step 9d: the Report's advertisers linked to candidates; then step 9c, the ads fetched
/// so far (step 9b), linked by the same rules.
fn link_report(root: &Path) -> Result<()> {
    let report = report_files::latest_report(root)?;
    println!(
        "Report {} (covers up to {})",
        report.path.display(),
        report.report_date
    );
    let csvs = report_files::extract_csvs(root, &report)?;
    let matcher = DisclaimerMatcher::new(report_links::campaign_candidates(root)?);
    let (mut advertisers, counts) =
        report_links::link_advertisers(&csvs.advertisers, &matcher, &report.report_date)?;
    let candidates_by_page = report_links::mark_shared_pages(&mut advertisers);
    report_links::sort_advertisers(&mut advertisers);
    write_table(root, &advertisers)?;
    report_links::write_state_spend(root, &csvs.regions, &advertisers, &report.report_date)?;
    report_links::print_summary(&counts, &advertisers, &candidates_by_page);
    write_ad_tables(root, &matcher)
}

/// The raw API answers of every sample → `ads`, `ad_delivery_by_region`, `ad_texts`,
/// `ad_demographics`, `ad_name_search_results`. Skipped (with a note) when nothing has been
/// fetched yet.
fn write_ad_tables(root: &Path, matcher: &DisclaimerMatcher) -> Result<()> {
    let samples = ad_tables::sample_folders(root)?;
    if samples.is_empty() {
        println!("no API answers in data/raw/meta/ads/ yet (just fetch-ads-sample): ad tables not written");
        return Ok(());
    }
    let rows = ad_tables::read_samples(&samples, matcher)?;
    write_table::<PoliticalAd>(root, &rows.ads)?;
    write_table::<AdDeliveryByRegion>(root, &rows.regions)?;
    write_table::<AdText>(root, &rows.texts)?;
    write_table::<AdDemographic>(root, &rows.demographics)?;
    write_table::<AdNameSearchResult>(root, &rows.name_search_results)?;
    print_ad_tables_summary(&rows, samples.len());
    Ok(())
}

/// Writes `rows` as the table `Row` of [`ELECTION_YEAR`].
fn write_table<Row: Table>(root: &Path, rows: &[Row]) -> Result<()> {
    let mut sink = ParquetSink::<Row>::for_table(root, ELECTION_YEAR)?;
    for row in rows {
        sink.push(row)?;
    }
    sink.finish()?;
    Ok(())
}

/// Ads linked and not, repeated ads, name search results, and the regions with no state.
fn print_ad_tables_summary(rows: &AdRows, sample_count: usize) {
    let linked = rows
        .ads
        .iter()
        .filter(|political_ad| political_ad.candidate_id.is_some())
        .count();
    println!(
        "{} ads from {sample_count} samples: {linked} linked to a candidate by their disclaimer, {} not; {} repeated ads skipped",
        rows.ads.len(),
        rows.ads.len() - linked,
        rows.repeated_ads
    );
    println!(
        "  found by a search for a candidate's name: {} (ad, candidate) pairs",
        rows.name_search_results.len()
    );
    print_other_currencies(&rows.ads_by_other_currency);
    for (region, ads) in &rows.regions_without_state {
        println!("  region without a state: {region:?} ({ads} ads)");
    }
}

/// Ads paid in another currency, by currency; their spend is only estimated in reais.
fn print_other_currencies(ads_by_currency: &BTreeMap<String, usize>) {
    let counts: Vec<String> = ads_by_currency
        .iter()
        .map(|(currency, ads)| format!("{currency} {ads}"))
        .collect();
    let listed = if counts.is_empty() {
        "none".to_owned()
    } else {
        counts.join(", ")
    };
    println!("  paid in another currency (spend estimated in reais, in separate columns): {listed}");
}

#[cfg(test)]
mod tests;
