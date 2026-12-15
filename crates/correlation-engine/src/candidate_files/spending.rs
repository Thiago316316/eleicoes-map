//! A candidate's spending card (`docs/site_data.md` §5): what Meta says their own ads cost (ranges),
//! where and on which themes, who saw them, and the paid boosting they declared to the TSE.
//!
//! # What this file does, function by function
//!
//! 1. [`read_spending_totals`]: every candidate's sums, from the tables, one pass each.
//!    1. [`read_own_ad_money`]: each own ad's candidate, spend and impressions (`meta/ads`).
//!       - [`own_ad_money`]: one ad's, when it has both ranges.
//!    2. [`SpendingTotals::add_states`]: spend × the ad's impression share per state.
//!    3. [`SpendingTotals::add_audience`]: the ad's audience shares, weighted by its impressions.
//!    4. [`SpendingTotals::add_themes`]: the ad's spend under each of its themes (`engine/item_elements`).
//!    5. [`SpendingTotals::add_tse_boosting`]: the contracted boosting expenses (category 20420000).
//! 2. [`SpendingTotals::spending`]: one candidate's card; none without own ads and boosting.
//!    - [`whole_reais`]: a summed range, rounded to whole reais.
//!    - [`audience_shares`]: the audience as `[lower, upper]` shares.
//!
//! # Rules
//!
//! Only the candidate's own ads (step 12b), never mentions. Spend in another currency uses Meta's
//! estimate in reais. A range stays a range: lower bounds summed, upper bounds summed. The audience is
//! computed twice, each own_ad weighted by its lowest impressions, then by its highest (decided
//! 2026-12-10); the two results, smaller first. Delivery to no known state is left out of the states.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use anyhow::Result;
use serde::Serialize;
use tables::engine::{CandidateOwnAd, ElementKind, ItemElement, ItemKind};
use tables::meta::{AdDeliveryByRegion, AdDemographic, PoliticalAd};
use tables::tse::CampaignExpense;

/// The TSE's expense category for paid boosting ("Impulsionamento de conteúdos").
const BOOSTING_CATEGORY: u32 = 20_420_000;

/// The spending card.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Spending {
    pub meta_reais: [u64; 2],
    pub meta_reais_by_state: BTreeMap<String, [u64; 2]>,
    pub meta_reais_by_theme: BTreeMap<String, [u64; 2]>,
    pub tse_boosting_cents: Option<i64>,
    pub meta_audience: Option<BTreeMap<String, [f64; 2]>>,
}

/// One own ad's candidate, spend and impressions (ranges).
#[derive(Debug, Clone, Copy)]
struct OwnAdMoney {
    candidate_id: u64,
    spend: [u64; 2],
    impressions: [u64; 2],
}

/// One candidate's sums so far.
#[derive(Debug, Clone, Default)]
struct CandidateSums {
    meta_reais: [u64; 2],
    own_ads: usize,
    by_state: BTreeMap<String, [f64; 2]>,
    by_theme: BTreeMap<String, [u64; 2]>,
    audience: BTreeMap<String, [f64; 2]>,
    audience_weight: [f64; 2],
    tse_boosting_cents: Option<i64>,
}

/// Every candidate's sums.
#[derive(Debug, Default)]
pub struct SpendingTotals {
    by_candidate: HashMap<u64, CandidateSums>,
    /// The ads whose impressions are already in their candidate's audience weight.
    weighed_ads: HashSet<u64>,
}

/// Reads the ads, their delivery, audience and themes, and the TSE's expenses; a missing table stops
/// the run.
pub fn read_spending_totals(root: &Path, year: u16, own: &[CandidateOwnAd]) -> Result<SpendingTotals> {
    let money = read_own_ad_money(root, year, own)?;
    let mut totals = SpendingTotals::default();
    for own_ad in money.values() {
        let sums = totals.by_candidate.entry(own_ad.candidate_id).or_default();
        sums.own_ads += 1;
        sums.meta_reais = [
            sums.meta_reais[0] + own_ad.spend[0],
            sums.meta_reais[1] + own_ad.spend[1],
        ];
    }
    for batch in tables::read_batches::<AdDeliveryByRegion>(root, year)? {
        totals.add_states(&batch?, &money);
    }
    for batch in tables::read_batches::<AdDemographic>(root, year)? {
        totals.add_audience(&batch?, &money);
    }
    for batch in tables::read_batches::<ItemElement>(root, year)? {
        totals.add_themes(&batch?, &money);
    }
    for batch in tables::read_batches::<CampaignExpense>(root, year)? {
        totals.add_tse_boosting(&batch?);
    }
    Ok(totals)
}

/// Ad id → its candidate, spend and impressions, for the own ads that have a spend range.
fn read_own_ad_money(root: &Path, year: u16, own: &[CandidateOwnAd]) -> Result<HashMap<u64, OwnAdMoney>> {
    let owners: HashMap<u64, u64> = own
        .iter()
        .map(|own_ad| (own_ad.ad_id, own_ad.candidate_id))
        .collect();
    let mut money = HashMap::new();
    for batch in tables::read_batches::<PoliticalAd>(root, year)? {
        for political_ad in batch? {
            let Some(&candidate_id) = owners.get(&political_ad.ad_id) else {
                continue;
            };
            if let Some(own_ad) = own_ad_money(&political_ad, candidate_id) {
                money.insert(political_ad.ad_id, own_ad);
            }
        }
    }
    Ok(money)
}

