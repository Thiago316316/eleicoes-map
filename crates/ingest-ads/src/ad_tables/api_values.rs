//! Reading the values the API sends as text, checked so a format change stops the run.
//!
//! # What this file does, function by function
//!
//! 1. [`parse_id`]: digits only → a number.
//! 2. [`range`]: a lower–upper range, either bound possibly missing.
//! 3. [`parse_share`]: `"0.067639"` or `"1.0E-6"`, within 0–1.
//! 4. [`iso_date`]: `yyyy-mm-dd`, checked and kept.

use anyhow::{Context, Result, bail, ensure};

use super::raw_ad::RawRange;

/// An id sent as text: digits only.
pub(super) fn parse_id(text: &str) -> Result<u64> {
    ensure!(
        !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()),
        "not an id: {text:?}"
    );
    Ok(text.parse()?)
}

/// `{"lower_bound": "100", "upper_bound": "199"}` → (100, 199). A missing range or bound
/// stays `None`; a bound that isn't a whole number is an error.
pub(super) fn range(raw: Option<&RawRange>) -> Result<(Option<u64>, Option<u64>)> {
    let Some(raw) = raw else {
        return Ok((None, None));
    };
    let bound = |text: &Option<String>| text.as_deref().map(parse_id).transpose();
    let (lower, upper) = (bound(&raw.lower_bound)?, bound(&raw.upper_bound)?);
    if let (Some(lower), Some(upper)) = (lower, upper) {
        ensure!(lower <= upper, "range {lower}–{upper} is upside down");
    }
    Ok((lower, upper))
}

/// A share sent as text, `"0.067639"` or `"1.0E-6"`, checked to be within 0–1.
pub(super) fn parse_share(text: &str) -> Result<f64> {
    let share: f64 = text.parse().with_context(|| format!("not a share: {text:?}"))?;
    ensure!((0.0..=1.0).contains(&share), "share {share} is outside 0–1");
    Ok(share)
}

/// The API sends `yyyy-mm-dd`; that is kept as is, after checking it.
pub(super) fn iso_date(text: &str) -> Result<String> {
    let is_iso_date = text.len() == 10
        && text.char_indices().all(|(position, character)| {
            if position == 4 || position == 7 {
                character == '-'
            } else {
                character.is_ascii_digit()
            }
        });
    if !is_iso_date {
        bail!("not a yyyy-mm-dd date: {text:?}");
    }
    Ok(text.to_owned())
}
