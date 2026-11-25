//! The Meta Ad Library Report ZIP: finding it, extracting it, reading its CSVs.
//!
//! The Report is downloaded **by hand** from facebook.com/ads/library/report (country
//! Brazil, "All dates", Download report) and saved as-is in `data/raw/ads_report/`.
//! Nothing here goes online. Its name says the last day it covers:
//! `FacebookAdLibraryReport_2026-11-17_BR_lifelong.zip`. Inside:
//! - `..._advertisers.csv`: one row per (page, disclaimer), spend for all of Brazil;
//! - `regions/..._<state>.csv`: the same, among people in one state (`São Paulo (state)`);
//! - `..._locations.csv` (total per state) and `README.txt`, not read.
//!
//! The CSVs are UTF-8 with a BOM, comma-separated, with English headers.

use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use files::extract;
use serde::Deserialize;
use serde::de::DeserializeOwned;

/// Below the data folder. Only files we saved ourselves are here.
const REPORT_FOLDER: &str = "raw/ads_report";
const REPORT_NAME_START: &str = "FacebookAdLibraryReport_";
/// Brazil, "All dates". Other windows (last 90 days...) have other endings.
const REPORT_NAME_END: &str = "_BR_lifelong.zip";
const ADVERTISERS_NAME_END: &str = "_advertisers.csv";
const REGIONS_FOLDER: &str = "regions";

/// The Report's region names (from the file names in `regions/`) and our state
/// abbreviations. `Unknown` is people Meta couldn't place: stored as no state.
/// The API's `delivery_by_region` uses the same names.
pub(crate) const REGION_STATES: &[(&str, Option<&str>)] = &[
    ("Acre (state)", Some("AC")),
    ("Alagoas", Some("AL")),
    ("Amapá", Some("AP")),
    ("Amazonas", Some("AM")),
    ("Bahia", Some("BA")),
    ("Ceará", Some("CE")),
    ("Espírito Santo", Some("ES")),
    ("Federal District", Some("DF")),
    ("Goiás", Some("GO")),
    ("Maranhão", Some("MA")),
    ("Mato Grosso", Some("MT")),
    ("Mato Grosso do Sul", Some("MS")),
    ("Minas Gerais", Some("MG")),
    ("Paraná", Some("PR")),
    ("Paraíba", Some("PB")),
    ("Pará", Some("PA")),
    ("Pernambuco", Some("PE")),
    ("Piauí", Some("PI")),
    ("Rio Grande do Norte", Some("RN")),
    ("Rio Grande do Sul", Some("RS")),
    ("Rio de Janeiro (state)", Some("RJ")),
    ("Rondônia", Some("RO")),
    ("Roraima", Some("RR")),
    ("Santa Catarina", Some("SC")),
    ("Sergipe", Some("SE")),
    ("São Paulo (state)", Some("SP")),
    ("Tocantins", Some("TO")),
    ("Unknown", None),
];

/// The Report ZIP we'll read, and the day it covers up to.
pub struct ReportZip {
    pub path: PathBuf,
    /// `2026-11-17`.
    pub report_date: String,
}

/// The extracted CSVs.
pub struct ReportCsvs {
    pub advertisers: PathBuf,
    /// One per region: (state abbreviation, or `None` for Unknown; the CSV).
    pub regions: Vec<(Option<&'static str>, PathBuf)>,
}

/// One row of `_advertisers.csv`. Matched by header name.
#[derive(Debug, Deserialize)]
pub struct AdvertiserCsvRow {
    #[serde(rename = "Page ID")]
    pub page_id: u64,
    #[serde(rename = "Page name")]
    pub page_name: String,
    #[serde(rename = "Disclaimer")]
    pub disclaimer: String,
    /// Whole reais, or `≤100`. See [`spend_range`].
    #[serde(rename = "Amount spent (BRL)")]
    pub amount_spent: String,
    #[serde(rename = "Number of ads in Library")]
    pub ad_count: u32,
}

/// One row of a `regions/` CSV: the same without the ad count.
#[derive(Debug, Deserialize)]
pub struct RegionCsvRow {
    #[serde(rename = "Page ID")]
    pub page_id: u64,
    #[serde(rename = "Disclaimer")]
    pub disclaimer: String,
    #[serde(rename = "Amount spent (BRL)")]
    pub amount_spent: String,
}

/// Spend in whole reais, lower and upper bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpendRange {
    pub lower_reais: u64,
    pub upper_reais: u64,
}

