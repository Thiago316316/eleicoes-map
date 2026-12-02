//! A found token → a checked username, and the usernames of one value gathered once each.
//!
//! # What this file does, function by function
//!
//! 1. [`gather_usernames`]: the usernames of several candidates, and the first rejection.
//!    - [`push_unique`]: adds a username once.
//! 2. [`clean`]: strips `@` and trailing punctuation, checks Instagram's rules.

use std::sync::LazyLock;

use regex::Regex;

use super::{Extraction, Handle, UsernameSource};

/// Instagram's rules: 1–30 characters, letters, digits, `.` and `_` only.
static VALID_USERNAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9._]{1,30}$").unwrap());

/// Words that can be left over in text forms but are never a username.
const NOT_USERNAMES: &[&str] = &["instagram", "insta", "https", "http", "www", "com"];

/// Each accepted username once (in order), and the first rejection.
pub(super) fn gather_usernames(
    results: impl IntoIterator<Item = Result<String, Extraction>>,
    source: UsernameSource,
) -> (Vec<Handle>, Option<Extraction>) {
    let mut found = Vec::new();
    let mut rejection = None;
    for result in results {
        match result {
            Ok(username) => push_unique(&mut found, username, source),
            Err(reason) => {
                rejection.get_or_insert(reason);
            }
        }
    }
    (found, rejection)
}

/// Strips `@` and trailing punctuation, then checks Instagram's username rules.
pub(super) fn clean(token: &str) -> Result<String, Extraction> {
    let cleaned = token
        .trim_start_matches('@')
        // Trailing `.`: Instagram usernames can't end with a period, so in
        // `arthurcostarioboo.` it's the end of a sentence. (To confirm with the API.)
        // `¿` is how the TSE's own conversion garbled some characters.
        .trim_end_matches(|character: char| ".,;:!)/@'\"*¿".contains(character));
    if cleaned.is_empty() || NOT_USERNAMES.contains(&cleaned) {
        return Err(Extraction::NoHandle);
    }
    if !VALID_USERNAME.is_match(cleaned) || cleaned.starts_with('.') || cleaned.contains("..") {
        return Err(Extraction::Invalid(cleaned.to_owned()));
    }
    Ok(cleaned.to_owned())
}

/// Adds `username` unless it is already there (the first source is kept).
fn push_unique(found: &mut Vec<Handle>, username: String, source: UsernameSource) {
    if !found.iter().any(|handle| handle.username == username) {
        found.push(Handle { username, source });
    }
}
