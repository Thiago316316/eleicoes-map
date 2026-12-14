//! Step 13a: the engine's site files (`data/processed/engine/site/`, `docs/site_data.md`) → `data/site/`.
//! The engine already cut the texts and left out what the site must not show; this copies only files
//! whose names are on the list below.
//!
//! # What this file does, function by function
//!
//! 1. [`copy_engine_files`]: the three single files, then the map and candidate folders; returns how many
//!    files of each.
//!    1. [`copy_listed_folder`]: every file of one folder, each name checked first.
//!       - [`is_map_file_name`]: names like `<office>_round_<1 or 2>.json`.
//!       - [`is_candidate_file_name`]: names like `<candidate_id>.json`.
//!
//! # Only named files
//!
//! A name that isn't on the list (a note, a backup, a folder) stops the build instead of being skipped:
//! the engine never writes one, so its presence means something is wrong.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::site_files;

/// The engine's site folder, under the data folder.
const ENGINE_SITE_FOLDER: &str = "processed/engine/site";
/// Single files, copied by name.
const SINGLE_FILES: [&str; 3] = ["search.json", "themes.json", "settings.json"];
/// The offices that have map files (`docs/site_data.md` §2).
const MAP_OFFICES: [&str; 6] = [
    "president",
    "governor",
    "senator",
    "federal_deputy",
    "state_deputy",
    "district_deputy",
];

/// How many files were copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineFileCounts {
    pub map_files: usize,
    pub candidate_files: usize,
}

/// Copies `search.json`, `themes.json`, `settings.json`, `maps/` and `candidates/` from the engine's site folder into
/// `site_folder`; a missing file or a name not on the list stops the build.
pub fn copy_engine_files(root: &Path, site_folder: &Path) -> Result<EngineFileCounts> {
    let engine_folder = root.join(ENGINE_SITE_FOLDER);
    for name in SINGLE_FILES {
        site_files::copy_file(root, &engine_folder.join(name), &site_folder.join(name))?;
    }
    let map_files = copy_listed_folder(root, (&engine_folder, site_folder), "maps", is_map_file_name)?;
    let candidate_files = copy_listed_folder(
        root,
        (&engine_folder, site_folder),
        "candidates",
        is_candidate_file_name,
    )?;
    Ok(EngineFileCounts {
        map_files,
        candidate_files,
    })
}

/// Copies every file of `<engine_folder>/<folder_name>` into `<site_folder>/<folder_name>`, once all
/// names pass `is_listed`; returns how many.
fn copy_listed_folder(
    root: &Path,
    (engine_folder, site_folder): (&Path, &Path),
    folder_name: &str,
    is_listed: fn(&str) -> bool,
) -> Result<usize> {
    let source_folder = engine_folder.join(folder_name);
    let entries = fs::read_dir(&source_folder)
        .with_context(|| format!("reading {} (run `just engine` first)", source_folder.display()))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !entry.file_type()?.is_file() || !is_listed(&name) {
            bail!(
                "{}: {name:?} is not a site file; refusing to build",
                source_folder.display()
            );
        }
        names.push(name);
    }
    for name in &names {
        let destination = site_folder.join(folder_name).join(name);
        site_files::copy_file(root, &source_folder.join(name), &destination)?;
    }
    Ok(names.len())
}

/// `<office>_round_1.json` or `<office>_round_2.json`, for an office of [`MAP_OFFICES`].
fn is_map_file_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".json") else {
        return false;
    };
    let Some((office, round_number)) = stem.rsplit_once("_round_") else {
        return false;
    };
    MAP_OFFICES.contains(&office) && matches!(round_number, "1" | "2")
}

/// `<digits>.json`: a TSE candidate id, at most 15 digits.
fn is_candidate_file_name(name: &str) -> bool {
    name.strip_suffix(".json")
        .is_some_and(|stem| (1..=15).contains(&stem.len()) && stem.bytes().all(|byte| byte.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_names_pass() {
        for name in [
            "president_round_1.json",
            "federal_deputy_round_1.json",
            "governor_round_2.json",
        ] {
            assert!(is_map_file_name(name), "{name}");
        }
        for name in [
            "mayor_round_1.json",
            "president_round_3.json",
            "president_round_1.json.bak",
            "notes",
        ] {
            assert!(!is_map_file_name(name), "{name}");
        }
        assert!(is_candidate_file_name("280002542548.json"));
        for name in [
            "lula.json",
            ".json",
            "1234567890123456.json",
            "1.json.part",
            "../1.json",
        ] {
            assert!(!is_candidate_file_name(name), "{name}");
        }
    }
}
