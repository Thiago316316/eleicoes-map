//! The marks in a text that aren't words: hashtags, tagged accounts and emojis.
//!
//! # What this file does, function by function
//!
//! 1. [`hashtags_in`]: every `#tag`, folded.
//!    - [`hashtag_key`]: a tag lowercase, accents folded, without separators.
//!    - [`marked_runs`]: the runs that follow a mark (`#`, `@`), where the mark starts a word.
//! 2. [`account_mentions_in`]: every `@account`, lowercase (an e-mail's `@` is not one).
//!    - [`marked_runs`]: see above.
//! 3. [`emojis_in`]: every emoji, a flag or a joined sequence as one, without its modifiers.
//!    - [`without_emoji_modifiers`]: see 4.
//!    - [`is_emoji`]: a character that is an emoji or part of one.
//!    - [`is_regional_indicator`]: half of a flag.
//! 4. [`without_emoji_modifiers`]: a text without variation selectors (U+FE0F: `✝️` → `✝`) and skin
//!    tones (`🙏🏽` → `🙏`), so every spelling of an emoji meets the list's.
//!    - [`is_skin_tone`]: one of the five skin tones.

use tables::name_text::normalize;

/// Joins two emojis into one (👨‍👩‍👧).
const ZERO_WIDTH_JOINER: char = '\u{200D}';
/// Asks for the emoji look of the character before it; dropped.
const VARIATION_SELECTOR: char = '\u{FE0F}';

/// Every hashtag of `text`, as `#` and its [`hashtag_key`], in order.
pub fn hashtags_in(text: &str) -> Vec<String> {
    marked_runs(text, '#', |character| {
        character.is_alphanumeric() || character == '_'
    })
    .into_iter()
    .map(|tag| format!("#{}", hashtag_key(&tag)))
    .collect()
}

/// A tag lowercase, accents folded, letters and digits only (`BrasilAcimaDeTudo` → `brasilacimadetudo`).
pub fn hashtag_key(tag: &str) -> String {
    normalize(tag).replace(' ', "").to_lowercase()
}

/// Every tagged account of `text`, as `@` and its name lowercase, in order.
pub fn account_mentions_in(text: &str) -> Vec<String> {
    marked_runs(text, '@', |character| {
        character.is_ascii_alphanumeric() || matches!(character, '.' | '_')
    })
    .into_iter()
    .map(|account| format!("@{}", account.trim_end_matches('.').to_lowercase()))
    .filter(|mention| mention.len() > 1)
    .collect()
}

/// The non-empty runs of characters kept by `belongs` right after `mark`, when the mark doesn't
/// follow a letter or digit (`ana@site.com` has no account).
fn marked_runs(text: &str, mark: char, belongs: impl Fn(char) -> bool) -> Vec<String> {
    let mut runs = Vec::new();
    let mut previous: Option<char> = None;
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character == mark && !previous.is_some_and(char::is_alphanumeric) {
            let mut run = String::new();
            while let Some(&next) = characters.peek().filter(|next| belongs(**next)) {
                run.push(next);
                characters.next();
            }
            if !run.is_empty() {
                runs.push(run);
            }
        }
        previous = Some(character);
    }
    runs
}

/// Every emoji of `text`, in order, without modifiers. Two regional indicators are one flag (🇧🇷); a
/// zero width joiner joins the next emoji to the current one.
pub fn emojis_in(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut joining = false;
    let mut half_flag = false;
    for character in without_emoji_modifiers(text).chars() {
        let continues = joining || (half_flag && is_regional_indicator(character));
        match (character, found.last_mut()) {
            (ZERO_WIDTH_JOINER, Some(current)) => {
                current.push(ZERO_WIDTH_JOINER);
                joining = true;
            }
            (_, Some(current)) if continues && is_emoji(character) => {
                current.push(character);
                half_flag = false;
                joining = false;
            }
            _ if is_emoji(character) => {
                found.push(character.to_string());
                half_flag = is_regional_indicator(character);
                joining = false;
            }
            _ => (half_flag, joining) = (false, false),
        }
    }
    // A joiner with no emoji after it joins nothing.
    found
        .into_iter()
        .map(|emoji| emoji.trim_end_matches(ZERO_WIDTH_JOINER).to_owned())
        .collect()
}

/// A character that is an emoji or part of one: pictographs, symbols, dingbats, flags.
const fn is_emoji(character: char) -> bool {
    matches!(character,
        '\u{1F000}'..='\u{1FAFF}' | '\u{2600}'..='\u{27BF}' | '\u{2B00}'..='\u{2BFF}' | '\u{2300}'..='\u{23FF}'
        | '\u{3030}' | '\u{303D}' | '\u{3297}' | '\u{3299}')
}

/// One of the 26 letters that make a flag in pairs.
const fn is_regional_indicator(character: char) -> bool {
    matches!(character, '\u{1F1E6}'..='\u{1F1FF}')
}

/// The text without variation selectors and skin tones.
pub fn without_emoji_modifiers(text: &str) -> String {
    text.chars()
        .filter(|character| *character != VARIATION_SELECTOR && !is_skin_tone(*character))
        .collect()
}

/// A skin tone, which changes the emoji before it.
const fn is_skin_tone(character: char) -> bool {
    matches!(character, '\u{1F3FB}'..='\u{1F3FF}')
}
