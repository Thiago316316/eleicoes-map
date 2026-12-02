//! How the TSE writes "no value", turned into a real null (`None`).
//! These live here, not in `ingest-tse`, because the table structs use them.
//!
//! # What this file does, function by function
//!
//! 1. [`null_text`]: `#NULO`, `#NULO#`, `#NE`, `#NE#` or empty → `None`, any other text kept.
//! 2. [`null_code`]: a number code; `-1` (any negative) → `None`.
//! 3. [`null_id`]: the same for ids too big for a `u32`.

/// TSE files write "no value" as `#NULO`, `#NULO#`, `#NE` or `#NE#` (text).
/// Use with `#[serde(deserialize_with = "null_text")]` on an `Option<String>` field.
pub fn null_text<'de, Input: serde::Deserializer<'de>>(input: Input) -> Result<Option<String>, Input::Error> {
    let value: Option<String> = serde::Deserialize::deserialize(input)?;
    Ok(value.filter(|text| !matches!(text.as_str(), "#NULO" | "#NULO#" | "#NE" | "#NE#" | "")))
}

/// Same as [`null_code`] for IDs too big for a u32 (`SQ_CANDIDATO` and similar),
/// where the TSE writes `-1` for "no value".
pub fn null_id<'de, Input: serde::Deserializer<'de>>(input: Input) -> Result<Option<u64>, Input::Error> {
    let value: Option<i64> = serde::Deserialize::deserialize(input)?;
    Ok(value.and_then(|number| u64::try_from(number).ok()))
}

/// Same as [`null_text`] for number codes, where the TSE writes `-1` for "no value".
///
/// Side effect: `serde_arrow` works out the column type from what the field
/// *deserializes*, which here is an `i64` (to accept `-1`). So these columns
/// are `BIGINT` in Parquet, not `UINTEGER` like the `u32` in the struct.
pub fn null_code<'de, Input: serde::Deserializer<'de>>(input: Input) -> Result<Option<u32>, Input::Error> {
    let value: Option<i64> = serde::Deserialize::deserialize(input)?;
    Ok(value.and_then(|code| u32::try_from(code).ok()))
}
