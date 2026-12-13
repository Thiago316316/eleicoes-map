//! Reads `config/themes.toml` (hand-written: themes, bubbles and their terms) into one list of terms,
//! each with its themes and its one bubble, and checks it.
//!
//! # What this file does, function by function
//!
//! 1. [`read_theme_lists`]: the file → its terms; a bad file stops the run.
//!    1. [`theme_lists_from_text`]: the same from the file's text.
//!       - [`check_bubble_names`]: every list is a `[bubbles]` key, `unlabeled` or `ambiguous`.
//!       - [`add_term`]: one term of one theme into the list, merging a term written in several themes.
//!         - [`elements::term_pattern`]: the term as the engine matches it (words, `#tag`, emoji).
//!       - [`add_ignored_phrase`]: a phrase of `ignored`, matched but never counted.
//!
//! # The file
//!
//! `[bubbles.<key>]` has a `label` and a `description`; `[themes.<key>]` a `label`, maybe a
//! `description`, and one list of terms per bubble (`bolsonarist = [...]`), plus `unlabeled` (not
//! classified yet) and `ambiguous` (double meanings). A term can be in several themes but has one
//! bubble in the whole file: two stop the run. Two spellings that match the same way (`Fé`, `fe`) are
//! the same term. The top-level `ignored` list holds phrases that look like terms but aren't (`fe
//! brasil`, a party federation, not faith): they become terms without themes, with bubble `ignored`, so
//! the matcher uses their words up and nothing counts them.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use crate::elements::{self, TermPattern};

/// The lists that aren't bubbles: not classified yet, and double meanings.
const LISTS_WITHOUT_BUBBLE: [&str; 2] = ["unlabeled", "ambiguous"];

/// One term of the file: as written, its themes, its bubble, and how it is matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeTerm {
    pub term: String,
    pub themes: Vec<String>,
    pub bubble: String,
    pub pattern: TermPattern,
}

/// The file as written.
#[derive(Debug, Deserialize)]
struct ThemesFile {
    #[serde(default)]
    ignored: Vec<String>,
    bubbles: BTreeMap<String, toml::Table>,
    themes: BTreeMap<String, ThemeTable>,
}

/// One `[themes.<key>]` table: its texts, then its lists, keyed by bubble.
#[derive(Debug, Deserialize)]
struct ThemeTable {
    #[serde(rename = "label")]
    _label: String,
    #[serde(rename = "description", default)]
    _description: Option<String>,
    #[serde(flatten)]
    terms_by_bubble: BTreeMap<String, Vec<String>>,
}

/// The terms of `themes_file`, in order of theme key, then of list key (`ambiguous`, `leftist`...).
pub fn read_theme_lists(themes_file: &Path) -> Result<Vec<ThemeTerm>> {
    let text =
        std::fs::read_to_string(themes_file).with_context(|| format!("reading {}", themes_file.display()))?;
    theme_lists_from_text(&text).with_context(|| format!("in {}", themes_file.display()))
}

/// The terms of a themes file's text.
fn theme_lists_from_text(text: &str) -> Result<Vec<ThemeTerm>> {
    let file: ThemesFile = toml::from_str(text)?;
    let mut terms: Vec<ThemeTerm> = Vec::new();
    let mut position_by_pattern: HashMap<TermPattern, usize> = HashMap::new();
    for (theme, table) in &file.themes {
        check_bubble_names(theme, table, &file.bubbles)?;
        for (bubble, list) in &table.terms_by_bubble {
            for term in list {
                let pattern = elements::term_pattern(term);
                add_term(
                    &mut terms,
                    &mut position_by_pattern,
                    (term, pattern),
                    theme,
                    bubble,
                )?;
            }
        }
    }
    for phrase in &file.ignored {
        add_ignored_phrase(&mut terms, &mut position_by_pattern, phrase)?;
    }
    Ok(terms)
}

/// Adds `phrase` as a term without themes; stops when a theme already has it as a term.
fn add_ignored_phrase(
    terms: &mut Vec<ThemeTerm>,
    position_by_pattern: &mut HashMap<TermPattern, usize>,
    phrase: &str,
) -> Result<()> {
    let pattern = elements::term_pattern(phrase);
    if pattern.is_empty() || position_by_pattern.contains_key(&pattern) {
        bail!("ignored phrase {phrase:?} is empty or also a term of a theme");
    }
    position_by_pattern.insert(pattern.clone(), terms.len());
    let (themes, bubble) = (Vec::new(), "ignored".to_owned());
    terms.push(ThemeTerm {
        term: phrase.to_owned(),
        themes,
        bubble,
        pattern,
    });
    Ok(())
}