/// The ad's spend (in reais, or Meta's estimate in reais) and impressions; none without a spend range.
/// Meta's open top band of impressions (1,000,000 or more, no upper bound) weighs its lower bound twice;
/// an ad without impressions weighs nothing in the audience. Before 14/12/2026 both left the ad out of every
/// sum: Lula's spend was R$ 7.5–10.8 mi instead of R$ 14.4–19.2 mi.
fn own_ad_money(political_ad: &PoliticalAd, candidate_id: u64) -> Option<OwnAdMoney> {
    let lower = political_ad
        .spend_lower_reais
        .or(political_ad.spend_lower_reais_estimated)?;
    let upper = political_ad
        .spend_upper_reais
        .or(political_ad.spend_upper_reais_estimated)?;
    let impressions_lower = political_ad.impressions_lower.unwrap_or(0);
    let impressions = [
        impressions_lower,
        political_ad.impressions_upper.unwrap_or(impressions_lower),
    ];
    Some(OwnAdMoney {
        candidate_id,
        spend: [lower, upper],
        impressions,
    })
}

impl SpendingTotals {
    /// Adds each row's share of its ad's spend to the ad's candidate, under the row's state.
    #[allow(clippy::cast_precision_loss)] // reais stay far below 2^52
    fn add_states(&mut self, rows: &[AdDeliveryByRegion], money: &HashMap<u64, OwnAdMoney>) {
        for row in rows {
            let (Some(own_ad), Some(state)) = (money.get(&row.ad_id), &row.state_abbreviation) else {
                continue;
            };
            let sums = self.by_candidate.entry(own_ad.candidate_id).or_default();
            let state_sum = sums.by_state.entry(state.clone()).or_default();
            state_sum[0] += own_ad.spend[0] as f64 * row.impression_share;
            state_sum[1] += own_ad.spend[1] as f64 * row.impression_share;
        }
    }

    /// Adds each row's share, weighted by its ad's lowest and highest impressions; each ad's
    /// impressions also join the candidate's total weight, once.
    #[allow(clippy::cast_precision_loss)] // impressions stay far below 2^52
    fn add_audience(&mut self, rows: &[AdDemographic], money: &HashMap<u64, OwnAdMoney>) {
        for row in rows {
            let Some(own_ad) = money.get(&row.ad_id) else {
                continue;
            };
            let sums = self.by_candidate.entry(own_ad.candidate_id).or_default();
            let weights = [own_ad.impressions[0] as f64, own_ad.impressions[1] as f64];
            let group = sums
                .audience
                .entry(format!("{}_{}", row.gender, row.age_range))
                .or_default();
            group[0] += row.impression_share * weights[0];
            group[1] += row.impression_share * weights[1];
            if self.weighed_ads.insert(row.ad_id) {
                sums.audience_weight[0] += weights[0];
                sums.audience_weight[1] += weights[1];
            }
        }
    }

    /// Adds each own ad's spend under each of its themes.
    fn add_themes(&mut self, rows: &[ItemElement], money: &HashMap<u64, OwnAdMoney>) {
        let themes = rows
            .iter()
            .filter(|row| row.item_kind == ItemKind::PoliticalAd && row.element_kind == ElementKind::Theme);
        for row in themes {
            let Some(own_ad) = money.get(&row.item_id) else {
                continue;
            };
            let sums = self.by_candidate.entry(own_ad.candidate_id).or_default();
            let theme_sum = sums.by_theme.entry(row.element.clone()).or_default();
            *theme_sum = [theme_sum[0] + own_ad.spend[0], theme_sum[1] + own_ad.spend[1]];
        }
    }

    /// Adds the boosting expenses of each row's candidate.
    fn add_tse_boosting(&mut self, rows: &[CampaignExpense]) {
        for row in rows
            .iter()
            .filter(|row| row.expense_category_code == BOOSTING_CATEGORY)
        {
            let sums = self.by_candidate.entry(row.candidate_id).or_default();
            *sums.tse_boosting_cents.get_or_insert(0) += row.contracted_amount_cents;
        }
    }

    /// The card of `candidate_id`; none when they have no own own_ad and no boosting expense.
    pub fn spending(&self, candidate_id: u64) -> Option<Spending> {
        let sums = self.by_candidate.get(&candidate_id)?;
        if sums.own_ads == 0 && sums.tse_boosting_cents.is_none() {
            return None;
        }
        Some(Spending {
            meta_reais: sums.meta_reais,
            meta_reais_by_state: sums
                .by_state
                .iter()
                .map(|(state, sum)| (state.clone(), whole_reais(*sum)))
                .collect(),
            meta_reais_by_theme: sums.by_theme.clone(),
            tse_boosting_cents: sums.tse_boosting_cents,
            meta_audience: audience_shares(sums),
        })
    }
}

/// A range of reais rounded to whole reais.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // sums of positive reais
fn whole_reais(sum: [f64; 2]) -> [u64; 2] {
    [sum[0].round() as u64, sum[1].round() as u64]
}

/// Each audience group's share of the views, `[smaller, larger]` of the two weightings, 4 decimals;
/// none without audience data.
fn audience_shares(sums: &CandidateSums) -> Option<BTreeMap<String, [f64; 2]>> {
    if sums.audience_weight[0] <= 0.0 || sums.audience_weight[1] <= 0.0 {
        return None;
    }
    let shares = sums.audience.iter().map(|(group, weighted)| {
        let by_lowest = weighted[0] / sums.audience_weight[0];
        let by_highest = weighted[1] / sums.audience_weight[1];
        let round = |share: f64| (share * 10_000.0).round() / 10_000.0;
        (
            group.clone(),
            [round(by_lowest.min(by_highest)), round(by_lowest.max(by_highest))],
        )
    });
    Some(shares.collect())
}
