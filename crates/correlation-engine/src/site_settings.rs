//! Step 13c: `engine/site/settings.json` (`docs/site_data.md` §6). It holds the growth curve's α and τ, the
//! campaign's periods, the election days, and how recent each source is ("data up to...", in the page
//! footer).
//!
//! # What this file does, function by function
//!
//! 1. [`write_site_settings`]: the file, from the constants and [`data_dates`].
//!    1. [`data_dates`]: the day each source's data is from.
//!       - [`tse_date`]: the TSE's last change to the votes file (the download record's `Last-Modified`).
//!         - [`http_date_day`]: `Thu, 10 Dec 2026 11:35:34 GMT` → `2026-12-10`.
//!       - [`newest_ad_day`]: the day the newest ad was created.
//!       - [`instagram_fetch_day`]: the latest Instagram fetch.
//!
//! α and τ live in the site data, not in the WASM module, so they can change without rebuilding it
//! (`docs/ENGINE_MODEL.md` §4).

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use files::download::DownloadRecord;
use serde::Serialize;
use tables::instagram::InstagramAccount;
use tables::meta::PoliticalAd;

use crate::candidate_files::{self, SITE_DATA_VERSION};

/// Where the file goes, under the data folder.
const SITE_SETTINGS_FILE: &str = "processed/engine/site/settings.json";
/// The download record of the TSE's votes file, under the data folder.
const TSE_VOTES_RECORD: &str =
    "raw/tse/votacao_candidato_munzona/votacao_candidato_munzona_2026.zip.meta.json";
/// The growth curve of `docs/ENGINE_MODEL.md` §4 (decided 2026-12-10).
const GROWTH_CURVE: GrowthCurve = GrowthCurve {
    alpha: 0.5,
    tau_hours: 1.17,
};
/// The campaign's periods, first and last day (2026).
const PERIODS: [(&str, [&str; 2]); 3] = [
    ("before_campaign", ["2026-01-01", "2026-08-15"]),
    ("campaign_round_1", ["2026-08-16", "2026-10-03"]),
    ("between_rounds", ["2026-10-05", "2026-10-24"]),
];
/// The election days (2026).
const ELECTIONS: [(&str, &str); 2] = [("round_1", "2026-10-04"), ("round_2", "2026-10-25")];
/// English month abbreviations, as HTTP dates write them.
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `F(a) = 1 − (1 + a / τ)^(−α)`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct GrowthCurve {
    pub alpha: f64,
    pub tau_hours: f64,
}

/// The day each source's data is from; `null` when unknown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DataDates {
    pub tse: Option<String>,
    pub meta_ads: Option<String>,
    pub instagram: Option<String>,
}

/// `settings.json`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SiteSettings {
    pub version: u32,
    pub growth_curve: GrowthCurve,
    pub periods: BTreeMap<&'static str, [&'static str; 2]>,
    pub elections: BTreeMap<&'static str, &'static str>,
    pub data_dates: DataDates,
}

/// Writes `settings.json` for `year`; a missing table stops the run, a missing download record leaves
/// `tse` `null`. Returns the dates written.
pub fn write_site_settings(root: &Path, year: u16) -> Result<DataDates> {
    let settings = SiteSettings {
        version: SITE_DATA_VERSION,
        growth_curve: GROWTH_CURVE,
        periods: PERIODS.into_iter().collect(),
        elections: ELECTIONS.into_iter().collect(),
        data_dates: data_dates(root, year)?,
    };
    candidate_files::write_json(root, &root.join(SITE_SETTINGS_FILE), &settings)?;
    println!(
        "settings: data dates {:?} in {SITE_SETTINGS_FILE}",
        settings.data_dates
    );
    Ok(settings.data_dates)
}

/// The TSE's, Meta ads' and Instagram's days.
fn data_dates(root: &Path, year: u16) -> Result<DataDates> {
    Ok(DataDates {
        tse: tse_date(root),
        meta_ads: newest_ad_day(root, year)?,
        instagram: instagram_fetch_day(root, year)?,
    })
}

/// The day of the votes file's `Last-Modified`; none without a readable record.
fn tse_date(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join(TSE_VOTES_RECORD)).ok()?;
    let record: DownloadRecord = serde_json::from_str(&text).ok()?;
    http_date_day(record.last_modified.as_deref()?)
}

/// `Thu, 10 Dec 2026 11:35:34 GMT` → `2026-12-10`; none when not in that shape.
fn http_date_day(http_date: &str) -> Option<String> {
    let mut parts = http_date.split_whitespace().skip(1);
    let day: u8 = parts.next()?.parse().ok()?;
    let month_name = parts.next()?;
    let month = MONTHS.iter().position(|name| *name == month_name)? + 1;
    let year: u16 = parts.next()?.parse().ok()?;
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

/// The latest `creation_date` of the ads table.
fn newest_ad_day(root: &Path, year: u16) -> Result<Option<String>> {
    let ads: Vec<PoliticalAd> = tables::read_all(root, year).context("reading the ads for settings.json")?;
    Ok(ads.into_iter().map(|ad_row| ad_row.creation_date).max())
}

/// The latest `fetched_date` of the Instagram accounts table.
fn instagram_fetch_day(root: &Path, year: u16) -> Result<Option<String>> {
    let accounts: Vec<InstagramAccount> =
        tables::read_all(root, year).context("reading the Instagram accounts for settings.json")?;
    Ok(accounts.into_iter().map(|account| account.fetched_date).max())
}

#[cfg(test)]
mod tests;
