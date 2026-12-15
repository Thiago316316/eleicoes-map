//! The spending test, and its tables: Lula's two own ads, their delivery and audience, and the TSE's
//! boosting expenses.
//!
//! # What this file does, function by function
//!
//! 1. [`write_money_tables`]: those tables, in a test's data folder.
//!    - [`lula_ads`]: the two ads.
//!    - [`delivery`]: an ad's share of impressions in a state.
//!    - [`audience`]: an ad's share of impressions in a gender and age group.
//!    - [`expense`]: one contracted expense.
//! 2. [`workers_theme_of_ad_11`]: the theme of the first ad (written with the items' tables).
//! 3. [`lula_own_ads`]: the step 12b rows that make ads 11 and 12 Lula's.

use tables::engine::{CandidateOwnAd, ElementKind, ItemElement, ItemKind, OwnAdLinkMethod};
use tables::meta::{AdDeliveryByRegion, AdDemographic};
use tables::tse::CampaignExpense;

use super::*;

/// Ads 11 (R$ 100–199, 1,000–1,999 impressions) and 12 (R$ 1,000–1,499, 1,000,000 or more), with their
/// delivery and audience; Lula's boosting expenses (R$ 5,000 and R$ 2,500) and another expense.
pub(super) fn write_money_tables(root: &Path) {
    write_rows(root, YEAR, &lula_ads());
    let states = [
        delivery(11, Some("SP"), 0.75),
        delivery(11, Some("RJ"), 0.25),
        delivery(12, Some("SP"), 1.0),
        delivery(12, None, 0.0),
    ];
    write_rows(root, YEAR, &states);
    let groups = [
        audience(11, "female", 0.6),
        audience(11, "male", 0.4),
        audience(12, "female", 0.2),
        audience(12, "male", 0.8),
    ];
    write_rows(root, YEAR, &groups);
    let expenses = [
        expense(LULA, 20_420_000, 500_000),
        expense(LULA, 20_420_000, 250_000),
        expense(LULA, 1, 999),
    ];
    write_rows(root, YEAR, &expenses);
}

/// Step 12c's row saying ad 11 has the theme `workers`.
pub(super) fn workers_theme_of_ad_11() -> ItemElement {
    ItemElement {
        item_kind: ItemKind::PoliticalAd,
        item_id: 11,
        element_kind: ElementKind::Theme,
        element: "workers".into(),
        occurrences: 1,
    }
}

/// Ad 11 (R$ 100–199, 1,000–1,999 impressions) and ad 12 (R$ 1,000–1,499, Meta's open top band: 1,000,000
/// or more, no upper bound).
fn lula_ads() -> [tables::meta::PoliticalAd; 2] {
    let mut bigger = crate::tests::political_ad(12, 10, None);
    (bigger.spend_lower_reais, bigger.spend_upper_reais) = (Some(1000), Some(1499));
    (bigger.impressions_lower, bigger.impressions_upper) = (Some(1_000_000), None);
    [crate::tests::political_ad(11, 10, None), bigger]
}

/// `share` of ad `ad_id`'s impressions went to `state`.
fn delivery(ad_id: u64, state: Option<&str>, share: f64) -> AdDeliveryByRegion {
    AdDeliveryByRegion {
        ad_id,
        region_name: state.unwrap_or("Unknown").into(),
        state_abbreviation: state.map(str::to_owned),
        impression_share: share,
    }
}

/// `share` of ad `ad_id`'s impressions went to people of `gender` aged 25 to 34.
fn audience(ad_id: u64, gender: &str, share: f64) -> AdDemographic {
    AdDemographic {
        ad_id,
        age_range: "25-34".into(),
        gender: gender.into(),
        impression_share: share,
    }
}

/// An expense of `candidate_id` in `category`, of `cents`.
fn expense(candidate_id: u64, category: u32, cents: i64) -> CampaignExpense {
    CampaignExpense {
        election_code: 6257,
        round_number: 1,
        accounts_report_id: 1,
        accounts_report_type: "Final".into(),
        accounts_report_date: "2026-11-03".into(),
        state_abbreviation: "BR".into(),
        office_code: 1,
        candidate_id,
        campaign_cnpj: "00000000000000".into(),
        supplier_type: None,
        supplier_activity_code: None,
        supplier_activity_name: None,
        supplier_cnpj: None,
        supplier_name: None,
        supplier_registered_name: None,
        supplier_candidate_id: None,
        document_type: None,
        expense_category_code: category,
        expense_category: "Impulsionamento de conteúdos".into(),
        expense_id: 1,
        expense_date: "2026-09-01".into(),
        contracted_amount_cents: cents,
    }
}

/// Ads 11 and 12 are Lula's own.
pub(super) fn lula_own_ads() -> [CandidateOwnAd; 2] {
    [11, 12].map(|ad_id| CandidateOwnAd {
        ad_id,
        candidate_id: LULA,
        link_method: OwnAdLinkMethod::OwnPage,
    })
}

#[test]
fn spending_sums_the_own_ads_ranges_by_state_theme_and_audience() {
    let temporary_folder = example_folder();
    let root = temporary_folder.path().canonicalize().unwrap();
    write_example_files(&root);
    // Ad 12 is in Meta's open top band: its spend counts, and its audience weighs 1,000,000 both times.
    // Audience: female (0.6 × 1,000 + 0.2 × 1,000,000) ÷ 1,001,000 by the lowest impressions,
    // (0.6 × 1,999 + 0.2 × 1,000,000) ÷ 1,001,999 by the highest.
    let expected = json!({
        "meta_reais": [1100, 1698],
        "meta_reais_by_state": { "RJ": [25, 50], "SP": [1075, 1648] },
        "meta_reais_by_theme": { "workers": [100, 199] },
        "tse_boosting_cents": 750_000,
        "meta_audience": { "female_25-34": [0.2004, 0.2008], "male_25-34": [0.7992, 0.7996] }
    });
    let lula_file = written_file(&root, LULA);
    assert_eq!(lula_file["spending"], expected);
    let ad_12 = lula_file["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["ad_id"] == "12")
        .unwrap();
    assert_eq!(ad_12["impressions"], json!([1_000_000, null]));
    assert_eq!(written_file(&root, FLAVIO)["spending"], Value::Null);
}