/// The newest `FacebookAdLibraryReport_<date>_BR_lifelong.zip` in `data/raw/ads_report/`.
/// The dates are ISO (`2026-11-17`), so the newest is also the last in text order.
pub fn latest_report(root: &Path) -> Result<ReportZip> {
    let folder = root.join(REPORT_FOLDER);
    let mut reports = Vec::new();
    let entries = fs::read_dir(&folder).with_context(|| {
        format!(
            "no {} folder. Download the Report (Brazil, All dates) from \
             facebook.com/ads/library/report and save the ZIP there",
            folder.display()
        )
    })?;
    for entry in entries {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if let Some(report_date) = report_date_in(&name) {
            reports.push(ReportZip {
                path: folder.join(&name),
                report_date: report_date.to_owned(),
            });
        }
    }
    reports.sort_by(|first, second| first.report_date.cmp(&second.report_date));
    reports.pop().with_context(|| {
        format!(
            "no {REPORT_NAME_START}<date>{REPORT_NAME_END} in {}",
            folder.display()
        )
    })
}

/// `FacebookAdLibraryReport_2026-11-17_BR_lifelong.zip` -> `2026-11-17`.
fn report_date_in(file_name: &str) -> Option<&str> {
    let date = file_name
        .strip_prefix(REPORT_NAME_START)?
        .strip_suffix(REPORT_NAME_END)?;
    let is_iso_date = date.len() == 10
        && date.char_indices().all(|(position, character)| {
            if position == 4 || position == 7 {
                character == '-'
            } else {
                character.is_ascii_digit()
            }
        });
    is_iso_date.then_some(date)
}

/// Extracts the CSVs next to the ZIP (`.../FacebookAdLibraryReport_..._lifelong/`),
/// with the same zip-bomb and path checks as the TSE files (#5, #6). Files already
/// extracted are reused when their CRC32 matches.
pub fn extract_csvs(root: &Path, report: &ReportZip) -> Result<ReportCsvs> {
    let extract_folder = report.path.with_extension("");
    let is_csv = |path: &Path| {
        path.extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("csv"))
    };
    let extracted = extract::extract(
        root,
        &report.path,
        &extract_folder,
        false,
        extract::DEFAULT_LIMITS,
        is_csv,
    )?;

    let mut advertisers = Vec::new();
    let mut regions = Vec::new();
    for path in extracted {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let in_regions_folder = path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|folder| folder == REGIONS_FOLDER);
        if in_regions_folder {
            regions.push((state_of_region_file(&name)?, path));
        } else if name.ends_with(ADVERTISERS_NAME_END) {
            advertisers.push(path);
        }
    }
    ensure!(
        regions.len() == REGION_STATES.len(),
        "expected {} region files in {}, found {}",
        REGION_STATES.len(),
        report.path.display(),
        regions.len()
    );
    match advertisers.as_slice() {
        [only] => Ok(ReportCsvs {
            advertisers: only.clone(),
            regions,
        }),
        found => bail!(
            "expected one *{ADVERTISERS_NAME_END} in {}, found {}",
            report.path.display(),
            found.len()
        ),
    }
}

/// `..._lifelong_São Paulo (state).csv` -> `Some("SP")`. A region we don't know is an
/// error: Meta changed the file, and the state table must be checked by hand.
fn state_of_region_file(file_name: &str) -> Result<Option<&'static str>> {
    let region = file_name
        .strip_suffix(".csv")
        .and_then(|stem| stem.rsplit_once('_'))
        .map(|(_, region)| region)
        .with_context(|| format!("unexpected region file name {file_name:?}"))?;
    REGION_STATES
        .iter()
        .find(|(name, _)| *name == region)
        .map(|(_, state)| *state)
        .with_context(|| format!("unknown region {region:?} in the Report (file {file_name:?})"))
}

