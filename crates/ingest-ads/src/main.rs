//! ingest-ads: Meta's political ads, linked to TSE candidates (roadmap step 9).
//!
//! Two commands:
//!
//! - `ingest-ads` (`just ingest-ads`), step 9d, offline: from the **Ad Library Report**
//!   1. find the newest Report ZIP in `data/raw/ads_report/` and extract it ([`report_files`]);
//!   2. link each (page, disclaimer) to a candidate by campaign CNPJ or by name
//!      ([`disclaimer_matching`]), using the TSE tables `ingest-tse` wrote;
//!   3. write the linked rows, national and per state, under `data/processed/meta/`.
//! - `ingest-ads fetch-sample` (`just fetch-ads-sample`), step 9b, online: the ads of the
//!   sample race's linked pages from the Ad Library API ([`ad_library_api`]), saved raw
//!   under `data/raw/meta/ads/`. Needs `META_ACCESS_TOKEN`.
//!
//! Security measures: see docs/security_risc_to_evaluate.md (#11 for privacy, rule 6 for the token).

mod ad_library_api;
mod ad_tables;
mod disclaimer_matching;
mod report_files;

use std::collections::{BTreeSet, HashMap};
use std::env;
use std::path::Path;

use anyhow::{Result, bail};
use tables::ParquetSink;
use tables::meta::{
    AdDeliveryByRegion, AdDemographic, AdText, AdvertiserLinkMethod, CandidateAdvertiser,
    CandidateAdvertiserSpendByState, PoliticalAd,
};
use tables::tse::{CampaignExpense, Candidate};

use disclaimer_matching::{CampaignCandidate, DisclaimerMatch, DisclaimerMatcher};
use report_files::{AdvertiserCsvRow, RegionCsvRow};

/// The election year of the TSE tables we read, and of the tables we write.
const ELECTION_YEAR: u16 = 2026;
/// How many examples of each problem the summary prints.
const EXAMPLES: usize = 5;
/// `office_code` of the president (see `tables::tse::Candidate`).
const PRESIDENT_OFFICE: u8 = 1;

/// What the summary reports about the national file.
#[derive(Default)]
struct LinkCounts {
    rows: usize,
    by_method: HashMap<AdvertiserLinkMethod, usize>,
    homonyms: Vec<String>,
    cnpj_and_name_disagree: Vec<String>,
    /// Disclaimers that mention 2026 but link to no candidate: where to improve the rules.
    unlinked_with_2026: Vec<String>,
}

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
        ["fetch-sample"] => fetch_sample(&root),
        _ => bail!("usage: ingest-ads [fetch-sample]"),
    }
}

/// Step 9b on the sample race (president, 2nd round): the pages linked to its
/// candidates in `candidate_advertisers`, fetched from the API.
fn fetch_sample(root: &Path) -> Result<()> {
    let sample = ad_library_api::PRESIDENT_ROUND_2;
    let race: BTreeSet<u64> = tables::read_all::<Candidate>(root, ELECTION_YEAR)?
        .into_iter()
        .filter(|candidate| candidate.office_code == PRESIDENT_OFFICE && candidate.round_number == 2)
        .map(|candidate| candidate.candidate_id)
        .collect();
    let mut pages: Vec<(u64, String)> = tables::read_all::<CandidateAdvertiser>(root, ELECTION_YEAR)?
        .into_iter()
        .filter(|advertiser| race.contains(&advertiser.candidate_id))
        .map(|advertiser| (advertiser.page_id, advertiser.page_name))
        .collect();
    pages.sort();
    pages.dedup_by_key(|(page_id, _)| *page_id);
    if pages.is_empty() {
        bail!("no linked pages for the sample race: run `just ingest-ads` first");
    }
    println!(
        "{}: {} candidates, {} pages, ads delivered {} to {}",
        sample.name,
        race.len(),
        pages.len(),
        sample.delivery_date_min,
        sample.delivery_date_max
    );
    for (page_id, page_name) in &pages {
        println!("  {page_id}  {page_name}");
    }
    let page_ids: Vec<u64> = pages.iter().map(|(page_id, _)| *page_id).collect();
    ad_library_api::fetch_sample(root, &sample, &page_ids)?;
    Ok(())
}

