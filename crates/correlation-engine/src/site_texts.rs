//! Step 13a: a text as the site shows it (`docs/site_data.md` §8, decided 14/12/2026). Links, e-mails,
//! `@mentions` and phone numbers are removed, and spaces are tidied. The text is then cut at
//! [`CUT_LENGTH`] characters on a word boundary. The whole text stays only in `data/processed/`.
//!
//! # What this file does, function by function
//!
//! 1. [`site_text`]: one text for the site; none when nothing is left.
//!    1. [`without_private_parts`]: e-mails, links, `@mentions`, then phone numbers removed.
//!       - [`is_year_range`]: `2023-2026`, shaped like a phone number but not one.
//!    2. [`tidy_spaces`]: runs of spaces as one, none at a line's ends, at most one blank line.
//!    3. [`cut_text`]: at most [`CUT_LENGTH`] characters, ending in `…` when cut.
//!
//! # Why each part goes
//!
//! `@mentions` and phone numbers may belong to private people (security #11). E-mails are personal data.
//! Links lead to third-party pages and may carry tracking codes. E-mails go first (their domain looks
//! like a link), then links (one can hold an `@`), then `@mentions`. A link keeps the punctuation after it.

use std::sync::LazyLock;

use regex::{Captures, Regex};

/// The longest text the site shows, in characters, `…` included.
pub const CUT_LENGTH: usize = 280;

/// Links: with a scheme, with `www.`, or a bare domain of a common ending (`bit.ly/x`, `lula.com.br`).
static LINKS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:\b(?:https?://|www\.)\S*[^\s.,;:!?)])|(?:\b(?:[a-z0-9-]+\.)+(?:com|net|org|br|gov|leg|jus|me|io|ly|ee|link|site|app|info)\b(?:/\S*[^\s.,;:!?)])?)",
    )
    .expect("the links pattern is valid")
});
/// E-mails.
static EMAILS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+").expect("the e-mails pattern is valid"));
/// Instagram `@mentions`: letters, digits, `_` and `.`, never ending in `.`.
static MENTIONS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"@[\w.]*\w").expect("the mentions pattern is valid"));
/// Brazilian phone numbers: `0800`, an area code in parentheses, `9876-5432` (maybe after `+55` or an area
/// code; a mobile's first `9` maybe apart, `9.8765-4321`), `+55` then digits, or 10 to 13 digits in a row.
static PHONES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\b0800[\s.-]?\d{3}[\s.-]?\d{4}\b",
        r"|(?:\+\s?55\s?)?\(\s?\d{2}\s?\)\s?(?:9[\s.]?)?\d{4}[\s.-]?\d{4}\b",
        r"|(?:\+\s?55\s?)?(?:\b\d{2}\s)?\b(?:9[\s.]?)?\d{4}-\d{4}\b",
        r"|\+\s?55\s?\d{2}\s?9?\d{4}[\s.-]?\d{4}\b",
        r"|\b\d{10,13}\b",
    ))
    .expect("the phones pattern is valid")
});
/// Two years joined by `-`.
static YEAR_RANGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:19|20)\d{2}-(?:19|20)\d{2}$").expect("the year pattern is valid"));

/// `text` as the site shows it; none when nothing is left once the private parts are removed.
pub fn site_text(text: &str) -> Option<String> {
    let tidy = tidy_spaces(&without_private_parts(text));
    (!tidy.is_empty()).then(|| cut_text(&tidy))
}

/// `text` without e-mails, links, `@mentions` and phone numbers (a year range stays).
fn without_private_parts(text: &str) -> String {
    let text = EMAILS.replace_all(text, "");
    let text = LINKS.replace_all(&text, "");
    let text = MENTIONS.replace_all(&text, "");
    let phones_removed = PHONES.replace_all(&text, |found: &Captures| {
        let matched = &found[0];
        if is_year_range(matched) {
            matched.to_owned()
        } else {
            String::new()
        }
    });
    phones_removed.into_owned()
}

/// `2023-2026`: two years, not a phone number.
fn is_year_range(matched: &str) -> bool {
    YEAR_RANGE.is_match(matched)
}

/// Each line's runs of spaces as one space, none at its ends; at most one blank line in a row; no blank
/// lines at the start or end.
fn tidy_spaces(text: &str) -> String {
    let mut tidy = String::new();
    let mut blank_lines = 0;
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.is_empty() {
            blank_lines += 1;
            continue;
        }
        if !tidy.is_empty() {
            tidy.push_str(if blank_lines > 0 { "\n\n" } else { "\n" });
        }
        tidy.push_str(&words.join(" "));
        blank_lines = 0;
    }
    tidy
}

/// `text` when it fits in [`CUT_LENGTH`] characters; else its start, cut at the last space that fits,
/// with `…` added.
fn cut_text(text: &str) -> String {
    if text.chars().count() <= CUT_LENGTH {
        return text.to_owned();
    }
    let start: String = text.chars().take(CUT_LENGTH - 1).collect();
    let cut_at = start.rfind(char::is_whitespace).filter(|position| *position > 0);
    let kept = cut_at.map_or(start.as_str(), |position| &start[..position]);
    format!("{}…", kept.trim_end())
}

#[cfg(test)]
mod tests;