/// Reads a Report CSV one row at a time. Columns are matched by header name; the first
/// row that doesn't fit stops the run, with its record number.
pub fn rows<Row: DeserializeOwned>(path: &Path) -> Result<impl Iterator<Item = Result<Row>>> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let path = path.display().to_string();
    Ok(rows_from(BufReader::new(file)).map(move |row| row.with_context(|| format!("reading {path}"))))
}

/// Same as [`rows`] from any byte source (the tests use this).
fn rows_from<Row: DeserializeOwned>(bytes: impl std::io::Read) -> impl Iterator<Item = Result<Row>> {
    // The csv crate drops the UTF-8 BOM before the first header (tested below).
    csv::Reader::from_reader(bytes)
        .into_deserialize()
        .map(|row| row.context("row does not match the Report's columns"))
}

/// `"16848581"` -> 16,848,581 to 16,848,581; `"≤100"` -> 0 to 100. Anything else is an
/// error, so a new format can't be read as a wrong number.
pub fn spend_range(amount: &str) -> Result<SpendRange> {
    let parse = |digits: &str| {
        ensure!(
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()),
            "not a Report amount: {amount:?}"
        );
        Ok(digits.parse::<u64>()?)
    };
    match amount.strip_prefix('≤') {
        Some(upper) => Ok(SpendRange {
            lower_reais: 0,
            upper_reais: parse(upper)?,
        }),
        None => {
            let exact = parse(amount)?;
            Ok(SpendRange {
                lower_reais: exact,
                upper_reais: exact,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_advertisers_csv_with_its_bom() {
        let bytes = "\u{FEFF}Page ID,Page name,Disclaimer,Amount spent (BRL),Number of ads in Library\n\
                     156951837773645,Flavio Bolsonaro,\"ELEIÇÃO 2026 FLAVIO NANTES BOLSONARO, PRESIDENTE\",16848581,1275\n\
                     1,Ana,Ana,≤100,2\n";
        let rows: Vec<AdvertiserCsvRow> = rows_from(bytes.as_bytes()).collect::<Result<_>>().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].page_id, 156_951_837_773_645);
        assert_eq!(
            rows[0].disclaimer,
            "ELEIÇÃO 2026 FLAVIO NANTES BOLSONARO, PRESIDENTE"
        );
        assert_eq!(rows[1].amount_spent, "≤100");
        assert_eq!(rows[1].ad_count, 2);
    }

    #[test]
    fn amounts_become_ranges() {
        assert_eq!(
            spend_range("16848581").unwrap(),
            SpendRange {
                lower_reais: 16_848_581,
                upper_reais: 16_848_581
            }
        );
        assert_eq!(
            spend_range("≤100").unwrap(),
            SpendRange {
                lower_reais: 0,
                upper_reais: 100
            }
        );
        for unexpected in ["", "1.000", "R$ 5", "≤", "-3", "100+"] {
            assert!(spend_range(unexpected).is_err(), "{unexpected:?}");
        }
    }

    #[test]
    fn report_names_give_the_date() {
        assert_eq!(
            report_date_in("FacebookAdLibraryReport_2026-11-17_BR_lifelong.zip"),
            Some("2026-11-17")
        );
        for other in [
            "FacebookAdLibraryReport_2026-11-17_BR_last_90_days.zip",
            "FacebookAdLibraryReport_2026-11-17_US_lifelong.zip",
            "FacebookAdLibraryReport_17-11-2026_BR_lifelong.zip",
            "notes.txt",
        ] {
            assert_eq!(report_date_in(other), None, "{other}");
        }
    }

    #[test]
    fn region_files_give_the_state() {
        assert_eq!(
            state_of_region_file("FacebookAdLibraryReport_2026-11-17_BR_lifelong_São Paulo (state).csv")
                .unwrap(),
            Some("SP")
        );
        assert_eq!(
            state_of_region_file("FacebookAdLibraryReport_2026-11-17_BR_lifelong_Unknown.csv").unwrap(),
            None
        );
        assert!(state_of_region_file("FacebookAdLibraryReport_2026-11-17_BR_lifelong_Atlantis.csv").is_err());
    }
}