/// Step 9d: the Report's advertisers linked to candidates.
fn link_report(root: &Path) -> Result<()> {
    let root = root.to_owned();
    let report = report_files::latest_report(&root)?;
    println!(
        "Report {} (covers up to {})",
        report.path.display(),
        report.report_date
    );
    let csvs = report_files::extract_csvs(&root, &report)?;
    let matcher = DisclaimerMatcher::new(campaign_candidates(&root)?);

    // National file: link, then mark the pages shared by two or more candidates.
    let mut counts = LinkCounts::default();
    let mut advertisers = Vec::new();
    for row in report_files::rows::<AdvertiserCsvRow>(&csvs.advertisers)? {
        let row = row?;
        counts.rows += 1;
        match matcher.match_disclaimer(&row.disclaimer) {
            DisclaimerMatch::Linked {
                candidate_id,
                method,
                name_points_elsewhere,
            } => {
                *counts.by_method.entry(method).or_default() += 1;
                if name_points_elsewhere {
                    counts.cnpj_and_name_disagree.push(row.disclaimer.clone());
                }
                let spend = report_files::spend_range(&row.amount_spent)?;
                advertisers.push(CandidateAdvertiser {
                    candidate_id,
                    page_id: row.page_id,
                    page_name: row.page_name,
                    disclaimer: row.disclaimer,
                    link_method: method,
                    page_shared_with_other_candidates: false,
                    spend_lower_reais: spend.lower_reais,
                    spend_upper_reais: spend.upper_reais,
                    ad_count: row.ad_count,
                    report_date: report.report_date.clone(),
                });
            }
            DisclaimerMatch::Homonyms => counts.homonyms.push(row.disclaimer),
            DisclaimerMatch::NotLinked => {
                if row.disclaimer.contains("2026") {
                    counts.unlinked_with_2026.push(row.disclaimer);
                }
            }
        }
    }
    let mut candidates_by_page: HashMap<u64, BTreeSet<u64>> = HashMap::new();
    for advertiser in &advertisers {
        candidates_by_page
            .entry(advertiser.page_id)
            .or_default()
            .insert(advertiser.candidate_id);
    }
    for advertiser in &mut advertisers {
        advertiser.page_shared_with_other_candidates = candidates_by_page[&advertiser.page_id].len() > 1;
    }
    // Same order on every run, so two runs on the same Report write the same file.
    advertisers.sort_by(|first, second| {
        (first.candidate_id, first.page_id, &first.disclaimer).cmp(&(
            second.candidate_id,
            second.page_id,
            &second.disclaimer,
        ))
    });
    let mut sink = ParquetSink::<CandidateAdvertiser>::for_table(&root, ELECTION_YEAR)?;
    for advertiser in &advertisers {
        sink.push(advertiser)?;
    }
    sink.finish()?;

    // State files: keep only the (page, disclaimer) rows linked above.
    let candidate_by_advertiser: HashMap<(u64, &str), u64> = advertisers
        .iter()
        .map(|advertiser| {
            (
                (advertiser.page_id, advertiser.disclaimer.as_str()),
                advertiser.candidate_id,
            )
        })
        .collect();
    let mut sink = ParquetSink::<CandidateAdvertiserSpendByState>::for_table(&root, ELECTION_YEAR)?;
    for (state, path) in &csvs.regions {
        for row in report_files::rows::<RegionCsvRow>(path)? {
            let row = row?;
            let Some(&candidate_id) = candidate_by_advertiser.get(&(row.page_id, row.disclaimer.as_str()))
            else {
                continue;
            };
            let spend = report_files::spend_range(&row.amount_spent)?;
            sink.push(&CandidateAdvertiserSpendByState {
                candidate_id,
                page_id: row.page_id,
                disclaimer: row.disclaimer,
                state_abbreviation: state.map(str::to_owned),
                spend_lower_reais: spend.lower_reais,
                spend_upper_reais: spend.upper_reais,
                report_date: report.report_date.clone(),
            })?;
        }
    }
    sink.finish()?;

    print_summary(&counts, &advertisers, &candidates_by_page);

    // Step 9c: the ads fetched so far (step 9b), linked by the same rules.
    write_ad_tables(&root, &matcher)?;
    Ok(())
}

