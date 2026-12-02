//! How the TSE writes dates and money, turned into values we can compute with.
//! Used only by the CSV row structs: the table structs store the converted
//! values as plain fields. (`serde_arrow` works out a table's schema by
//! deserializing the struct with dummy values like `""`, which these parsers
//! rightly refuse; and reading the Parquet back would feed them ISO dates.)
//!
//! # What this file does, function by function
//!
//! 1. [`parse_brazilian_date`]: `"04/09/2026"` → `"2026-09-04"`.
//!    - [`brazilian_date`], [`optional_brazilian_date`]: the same as serde helpers for columns.
//! 2. [`parse_amount_in_cents`]: `"1140,50"` → `114050` centavos.
//!    - [`amount_in_cents`]: the same as a serde helper.
//!
//! - Dates: `"04/09/2026"` (day/month/year) -> `"2026-09-04"` (ISO 8601). Text,
//!   not a date type, to keep the tables crate free of a date library; DuckDB
//!   reads it as a date with `::date`.
//! - Money: `"1140,50"` (comma for decimals, no thousands separator) -> `114050`,
//!   an integer number of **centavos**. Never a float: sums of floats drift
//!   (0.1 + 0.2 != 0.3), and these sums are compared with other sources.

use serde::de::Error;

/// `"dd/mm/yyyy"` -> `"yyyy-mm-dd"`, or `None` if the text isn't such a date.
pub fn parse_brazilian_date(text: &str) -> Option<String> {
    let mut parts = text.split('/');
    let (day, month, year) = (parts.next()?, parts.next()?, parts.next()?);
    let all_digits =
        |part: &str, length: usize| part.len() == length && part.bytes().all(|byte| byte.is_ascii_digit());
    if parts.next().is_some() || !all_digits(day, 2) || !all_digits(month, 2) || !all_digits(year, 4) {
        return None;
    }
    let day_number: u8 = day.parse().ok()?;
    let month_number: u8 = month.parse().ok()?;
    if !(1..=31).contains(&day_number) || !(1..=12).contains(&month_number) {
        return None;
    }
    Some(format!("{year}-{month}-{day}"))
}

/// `"1140,50"` -> `114050` centavos; `"-3,00"` -> `-300`. Exactly two decimals
/// are required (every amount in the 2026 files has them), so an unexpected
/// format is an error instead of a wrong number.
pub fn parse_amount_in_cents(text: &str) -> Option<i64> {
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (reais, centavos) = unsigned.split_once(',')?;
    let all_digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if !all_digits(reais) || centavos.len() != 2 || !all_digits(centavos) {
        return None;
    }
    let total = reais
        .parse::<i64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(centavos.parse::<i64>().ok()?)?;
    Some(if negative { -total } else { total })
}

/// Serde helper: a TSE date column -> ISO text. Use with
/// `#[serde(deserialize_with = "brazilian_date")]` on a `String` field.
pub fn brazilian_date<'de, Input: serde::Deserializer<'de>>(input: Input) -> Result<String, Input::Error> {
    let text: String = serde::Deserialize::deserialize(input)?;
    parse_brazilian_date(&text)
        .ok_or_else(|| Input::Error::custom(format!("not a dd/mm/yyyy date: {text:?}")))
}

/// Same as [`brazilian_date`] for a column that may be empty (`None`).
pub fn optional_brazilian_date<'de, Input: serde::Deserializer<'de>>(
    input: Input,
) -> Result<Option<String>, Input::Error> {
    let text: Option<String> = serde::Deserialize::deserialize(input)?;
    match text.as_deref() {
        None | Some("") => Ok(None),
        Some(value) => parse_brazilian_date(value)
            .map(Some)
            .ok_or_else(|| Input::Error::custom(format!("not a dd/mm/yyyy date: {value:?}"))),
    }
}

/// Serde helper: a TSE money column -> centavos. Use with
/// `#[serde(deserialize_with = "amount_in_cents")]` on an `i64` field.
pub fn amount_in_cents<'de, Input: serde::Deserializer<'de>>(input: Input) -> Result<i64, Input::Error> {
    let text: String = serde::Deserialize::deserialize(input)?;
    parse_amount_in_cents(&text)
        .ok_or_else(|| Input::Error::custom(format!("not an amount like 1140,50: {text:?}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_become_iso() {
        assert_eq!(parse_brazilian_date("04/09/2026").as_deref(), Some("2026-09-04"));
        for bad in [
            "4/9/2026",
            "2026-09-04",
            "32/01/2026",
            "01/13/2026",
            "01/01/26",
            "01/01/2026/1",
            "",
        ] {
            assert_eq!(parse_brazilian_date(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn amounts_become_centavos() {
        assert_eq!(parse_amount_in_cents("0,50"), Some(50));
        assert_eq!(parse_amount_in_cents("1140,00"), Some(114_000));
        assert_eq!(parse_amount_in_cents("350000,25"), Some(35_000_025));
        assert_eq!(parse_amount_in_cents("-3,10"), Some(-310));
        for bad in ["1.140,00", "1140", "1140,5", "1140.50", ",50", "abc,00", ""] {
            assert_eq!(parse_amount_in_cents(bad), None, "{bad:?}");
        }
    }
}