/// Stops when a list of `theme` is neither a bubble of the file nor a list without bubble.
fn check_bubble_names(
    theme: &str,
    table: &ThemeTable,
    bubbles: &BTreeMap<String, toml::Table>,
) -> Result<()> {
    for bubble in table.terms_by_bubble.keys() {
        if !bubbles.contains_key(bubble) && !LISTS_WITHOUT_BUBBLE.contains(&bubble.as_str()) {
            bail!("theme {theme}: list {bubble:?} is not a bubble (nor unlabeled or ambiguous)");
        }
    }
    Ok(())
}

/// Adds `theme` to the term matched by `pattern`, or the term itself the first time. Stops when the
/// term already has another bubble, or when it can never match (no word, hashtag or emoji in it).
fn add_term(
    terms: &mut Vec<ThemeTerm>,
    position_by_pattern: &mut HashMap<TermPattern, usize>,
    (term, pattern): (&str, TermPattern),
    theme: &str,
    bubble: &str,
) -> Result<()> {
    if pattern.is_empty() {
        bail!("term {term:?} (theme {theme}) has nothing to match");
    }
    let Some(&position) = position_by_pattern.get(&pattern) else {
        position_by_pattern.insert(pattern.clone(), terms.len());
        let (themes, bubble) = (vec![theme.to_owned()], bubble.to_owned());
        terms.push(ThemeTerm {
            term: term.to_owned(),
            themes,
            bubble,
            pattern,
        });
        return Ok(());
    };
    let known = &mut terms[position];
    if known.bubble != bubble {
        bail!(
            "term {term:?} has two bubbles: {} and {bubble} (one bubble per term)",
            known.bubble
        );
    }
    if !known.themes.iter().any(|known_theme| known_theme == theme) {
        known.themes.push(theme.to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A themes file with one bubble and the given `[themes.*]` tables.
    fn themes_text(themes: &str) -> String {
        format!("version = 2\n[bubbles.leftist]\nlabel = \"Esquerda\"\n{themes}")
    }

    #[test]
    fn a_term_in_several_themes_is_one_term_with_both() {
        let text = themes_text(
            "[themes.women]\nlabel = \"M\"\nleftist = [\"creche\", \"Creches\"]\n\
             [themes.education]\nlabel = \"E\"\ndescription = \"...\"\nleftist = [\"creche\"]\nambiguous = [\"🙏\"]\n",
        );
        let terms = theme_lists_from_text(&text).unwrap();
        let summary: Vec<(&str, Vec<String>, &str)> = terms
            .iter()
            .map(|term| (term.term.as_str(), term.themes.clone(), term.bubble.as_str()))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("🙏", vec!["education".to_owned()], "ambiguous"),
                (
                    "creche",
                    vec!["education".to_owned(), "women".to_owned()],
                    "leftist"
                ),
                ("Creches", vec!["women".to_owned()], "leftist"),
            ]
        );
    }

    #[test]
    fn two_bubbles_an_unknown_list_or_an_empty_term_stop_the_run() {
        let two_bubbles = "[themes.women]\nlabel = \"M\"\nleftist = [\"creche\"]\n\
                           [themes.education]\nlabel = \"E\"\nunlabeled = [\"Creche\"]\n";
        let error = theme_lists_from_text(&themes_text(two_bubbles)).unwrap_err();
        assert!(error.to_string().contains("two bubbles"), "{error}");
        let unknown = "[themes.women]\nlabel = \"M\"\nrightist = [\"creche\"]\n";
        assert!(theme_lists_from_text(&themes_text(unknown)).is_err());
        let ignored_term = "[themes.women]\nlabel = \"M\"\nleftist = [\"fe brasil\"]\n";
        let ignored_text = format!("ignored = [\"fé brasil\"]\n{}", themes_text(ignored_term));
        assert!(theme_lists_from_text(&ignored_text).is_err());
        let empty = "[themes.women]\nlabel = \"M\"\nleftist = [\"#\"]\n";
        assert!(theme_lists_from_text(&themes_text(empty)).is_err());
        assert!(theme_lists_from_text("not toml [").is_err());
    }
}
