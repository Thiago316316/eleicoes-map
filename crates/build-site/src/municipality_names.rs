//! The municipality names for the page's CSV downloads (UI round 7): `municipalities.json`, from the TSE's
//! table of TSE and IBGE codes (public names only).
//!
//! # What this file does, function by function
//!
//! 1. [`write_municipality_names`]: reads the code table, then writes the file.
//!    - [`municipality_names`]: IBGE code → `[IBGE name, state]`, places abroad left out.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use files::safe_fs;
use serde::Serialize;
use tables::tse::MunicipalityCodes;

/// The TSE's state abbreviation for votes cast abroad.
const ABROAD: &str = "ZZ";

/// What goes into `municipalities.json`.
#[derive(Debug, Serialize, PartialEq)]
pub struct MunicipalityNames {
    pub version: u8,
    /// IBGE code (7 digits, as text: a JSON key) → `[name, state abbreviation]`.
    pub municipalities: BTreeMap<String, (String, String)>,
}

/// Reads the code table of `election_year` under `root` and writes `<site_folder>/municipalities.json`.
/// Returns how many municipalities it holds.
pub fn write_municipality_names(root: &Path, site_folder: &Path, election_year: u16) -> Result<usize> {
    let municipality_codes: Vec<MunicipalityCodes> = tables::read_all(root, election_year)?;
    let names = municipality_names(&municipality_codes);
    // serde_json escapes every text value, so names can't break the file.
    safe_fs::write_atomic(
        root,
        &site_folder.join("municipalities.json"),
        &serde_json::to_vec(&names)?,
    )?;
    Ok(names.municipalities.len())
}

/// Every Brazilian municipality of the table, by IBGE code, with IBGE's spelling of the name.
pub fn municipality_names(municipality_codes: &[MunicipalityCodes]) -> MunicipalityNames {
    let municipalities = municipality_codes
        .iter()
        .filter(|codes| codes.state_abbreviation != ABROAD && codes.ibge_municipality_code != 0)
        .map(|codes| {
            let name_and_state = (
                codes.ibge_municipality_name.clone(),
                codes.state_abbreviation.clone(),
            );
            (codes.ibge_municipality_code.to_string(), name_and_state)
        })
        .collect();
    MunicipalityNames {
        version: 1,
        municipalities,
    }
}

#[cfg(test)]
mod tests;
