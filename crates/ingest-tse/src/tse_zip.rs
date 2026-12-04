//! Downloading a TSE ZIP (only when it changed) and extracting the CSVs we read from it.
//!
//! # What this file does, function by function
//!
//! 1. [`fetch_csv`]: the one CSV of a ZIP whose name ends a certain way (usually `_BRASIL`).
//!    - [`fetch_csvs`]: the same for several CSVs of one ZIP, one per name ending, in order.
//!      - [`the_only_csv_ending_with`]: exactly one extracted file per name ending, or an error.
//! 2. [`fetch_matching_csvs`]: every CSV of a ZIP whose name a test accepts (one per state).
//!    - [`is_csv_with_wanted_stem`]: a `.csv` file whose name passes the test.
//!
//! # Where files go
//!
//! `consulta_cand/x.zip` → `data/raw/tse/consulta_cand/x.zip`, extracted to
//! `data/raw/tse/consulta_cand/x/`. The download and the extraction are `files`'s, with its
//! checks (#1–#7 in docs/security_risc_to_evaluate.md).

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use files::download::{self, Outcome};
use files::extract;

/// The only host we download from (#1, #2).
const TSE_HOST: &str = "cdn.tse.jus.br";
const TSE_CDN_BASE_URL: &str = "https://cdn.tse.jus.br/estatistica/sead/odsele";
/// The CSV to extract from most ZIPs: `<name>_BRASIL.csv` (every state plus `_BR`).
pub const WHOLE_COUNTRY_SUFFIX: &str = "_BRASIL";

/// Downloads a TSE ZIP if it changed, extracts only the one CSV whose name
/// (without `.csv`) ends with `stem_ends_with`, and returns that file's path.
/// For most ZIPs that's [`WHOLE_COUNTRY_SUFFIX`]: the `_BRASIL.csv` already holds every state plus `_BR`.
pub fn fetch_csv(root: &Path, file: &str, stem_ends_with: &str) -> Result<PathBuf> {
    let [only_csv] = fetch_csvs(root, file, [stem_ends_with])?;
    Ok(only_csv)
}

/// Same as [`fetch_csv`] for a ZIP we need several CSVs from: one download, and
/// exactly one CSV per entry of `stems_end_with`, returned in that order.
pub fn fetch_csvs<const COUNT: usize>(
    root: &Path,
    file: &str,
    stems_end_with: [&str; COUNT],
) -> Result<[PathBuf; COUNT]> {
    let extracted = fetch_matching_csvs(root, file, |stem| {
        stems_end_with.iter().any(|stem_end| stem.ends_with(stem_end))
    })?;
    let mut found = Vec::with_capacity(COUNT);
    for stem_end in stems_end_with {
        found.push(the_only_csv_ending_with(&extracted, file, stem_end)?);
    }
    found
        .try_into()
        .map_err(|_| anyhow::anyhow!("one CSV per name was checked above"))
}

/// The one path in `extracted` whose name (without `.csv`) ends with `stem_end`.
fn the_only_csv_ending_with(extracted: &[PathBuf], file: &str, stem_end: &str) -> Result<PathBuf> {
    let matches: Vec<&PathBuf> = extracted
        .iter()
        .filter(|path| {
            path.file_stem()
                .is_some_and(|stem| stem.to_string_lossy().ends_with(stem_end))
        })
        .collect();
    match matches.as_slice() {
        [only_csv] => Ok((*only_csv).clone()),
        _ => bail!("expected one *{stem_end}.csv in {file}, found {}", matches.len()),
    }
}

/// Downloads a TSE ZIP if it changed and extracts every CSV whose name (without `.csv`)
/// `wanted_stem` accepts. Returns their paths, sorted.
pub fn fetch_matching_csvs(
    root: &Path,
    file: &str,
    wanted_stem: impl Fn(&str) -> bool,
) -> Result<Vec<PathBuf>> {
    let url = format!("{TSE_CDN_BASE_URL}/{file}");
    let zip_path = root.join("raw/tse").join(file);
    let extract_folder = zip_path.with_extension("");

    let (outcome, _download_record) = download::fetch(root, TSE_HOST, &url, &zip_path)?;
    let freshly_downloaded = outcome == Outcome::Downloaded;
    let mut extracted = extract::extract(
        root,
        &zip_path,
        &extract_folder,
        freshly_downloaded,
        extract::DEFAULT_LIMITS,
        |path| is_csv_with_wanted_stem(path, &wanted_stem),
    )?;
    extracted.sort();
    Ok(extracted)
}

/// A `.csv` file (any case) whose name without the extension `wanted_stem` accepts.
/// Checking the extension also skips the `leiame.pdf` that every TSE ZIP has.
fn is_csv_with_wanted_stem(path: &Path, wanted_stem: &impl Fn(&str) -> bool) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("csv"))
        && path
            .file_stem()
            .is_some_and(|stem| wanted_stem(&stem.to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csvs_are_picked_by_the_end_of_their_name() {
        let extracted = [
            PathBuf::from("a/despesas_BRASIL.csv"),
            PathBuf::from("a/pagas_BRASIL.csv"),
        ];
        let found = the_only_csv_ending_with(&extracted, "x.zip", "pagas_BRASIL").unwrap();
        assert_eq!(found, extracted[1]);
        assert!(
            the_only_csv_ending_with(&extracted, "x.zip", "_BRASIL").is_err(),
            "two match"
        );
        assert!(
            the_only_csv_ending_with(&extracted, "x.zip", "_SP").is_err(),
            "none match"
        );
    }

    #[test]
    fn only_csv_files_with_a_wanted_name_are_extracted() {
        let is_state = |stem: &str| stem.ends_with("_SP");
        assert!(is_csv_with_wanted_stem(Path::new("perfil_SP.CSV"), &is_state));
        assert!(!is_csv_with_wanted_stem(Path::new("perfil_RJ.csv"), &is_state));
        assert!(!is_csv_with_wanted_stem(Path::new("leiame_SP.pdf"), &is_state));
    }
}
