//! Where a searched name shows in an ad, as whole words, with accents and case folded
//! (`tables::name_text::normalize`), and whether it shows only inside a longer ballot name.
//!
//! # What this file does, function by function
//!
//! 1. [`VisibleAdText::new`]: an ad's texts, page name and disclaimer, as words.
//!    - [`words_of`]: a text → its normalized words.
//! 2. [`longer_ballot_names`]: the other ballot names that contain the name (`CADU DE LULA`).
//!    - [`phrase_starts`]: where a phrase starts in a list of words.
//! 3. [`name_sighting`]: where the name shows, and where it shows outside the longer names.
//!    - [`shows_in_any`]: the name shows in one of the pieces of text.
//!      - [`shows_outside_longer_names`]: in one piece, at a place no longer name covers.
//!        - [`positions_inside_longer_names`]: the words that belong to a longer name.
//!        - [`phrase_starts`]: see above.
//! 4. [`NameSighting::only_inside_longer_names`]: it shows, but never outside a longer name.
//!
//! Each piece (one text of the ad, the page name, the disclaimer) is searched on its own, so a
//! name can't be made of the end of one text and the start of the next.

use tables::name_text::normalize;

/// What can be read of an ad, as normalized words: its texts (body, link title...) and, apart,
/// its page name and disclaimer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VisibleAdText {
    pub texts: Vec<Vec<String>>,
    pub page_names: Vec<Vec<String>>,
}

impl VisibleAdText {
    /// The texts and names, each normalized into words.
    pub fn new(texts: &[String], page_name: &str, disclaimer: Option<&str>) -> Self {
        let mut page_names = vec![words_of(page_name)];
        page_names.extend(disclaimer.map(words_of));
        Self {
            texts: texts.iter().map(|text| words_of(text)).collect(),
            page_names,
        }
    }
}

/// The text normalized (uppercase, no accents), split into words.
fn words_of(text: &str) -> Vec<String> {
    normalize(text)
        .split(' ')
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Where the name shows in an ad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameSighting {
    /// Somewhere in the texts or names, longer names included.
    pub anywhere: bool,
    /// In the texts, outside every longer name.
    pub in_texts: bool,
    /// In the page name or disclaimer, outside every longer name.
    pub in_page_names: bool,
}

impl NameSighting {
    /// The name shows, but only inside longer names: the hit was for another candidate.
    pub const fn only_inside_longer_names(self) -> bool {
        self.anywhere && !self.in_texts && !self.in_page_names
    }
}

/// Every other ballot name that contains `name` as whole words, as words (`CADU DE LULA` and
/// `LULA DA FONTE` for `LULA`). Each once.
pub fn longer_ballot_names(name: &str, ballot_names: &[String]) -> Vec<Vec<String>> {
    let name_words = words_of(name);
    let mut longer: Vec<Vec<String>> = ballot_names
        .iter()
        .map(|ballot_name| words_of(ballot_name))
        .filter(|words| *words != name_words && phrase_starts(words, &name_words).next().is_some())
        .collect();
    longer.sort();
    longer.dedup();
    longer
}

/// The positions in `words` where `phrase` starts. An empty phrase starts nowhere.
fn phrase_starts<'words>(
    words: &'words [String],
    phrase: &'words [String],
) -> impl Iterator<Item = usize> + 'words {
    let phrase_length = phrase.len().max(1);
    words
        .windows(phrase_length)
        .enumerate()
        .filter(move |(_, window)| !phrase.is_empty() && *window == phrase)
        .map(|(position, _)| position)
}

/// Where `name` shows in the ad, with and without the longer names.
pub fn name_sighting(name: &str, longer_names: &[Vec<String>], visible: &VisibleAdText) -> NameSighting {
    let name_words = words_of(name);
    NameSighting {
        anywhere: shows_in_any(&visible.texts, &name_words, &[])
            || shows_in_any(&visible.page_names, &name_words, &[]),
        in_texts: shows_in_any(&visible.texts, &name_words, longer_names),
        in_page_names: shows_in_any(&visible.page_names, &name_words, longer_names),
    }
}

/// The name shows outside the longer names in at least one piece.
fn shows_in_any(pieces: &[Vec<String>], name_words: &[String], longer_names: &[Vec<String>]) -> bool {
    pieces
        .iter()
        .any(|words| shows_outside_longer_names(words, name_words, longer_names))
}

/// The name starts somewhere in `words` where at least one of its words is outside every longer
/// name.
fn shows_outside_longer_names(words: &[String], name_words: &[String], longer_names: &[Vec<String>]) -> bool {
    let covered = positions_inside_longer_names(words, longer_names);
    phrase_starts(words, name_words).any(|start| {
        covered[start..start + name_words.len()]
            .iter()
            .any(|inside| !inside)
    })
}

/// For each word, whether it is part of a longer name.
fn positions_inside_longer_names(words: &[String], longer_names: &[Vec<String>]) -> Vec<bool> {
    let mut covered = vec![false; words.len()];
    for longer_name in longer_names {
        for start in phrase_starts(words, longer_name) {
            covered[start..start + longer_name.len()].fill(true);
        }
    }
    covered
}
