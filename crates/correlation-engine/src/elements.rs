//! Step 12c: what a post or ad "has" (`docs/CORRELATIONS.md` §2): the theme terms of
//! `config/themes.toml` and their themes, hashtags, tagged accounts, emojis and format. Pure: the
//! texts are read by [`crate::item_texts`], the lists by [`crate::theme_lists`].
//!
//! # What this file does, function by function
//!
//! 1. [`term_pattern`]: a term as the engine matches it: a `#tag`, words, or an emoji.
//!    - [`word_forms::words_in`]: its words, folded.
//!    - [`TermPattern::is_empty`]: a term with nothing to match.
//! 2. [`ElementFinder::new`]: the theme terms, ready to search.
//!    - [`term_matcher::TermMatcher::new`]: their patterns, indexed.
//! 3. [`ElementFinder::item_elements`]: one item's texts and format → its rows.
//!    1. [`ElementFinder::count_elements`]: each element found, and how many times.
//!       - [`term_matcher::TermMatcher::terms_in`]: the terms of one text.
//!       - [`text_marks::hashtags_in`], [`text_marks::account_mentions_in`], [`text_marks::emojis_in`]:
//!         its marks.
//!    2. [`ElementFinder::themes_of`]: the themes of the terms found, once each.
//!
//! # How terms match (the rules at the top of `config/themes.toml`)
//!
//! Case and accents don't matter. A word matches itself, its plural and its feminine
//! ([`word_forms`]), so one form covers the others. A term with spaces is a phrase, matched word by
//! word, in order, and phrases win over the single words inside them. `#tag` matches that hashtag only; an emoji matches that emoji, with
//! or without its variation selector and skin tone. Each distinct text of an item is read once, and on its own.

mod term_matcher;
mod text_marks;
mod word_forms;

use std::collections::{BTreeMap, BTreeSet};

use tables::engine::{ElementKind, ItemElement, ItemKind};

use crate::theme_lists::ThemeTerm;

/// How a term is matched.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TermPattern {
    /// Folded words in order: one for a word, several for a phrase.
    Words(Vec<String>),
    /// A hashtag, as [`text_marks::hashtags_in`] gives it (`#deusacimadetodos`).
    Hashtag(String),
    /// An emoji without variation selectors and skin tones.
    Emoji(String),
}

impl TermPattern {
    /// Nothing to match: no word, an empty tag, or an empty emoji.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Words(roots) => roots.is_empty(),
            Self::Hashtag(tag) => tag.len() <= 1,
            Self::Emoji(emoji) => emoji.is_empty(),
        }
    }
}

/// `#...` is a hashtag; a term with letters or digits is words; anything else is an emoji.
pub fn term_pattern(term: &str) -> TermPattern {
    let term = term.trim();
    if let Some(tag) = term.strip_prefix('#') {
        return TermPattern::Hashtag(format!("#{}", text_marks::hashtag_key(tag)));
    }
    let words = word_forms::words_in(term);
    if words.is_empty() {
        TermPattern::Emoji(text_marks::without_emoji_modifiers(term))
    } else {
        TermPattern::Words(words)
    }
}

/// Finds the elements of items.
pub struct ElementFinder<'lists> {
    terms: &'lists [ThemeTerm],
    matcher: term_matcher::TermMatcher,
}

impl<'lists> ElementFinder<'lists> {
    /// A finder for `terms`.
    pub fn new(terms: &'lists [ThemeTerm]) -> Self {
        let matcher = term_matcher::TermMatcher::new(terms.iter().map(|term| &term.pattern));
        Self { terms, matcher }
    }

    /// The rows of one item: each element it has, sorted by kind then element.
    pub fn item_elements(
        &self,
        (item_kind, item_id): (ItemKind, u64),
        texts: &[String],
        format: Option<&str>,
    ) -> Vec<ItemElement> {
        let (mut counts, terms_found) = self.count_elements(texts);
        for theme in self.themes_of(&terms_found) {
            counts.insert((ElementKind::Theme, theme), 1);
        }
        if let Some(format) = format {
            counts.insert((ElementKind::Format, format.to_owned()), 1);
        }
        counts
            .into_iter()
            .map(|((element_kind, element), occurrences)| ItemElement {
                item_kind,
                item_id,
                element_kind,
                element,
                occurrences,
            })
            .collect()
    }

    /// Each term, hashtag, account and emoji of the distinct `texts` with its count, and the
    /// positions of the terms found.
    fn count_elements(&self, texts: &[String]) -> (BTreeMap<(ElementKind, String), u32>, BTreeSet<usize>) {
        let mut counts: BTreeMap<(ElementKind, String), u32> = BTreeMap::new();
        let mut terms_found = BTreeSet::new();
        for text in texts.iter().collect::<BTreeSet<_>>() {
            for position in self.matcher.terms_in(text) {
                if self.terms[position].themes.is_empty() {
                    continue; // an ignored phrase: its words are used up, nothing is counted
                }
                terms_found.insert(position);
                *counts
                    .entry((ElementKind::Term, self.terms[position].term.clone()))
                    .or_default() += 1;
            }
            let marks = [
                (ElementKind::Hashtag, text_marks::hashtags_in(text)),
                (ElementKind::AccountMention, text_marks::account_mentions_in(text)),
                (ElementKind::Emoji, text_marks::emojis_in(text)),
            ];
            for (element_kind, found) in marks {
                for element in found {
                    *counts.entry((element_kind, element)).or_default() += 1;
                }
            }
        }
        (counts, terms_found)
    }

    /// The themes of the terms at `positions`, each once.
    fn themes_of(&self, positions: &BTreeSet<usize>) -> BTreeSet<String> {
        positions
            .iter()
            .flat_map(|position| self.terms[*position].themes.iter().cloned())
            .collect()
    }
}

#[cfg(test)]
mod tests;
