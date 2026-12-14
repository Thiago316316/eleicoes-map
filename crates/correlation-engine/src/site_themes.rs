//! Step 13a: `engine/site/themes.json` (`docs/site_data.md` §7). It holds the labels and descriptions of
//! the themes and bubbles, and every term in the order of [`crate::theme_lists::read_theme_lists`]. That order is
//! what items' `terms` positions point to.
//!
//! # What this file does, function by function
//!
//! 1. [`write_site_themes`]: the labels of `config/themes.toml` and the terms → the file; returns how many
//!    terms.
//!    1. [`site_themes`]: the file's contents from the themes file's text.
//!       - [`site_term`]: one term as the site shows it.
//!
//! The lists are public (`docs/CORRELATIONS.md` §2.1): every term is shown, including the `ignored`
//! phrases (bubble `ignored`, no themes), so positions stay those of the engine.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::candidate_files::{self, SITE_DATA_VERSION};
use crate::theme_lists::ThemeTerm;

/// Where the file goes, under the data folder.
const SITE_THEMES_FILE: &str = "processed/engine/site/themes.json";

/// What the site shows of a theme or a bubble. The term lists in the same tables are not read here.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct LabelText {
    pub label: String,
    #[serde(default)]
    pub description: Option<String>,
}

/// The themes file's labels: `[bubbles.<key>]` and `[themes.<key>]`.
#[derive(Debug, Deserialize)]
struct ThemesFileLabels {
    bubbles: BTreeMap<String, LabelText>,
    themes: BTreeMap<String, LabelText>,
}

/// One term as the site shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SiteTerm {
    pub term: String,
    pub themes: Vec<String>,
    pub bubble: String,
}

/// `themes.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SiteThemes {
    pub version: u32,
    pub themes: BTreeMap<String, LabelText>,
    pub bubbles: BTreeMap<String, LabelText>,
    pub terms: Vec<SiteTerm>,
}

/// Writes `themes.json` from `themes_file`'s labels and its `terms` (already read and checked);
/// returns how many terms.
pub fn write_site_themes(root: &Path, themes_file: &Path, terms: &[ThemeTerm]) -> Result<usize> {
    let text =
        std::fs::read_to_string(themes_file).with_context(|| format!("reading {}", themes_file.display()))?;
    let site_themes = site_themes(&text, terms).with_context(|| format!("in {}", themes_file.display()))?;
    candidate_files::write_json(root, &root.join(SITE_THEMES_FILE), &site_themes)?;
    println!("themes: {} terms in {SITE_THEMES_FILE}", terms.len());
    Ok(terms.len())
}

/// The file's contents: the labels in `text` (a themes file), and `terms` in their order.
fn site_themes(text: &str, terms: &[ThemeTerm]) -> Result<SiteThemes> {
    let labels: ThemesFileLabels = toml::from_str(text)?;
    Ok(SiteThemes {
        version: SITE_DATA_VERSION,
        themes: labels.themes,
        bubbles: labels.bubbles,
        terms: terms.iter().map(site_term).collect(),
    })
}

/// The term as written, its themes and its bubble.
fn site_term(term: &ThemeTerm) -> SiteTerm {
    SiteTerm {
        term: term.term.clone(),
        themes: term.themes.clone(),
        bubble: term.bubble.clone(),
    }
}

#[cfg(test)]
mod tests;
