//! Step 9d: the Report's advertisers linked to candidates, and what the summary says about it.
//!
//! # What this file does, function by function
//!
//! 1. [`campaign_candidates`]: every candidate, with the campaign CNPJ when there is one.
//!    - [`campaign_cnpj_by_candidate`]: the CNPJ each campaign used in its expenses.
//! 2. [`link_advertisers`]: the national CSV → the rows linked to a candidate, and the counts.
//!    - [`count_and_link`]: one row's match → counted, and the linked row if any.
//!      - [`candidate_advertiser`]: the linked row, with the spend range.
//! 3. [`mark_shared_pages`]: flags the pages shared by two or more candidates.
//! 4. [`sort_advertisers`]: the same order on every run.
//! 5. [`write_state_spend`]: the region CSVs → spend per state of the linked rows.
//!    - [`state_spend_row`]: one region row, if its (page, disclaimer) was linked.
//! 6. [`print_summary`]: a short check in the terminal.
//!    1. [`print_totals`]: rows, links, candidates, pages, spend.
//!    2. [`print_methods`]: rows linked by each method, and shared pages.
//!    3. [`print_problem_examples`]: homonyms, CNPJ/name disagreements, unlinked 2026 rows.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use anyhow::Result;
use tables::ParquetSink;
use tables::meta::{AdvertiserLinkMethod, CandidateAdvertiser, CandidateAdvertiserSpendByState};
use tables::tse::{CampaignExpense, Candidate};

use crate::ELECTION_YEAR;
use crate::disclaimer_matching::{CampaignCandidate, DisclaimerMatch, DisclaimerMatcher};
use crate::report_files::{self, AdvertiserCsvRow, RegionCsv, RegionCsvRow};

/// How many examples of each problem the summary prints.
const EXAMPLES: usize = 5;

/// Page id → the candidates linked to it.
pub type CandidatesByPage = HashMap<u64, BTreeSet<u64>>;

/// What the summary reports about the national file.
#[derive(Default)]
pub struct LinkCounts {
    rows: usize,
    by_method: HashMap<AdvertiserLinkMethod, usize>,
    homonyms: Vec<String>,
    cnpj_and_name_disagree: Vec<String>,
    /// Disclaimers that mention 2026 but link to no candidate: where to improve the rules.
    unlinked_with_2026: Vec<String>,
}

