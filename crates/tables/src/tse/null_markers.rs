//! How the TSE writes "no value", turned into a real null (`None`).
//! These live here, not in `ingest-tse`, because the table structs use them.

/// TSE files write "no value" as `#NULO`, `#NULO#`, `#NE` or `#NE#` (text).
/// Use with `#[serde(deserialize_with = "null_text")]` on an `Option<String>` field.
pub fn null_text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let value: Option<String> = serde::Deserialize::deserialize(d)?;
    Ok(value.filter(|v| !matches!(v.as_str(), "#NULO" | "#NULO#" | "#NE" | "#NE#" | "")))
}

/// Same as [`null_text`] for number codes, where the TSE writes `-1` for "no value".
///
/// Side effect: `serde_arrow` works out the column type from what the field
/// *deserializes*, which here is an `i64` (to accept `-1`). So these columns
/// are `BIGINT` in Parquet, not `UINTEGER` like the `u32` in the struct.
pub fn null_code<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    let value: Option<i64> = serde::Deserialize::deserialize(d)?;
    Ok(value.and_then(|v| u32::try_from(v).ok()))
}
