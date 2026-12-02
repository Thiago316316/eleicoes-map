//! Reading a table back into its struct: the other direction of [`crate::sink`].
//!
//! # What this file does, function by function
//!
//! 1. [`read_all`]: the whole table in memory (small tables).
//!    - [`read_batches`]: the table in batches of [`BATCH_ROWS`] rows (big tables).
//!      - [`read_file`]: the same for any Parquet file path.
//!
//! `serde_arrow` turns each Arrow batch back into a `Vec<Row>`. For big tables
//! (6.7M vote rows) use [`read_batches`], which holds one batch at a time.

use std::fs::File;
use std::path::Path;

use anyhow::{Context, Result};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

use crate::Table;
use crate::sink::BATCH_ROWS;

/// Reads the table in batches of up to [`BATCH_ROWS`] rows.
///
/// `+ use<Row>`: in edition 2024 an `impl Iterator` return type is assumed to
/// borrow every argument (`root` here). The iterator owns its file and path,
/// so `use<Row>` says it borrows nothing and can outlive `root`.
pub fn read_batches<Row: Table>(
    root: &Path,
    year: u16,
) -> Result<impl Iterator<Item = Result<Vec<Row>>> + use<Row>> {
    let path = crate::path::<Row>(root, year);
    read_file(&path)
}

/// Reads the whole table into memory. Fine for small tables (candidates,
/// usernames); for votes, prefer [`read_batches`].
pub fn read_all<Row: Table>(root: &Path, year: u16) -> Result<Vec<Row>> {
    let mut rows = Vec::new();
    for batch in read_batches(root, year)? {
        rows.extend(batch?);
    }
    Ok(rows)
}

/// Same as [`read_batches`] for any Parquet file.
pub(crate) fn read_file<Row: Table>(
    path: &Path,
) -> Result<impl Iterator<Item = Result<Vec<Row>>> + use<Row>> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)
        .with_context(|| format!("{} is not a Parquet file", path.display()))?
        .with_batch_size(BATCH_ROWS)
        .build()?;
    let path = path.to_owned();
    Ok(reader.map(move |batch| {
        let batch = batch.with_context(|| format!("reading {}", path.display()))?;
        serde_arrow::from_record_batch(&batch)
            .with_context(|| format!("{} doesn't match the struct", path.display()))
    }))
}
