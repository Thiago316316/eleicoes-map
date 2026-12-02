//! The raw answers on disk, as both the fetch and the tables read them.
//!
//! # What this file does, function by function
//!
//! 1. [`sorted_entries`]: the paths in a folder, sorted.
//! 2. [`read_json`]: one saved answer as JSON.
//!
//! [`NOT_VISIBLE_FILE`] is the file saved instead of answers for an account Business Discovery
//! can't see.

use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::Value;

/// Saved in an account's folder, instead of answers, when the account is not visible.
pub const NOT_VISIBLE_FILE: &str = "not_visible.json";

/// The paths in `folder`, sorted.
pub fn sorted_entries(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder)
        .with_context(|| format!("reading {}", folder.display()))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    entries.sort();
    Ok(entries)
}

/// The JSON in the file at `path`; not JSON stops the run.
pub fn read_json(path: &Path) -> Result<Value> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    serde_json::from_reader(BufReader::new(file)).with_context(|| format!("{} is not JSON", path.display()))
}