/// The raw API answers of every sample → `ads`, `ad_delivery_by_region`, `ad_demographics`.
/// Skipped (with a note) when nothing has been fetched yet.
fn write_ad_tables(root: &Path, matcher: &DisclaimerMatcher) -> Result<()> {
    let samples = ad_tables::sample_folders(root)?;
    if samples.is_empty() {
        println!("no API answers in data/raw/meta/ads/ yet (just fetch-ads-sample): ad tables not written");
        return Ok(());
    }
    let rows = ad_tables::read_samples(&samples, matcher)?;
    let mut sink = ParquetSink::<PoliticalAd>::for_table(root, ELECTION_YEAR)?;
    for political_ad in &rows.ads {
        sink.push(political_ad)?;
    }
    sink.finish()?;
    let mut sink = ParquetSink::<AdDeliveryByRegion>::for_table(root, ELECTION_YEAR)?;
    for region in &rows.regions {
        sink.push(region)?;
    }
    sink.finish()?;
    let mut sink = ParquetSink::<AdText>::for_table(root, ELECTION_YEAR)?;
    for ad_text in &rows.texts {
        sink.push(ad_text)?;
    }
    sink.finish()?;
    let mut sink = ParquetSink::<AdDemographic>::for_table(root, ELECTION_YEAR)?;
    for demographic in &rows.demographics {
        sink.push(demographic)?;
    }
    sink.finish()?;

    let linked = rows
        .ads
        .iter()
        .filter(|political_ad| political_ad.candidate_id.is_some())
        .count();
    println!(
        "{} ads from {} samples: {linked} linked to a candidate by their disclaimer, {} not; {} repeated ads skipped",
        rows.ads.len(),
        samples.len(),
        rows.ads.len() - linked,
        rows.repeated_ads
    );
    for (region, ads) in &rows.regions_without_state {
        println!("  region without a state: {region:?} ({ads} ads)");
    }
    Ok(())
}

/// Every candidate's id, full name and office (from `candidates`), with the campaign
/// CNPJ when the campaign has filed expenses (from `campaign_expenses`).
fn campaign_candidates(root: &Path) -> Result<Vec<CampaignCandidate>> {
    let mut cnpj_by_candidate: HashMap<u64, String> = HashMap::new();
    for batch in tables::read_batches::<CampaignExpense>(root, ELECTION_YEAR)? {
        for expense in batch? {
            cnpj_by_candidate
                .entry(expense.candidate_id)
                .or_insert(expense.campaign_cnpj);
        }
    }
    Ok(tables::read_all::<Candidate>(root, ELECTION_YEAR)?
        .into_iter()
        .map(|candidate| CampaignCandidate {
            campaign_cnpj: cnpj_by_candidate.get(&candidate.candidate_id).cloned(),
            candidate_id: candidate.candidate_id,
            full_name: candidate.candidate_name,
            office_code: candidate.office_code,
        })
        .collect())
}

/// A short check in the terminal; detailed questions go to DuckDB (`just check report ads`).
fn print_summary(
    counts: &LinkCounts,
    advertisers: &[CandidateAdvertiser],
    candidates_by_page: &HashMap<u64, BTreeSet<u64>>,
) {
    let linked_candidates: BTreeSet<u64> = advertisers
        .iter()
        .map(|advertiser| advertiser.candidate_id)
        .collect();
    let lower: u64 = advertisers
        .iter()
        .map(|advertiser| advertiser.spend_lower_reais)
        .sum();
    let upper: u64 = advertisers
        .iter()
        .map(|advertiser| advertiser.spend_upper_reais)
        .sum();
    println!(
        "{} advertiser rows; {} linked to {} candidates on {} pages, R$ {lower}–{upper}",
        counts.rows,
        advertisers.len(),
        linked_candidates.len(),
        candidates_by_page.len()
    );
    let mut methods: Vec<_> = counts.by_method.iter().collect();
    methods.sort();
    for (method, rows) in methods {
        println!("  {method:?}: {rows}");
    }
    let shared_pages = candidates_by_page
        .values()
        .filter(|candidates| candidates.len() > 1)
        .count();
    println!("  pages shared by two or more candidates: {shared_pages}");
    for (label, disclaimers) in [
        (
            "homonyms the office doesn't separate (not linked)",
            &counts.homonyms,
        ),
        (
            "CNPJ and name point to different candidates (CNPJ used)",
            &counts.cnpj_and_name_disagree,
        ),
        ("mention 2026 but not linked", &counts.unlinked_with_2026),
    ] {
        println!("  {label}: {}", disclaimers.len());
        for disclaimer in disclaimers.iter().take(EXAMPLES) {
            println!("      {disclaimer:?}");
        }
    }
}
