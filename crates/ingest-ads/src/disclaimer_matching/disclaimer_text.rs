//! The text of a disclaimer: normalized, and searched for the year, CNPJs and offices.
//!
//! # What this file does, function by function
//!
//! 1. [`texts_after_election_year`]: the text after each `2026` (where the name should start).
//! 2. [`cnpjs_in`]: every 14-digit number, read through a CNPJ's punctuation.
//! 3. [`first_office_named`]: the first office written in a text.
//! 4. [`office_at_start`]: the office a text without spaces starts with.
//!
//! The text is first normalized by `tables::name_text::normalize` (uppercase, plain Latin letters,
//! one space between words), shared with the engine's name search (step 12b).

/// The year a 2026 campaign disclaimer must name. Also keeps out the 2022 campaigns
/// that the Report's "all dates" file still lists.
const ELECTION_YEAR_TEXT: &str = "2026";
const CNPJ_DIGITS: usize = 14;

/// Words that can come between `2026` and the name (`2026 ELEICAO ANA ...`).
const ELECTION_WORDS: &[&str] = &["ELEICAO", "ELEICOES"];

/// The office as campaigns write it after the name, and the TSE office code
/// (see `tables::tse::Candidate::office_code`). After `normalize`, so no accents or hyphens.
const OFFICE_WORDS: &[(&str, u8)] = &[
    ("VICE PRESIDENTE", 2),
    ("PRESIDENTE", 1),
    ("VICE GOVERNADOR", 4),
    ("GOVERNADOR", 3),
    ("SENADOR", 5),
    ("DEPUTADO FEDERAL", 6),
    ("DEPUTADA FEDERAL", 6),
    ("DEPUTADO ESTADUAL", 7),
    ("DEPUTADA ESTADUAL", 7),
    ("DEPUTADO DISTRITAL", 8),
    ("DEPUTADA DISTRITAL", 8),
];

/// The text after each `2026` that stands alone as the year (not inside a longer number),
/// skipping an election word that comes after it (`2026 ELEICAO ANA...`).
pub(super) fn texts_after_election_year(normalized: &str) -> impl Iterator<Item = &str> {
    normalized
        .match_indices(ELECTION_YEAR_TEXT)
        .filter_map(|(position, _)| {
            let before = &normalized[..position];
            let after = &normalized[position + ELECTION_YEAR_TEXT.len()..];
            // Part of a longer number (a CNPJ, a phone), not the year.
            if before.ends_with(|character: char| character.is_ascii_digit())
                || after.starts_with(|character: char| character.is_ascii_digit())
            {
                return None;
            }
            // `ELEICAO2026MARCIO` normalizes to one word: the name may start right after.
            let mut after = after.trim_start();
            // Skip the word, but not the start of a name like `ELEICAOS`.
            for election_word in ELECTION_WORDS {
                if let Some(rest) = after.strip_prefix(election_word)
                    && (rest.is_empty() || rest.starts_with(' '))
                {
                    after = rest.trim_start();
                }
            }
            Some(after)
        })
}

/// Every 14-digit number in the text, reading through the `.`, `/` and `-` of a
/// formatted CNPJ (`68.599.459/0001-97` -> `68599459000197`).
pub(super) fn cnpjs_in(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut digits = String::new();
    // A trailing space ends the last number.
    for character in text.chars().chain([' ']) {
        if character.is_ascii_digit() {
            digits.push(character);
        } else if matches!(character, '.' | '/' | '-') && !digits.is_empty() {
            continue;
        } else {
            if digits.len() == CNPJ_DIGITS {
                found.push(digits.clone());
            }
            digits.clear();
        }
    }
    found
}

/// The office named first in the text, as a TSE office code.
pub(super) fn first_office_named(normalized_text: &str) -> Option<u8> {
    let padded = format!(" {normalized_text} ");
    OFFICE_WORDS
        .iter()
        .filter_map(|(words, office_code)| {
            // Whole words only, but `SENADOR` also finds `SENADORA`.
            padded
                .find(&format!(" {words}"))
                .map(|position| (position, *office_code))
        })
        .min_by_key(|(position, _)| *position)
        .map(|(_, office_code)| office_code)
}

/// The office at the very start of a text without spaces (`DEPUTADOFEDERAL...`).
pub(super) fn office_at_start(text_without_spaces: &str) -> Option<u8> {
    OFFICE_WORDS
        .iter()
        .find(|(words, _)| text_without_spaces.starts_with(&words.replace(' ', "")))
        .map(|(_, office_code)| *office_code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cnpjs_are_read_through_their_punctuation() {
        assert_eq!(cnpjs_in("CNPJ:68.552.869/0001-82 x"), vec!["68552869000182"]);
        // 13 and 15 digits are not CNPJs; "- 68..." starts a new number.
        assert_eq!(cnpjs_in("6855286900018 685528690001820"), Vec::<String>::new());
        assert_eq!(cnpjs_in("SENADOR - 68.306.266/0001-09"), vec!["68306266000109"]);
    }
}