/// Every candidate's id, full name and office (from `candidates`), with the campaign
/// CNPJ when the campaign has filed expenses (from `campaign_expenses`).
pub fn campaign_candidates(root: &Path) -> Result<Vec<CampaignCandidate>> {
    let cnpj_by_candidate = campaign_cnpj_by_candidate(root)?;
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

/// The campaign CNPJ of each candidate with expenses (the first one read).
fn campaign_cnpj_by_candidate(root: &Path) -> Result<HashMap<u64, String>> {
    let mut cnpj_by_candidate = HashMap::new();
    for batch in tables::read_batches::<CampaignExpense>(root, ELECTION_YEAR)? {
        for expense in batch? {
            cnpj_by_candidate
                .entry(expense.candidate_id)
                .or_insert(expense.campaign_cnpj);
        }
    }
    Ok(cnpj_by_candidate)
}

/// Every row of the national CSV, matched: the linked ones as table rows, all of them counted.
pub fn link_advertisers(
    advertisers_csv: &Path,
    matcher: &DisclaimerMatcher,
    report_date: &str,
) -> Result<(Vec<CandidateAdvertiser>, LinkCounts)> {
    let mut counts = LinkCounts::default();
    let mut advertisers = Vec::new();
    for row in report_files::rows::<AdvertiserCsvRow>(advertisers_csv)? {
        let row = row?;
        counts.rows += 1;
        let disclaimer_match = matcher.match_disclaimer(&row.disclaimer);
        if let Some(advertiser) = count_and_link(&mut counts, row, disclaimer_match, report_date)? {
            advertisers.push(advertiser);
        }
    }
    Ok((advertisers, counts))
}

/// Counts the match by kind; a linked row also becomes a table row.
fn count_and_link(
    counts: &mut LinkCounts,
    row: AdvertiserCsvRow,
    disclaimer_match: DisclaimerMatch,
    report_date: &str,
) -> Result<Option<CandidateAdvertiser>> {
    match disclaimer_match {
        DisclaimerMatch::Linked {
            candidate_id,
            method,
            name_points_elsewhere,
        } => {
            *counts.by_method.entry(method).or_default() += 1;
            if name_points_elsewhere {
                counts.cnpj_and_name_disagree.push(row.disclaimer.clone());
            }
            return candidate_advertiser(row, candidate_id, method, report_date).map(Some);
        }
        DisclaimerMatch::Homonyms => counts.homonyms.push(row.disclaimer),
        DisclaimerMatch::NotLinked => {
            if row.disclaimer.contains("2026") {
                counts.unlinked_with_2026.push(row.disclaimer);
            }
        }
    }
    Ok(None)
}

/// The table row of a linked advertiser; whether its page is shared is set later.
fn candidate_advertiser(
    row: AdvertiserCsvRow,
    candidate_id: u64,
    method: AdvertiserLinkMethod,
    report_date: &str,
) -> Result<CandidateAdvertiser> {
    let spend = report_files::spend_range(&row.amount_spent)?;
    Ok(CandidateAdvertiser {
        candidate_id,
        page_id: row.page_id,
        page_name: row.page_name,
        disclaimer: row.disclaimer,
        link_method: method,
        page_shared_with_other_candidates: false,
        spend_lower_reais: spend.lower_reais,
        spend_upper_reais: spend.upper_reais,
        ad_count: row.ad_count,
        report_date: report_date.to_owned(),
    })
}

/// Sets `page_shared_with_other_candidates`, and returns the candidates of each page.
pub fn mark_shared_pages(advertisers: &mut [CandidateAdvertiser]) -> CandidatesByPage {
    let mut candidates_by_page = CandidatesByPage::new();
    for advertiser in advertisers.iter() {
        candidates_by_page
            .entry(advertiser.page_id)
            .or_default()
            .insert(advertiser.candidate_id);
    }
    for advertiser in advertisers.iter_mut() {
        advertiser.page_shared_with_other_candidates = candidates_by_page[&advertiser.page_id].len() > 1;
    }
    candidates_by_page
}

/// Same order on every run, so two runs on the same Report write the same file.
pub fn sort_advertisers(advertisers: &mut [CandidateAdvertiser]) {
    advertisers.sort_by(|first, second| {
        (first.candidate_id, first.page_id, &first.disclaimer).cmp(&(
            second.candidate_id,
            second.page_id,
            &second.disclaimer,
        ))
    });
}

/// The state files: only the (page, disclaimer) rows linked in the national file.
pub fn write_state_spend(
    root: &Path,
    regions: &[RegionCsv],
    advertisers: &[CandidateAdvertiser],
    report_date: &str,
) -> Result<()> {
    let candidate_by_advertiser: HashMap<(u64, &str), u64> = advertisers
        .iter()
        .map(|advertiser| {
            (
                (advertiser.page_id, advertiser.disclaimer.as_str()),
                advertiser.candidate_id,
            )
        })
        .collect();
    let mut sink = ParquetSink::<CandidateAdvertiserSpendByState>::for_table(root, ELECTION_YEAR)?;
    for (state, path) in regions {
        for row in report_files::rows::<RegionCsvRow>(path)? {
            if let Some(spend) = state_spend_row(row?, *state, &candidate_by_advertiser, report_date)? {
                sink.push(&spend)?;
            }
        }
    }
    sink.finish()?;
    Ok(())
}

/// One region row as a table row, or `None` when its (page, disclaimer) wasn't linked.
fn state_spend_row(
    row: RegionCsvRow,
    state: Option<&str>,
    candidate_by_advertiser: &HashMap<(u64, &str), u64>,
    report_date: &str,
) -> Result<Option<CandidateAdvertiserSpendByState>> {
    let Some(&candidate_id) = candidate_by_advertiser.get(&(row.page_id, row.disclaimer.as_str())) else {
        return Ok(None);
    };
    let spend = report_files::spend_range(&row.amount_spent)?;
    Ok(Some(CandidateAdvertiserSpendByState {
        candidate_id,
        page_id: row.page_id,
        disclaimer: row.disclaimer,
        state_abbreviation: state.map(str::to_owned),
        spend_lower_reais: spend.lower_reais,
        spend_upper_reais: spend.upper_reais,
        report_date: report_date.to_owned(),
    }))
}

/// A short check in the terminal; detailed questions go to DuckDB (`just check report ads`).
pub fn print_summary(
    counts: &LinkCounts,
    advertisers: &[CandidateAdvertiser],
    candidates_by_page: &CandidatesByPage,
) {
    print_totals(counts, advertisers, candidates_by_page);
    print_methods(counts, candidates_by_page);
    print_problem_examples(counts);
}

/// `N advertiser rows; M linked to C candidates on P pages, R$ lower–upper`.
fn print_totals(
    counts: &LinkCounts,
    advertisers: &[CandidateAdvertiser],
    candidates_by_page: &CandidatesByPage,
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
}

/// The rows linked by each method, and how many pages two or more candidates share.
fn print_methods(counts: &LinkCounts, candidates_by_page: &CandidatesByPage) {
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
}

/// Each kind of problem: how many, and the first [`EXAMPLES`] disclaimers.
fn print_problem_examples(counts: &LinkCounts) {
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
