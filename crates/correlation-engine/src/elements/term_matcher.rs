//! Finds the theme terms in a text: phrases first, then single words, then hashtags and emojis.
//!
//! # What this file does, function by function
//!
//! 1. [`TermMatcher::new`]: the terms' patterns, indexed for the search.
//!    - [`word_forms::forms_of`]: each word of a term → the forms it matches.
//! 2. [`TermMatcher::terms_in`]: a text → the position (in the theme list) of each term found, once per
//!    time it is found.
//!    1. [`TermMatcher::word_terms_in`]: walks the words; at each word, the longest term that starts
//!       there wins and its words are used up (`graças a deus` hides `deus`).
//!       - [`WordTerm::matches_at`]: a term's words, in order, from a position.
//!    2. [`text_marks::hashtags_in`] and [`text_marks::emojis_in`]: the hashtag and emoji terms.

use std::collections::{BTreeSet, HashMap};

use super::{TermPattern, text_marks, word_forms};

/// A word or phrase term: the forms each of its words matches, and its position in the list.
struct WordTerm {
    forms_by_word: Vec<BTreeSet<String>>,
    position: usize,
}

impl WordTerm {
    /// Each word of the term matches the text's word at its place, from `start`.
    fn matches_at(&self, words: &[String], start: usize) -> bool {
        words.len() >= start + self.forms_by_word.len()
            && self
                .forms_by_word
                .iter()
                .zip(&words[start..])
                .all(|(forms, word)| forms.contains(word))
    }
}

/// The terms, by what they match.
pub struct TermMatcher {
    word_terms_by_first_form: HashMap<String, Vec<WordTerm>>,
    by_hashtag: HashMap<String, usize>,
    by_emoji: HashMap<String, usize>,
}

impl TermMatcher {
    /// Indexes `patterns`; a term's number is its position in the list. A word term is found from
    /// any form of its first word.
    pub fn new<'list>(patterns: impl Iterator<Item = &'list TermPattern>) -> Self {
        let mut matcher = Self {
            word_terms_by_first_form: HashMap::new(),
            by_hashtag: HashMap::new(),
            by_emoji: HashMap::new(),
        };
        for (position, pattern) in patterns.enumerate() {
            match pattern {
                TermPattern::Words(words) => {
                    let forms_by_word: Vec<BTreeSet<String>> =
                        words.iter().map(|word| word_forms::forms_of(word)).collect();
                    for first_form in forms_by_word.first().into_iter().flatten() {
                        let word_term = WordTerm {
                            forms_by_word: forms_by_word.clone(),
                            position,
                        };
                        matcher
                            .word_terms_by_first_form
                            .entry(first_form.clone())
                            .or_default()
                            .push(word_term);
                    }
                }
                TermPattern::Hashtag(tag) => _ = matcher.by_hashtag.insert(tag.clone(), position),
                TermPattern::Emoji(emoji) => _ = matcher.by_emoji.insert(emoji.clone(), position),
            }
        }
        matcher
    }

    /// The terms found in `text`, a term once per time found.
    pub fn terms_in(&self, text: &str) -> Vec<usize> {
        let mut found = self.word_terms_in(&word_forms::words_in(text));
        let hashtags = text_marks::hashtags_in(text);
        found.extend(hashtags.iter().filter_map(|hashtag| self.by_hashtag.get(hashtag)));
        let emojis = text_marks::emojis_in(text);
        found.extend(emojis.iter().filter_map(|emoji| self.by_emoji.get(emoji)));
        found
    }

    /// The word terms in `words`: at each position the longest that matches (the first in the list
    /// on a tie), without overlaps.
    fn word_terms_in(&self, words: &[String]) -> Vec<usize> {
        let mut found = Vec::new();
        let mut start = 0;
        while start < words.len() {
            let longest = self
                .word_terms_by_first_form
                .get(&words[start])
                .into_iter()
                .flatten()
                .filter(|word_term| word_term.matches_at(words, start))
                .max_by_key(|word_term| {
                    (
                        word_term.forms_by_word.len(),
                        std::cmp::Reverse(word_term.position),
                    )
                });
            match longest {
                Some(word_term) => {
                    found.push(word_term.position);
                    start += word_term.forms_by_word.len();
                }
                None => start += 1,
            }
        }
        found
    }
}
