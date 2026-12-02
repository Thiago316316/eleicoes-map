//! A Parquet file writer for any serde struct, one row at a time.
//!
//! # What this file does, function by function
//!
//! 1. [`ParquetSink::for_table`]: starts writing the file of a [`Table`] for one year.
//!    - [`ParquetSink::create`]: the same for any path, in batches of [`BATCH_ROWS`].
//!      - [`ParquetSink::with_batch_rows`]: the same with any batch size (tests use 2).
//!        - [`schema_fields`]: the columns, worked out from the struct.
//!        - [`open_part_writer`]: a Parquet writer on a fresh `<destination>.part`.
//!          - [`writer_properties`]: Snappy, one row group per batch.
//! 2. [`ParquetSink::push`]: adds one row; every `batch_rows` rows, writes a batch.
//!    - [`ParquetSink::flush`]: writes the rows collected so far as one row group.
//! 3. [`ParquetSink::finish`]: writes the last batch and the footer, then renames into place.
//!
//! # How it works
//!
//! In step 5 we built each Arrow column by hand (one array per field; see that commit to
//! understand what happens underneath). That doesn't scale to more tables, or to files too big
//! to hold in memory. Here:
//! - the **schema** (column names and types) is worked out from the struct itself by
//!   `serde_arrow`: a `u64` field becomes a UInt64 column, an `Option<String>` a nullable text
//!   column, and so on;
//! - rows are added with [`ParquetSink::push`] and written in batches of [`BATCH_ROWS`], so
//!   memory stays flat even for 6.7 million rows;
//! - the file is written to `<destination>.part` and renamed on [`ParquetSink::finish`],
//!   through `safe_fs` like every other write.

use std::fs::File;
use std::io::BufWriter;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use arrow_schema::{FieldRef, Schema};
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_arrow::ArrayBuilder;
use serde_arrow::schema::{SchemaLike, TracingOptions};

use files::safe_fs;

use crate::Table;

/// Rows per batch (and per Parquet row group). Big enough to compress well,
/// small enough to keep memory low.
pub const BATCH_ROWS: usize = 100_000;

pub struct ParquetSink<Row> {
    root: PathBuf,
    destination: PathBuf,
    part: PathBuf,
    writer: ArrowWriter<BufWriter<File>>,
    builder: ArrayBuilder,
    batch_rows: usize,
    pending: usize,
    written: usize,
    _row_type: PhantomData<fn(&Row)>,
}

impl<Row: Serialize + DeserializeOwned> ParquetSink<Row> {
    /// Starts writing the file of table `Row` for `year` (see [`crate::path`]).
    pub fn for_table(root: &Path, year: u16) -> Result<Self>
    where
        Row: Table,
    {
        Self::create(root, &crate::path::<Row>(root, year))
    }

    /// Starts writing `destination` (below the data folder `root`).
    pub fn create(root: &Path, destination: &Path) -> Result<Self> {
        Self::with_batch_rows(root, destination, BATCH_ROWS)
    }

    fn with_batch_rows(root: &Path, destination: &Path, batch_rows: usize) -> Result<Self> {
        let fields = schema_fields::<Row>()?;
        let part = safe_fs::part_path(destination);
        let writer = open_part_writer(root, destination, &part, &fields, batch_rows)?;
        Ok(Self {
            root: root.to_owned(),
            destination: destination.to_owned(),
            part,
            writer,
            builder: ArrayBuilder::from_arrow(&fields)?,
            batch_rows,
            pending: 0,
            written: 0,
            _row_type: PhantomData,
        })
    }

    /// Adds one row. Every `BATCH_ROWS` rows, a batch is written to the file.
    pub fn push(&mut self, row: &Row) -> Result<()> {
        self.builder.push(row)?;
        self.pending += 1;
        if self.pending >= self.batch_rows {
            self.flush()?;
        }
        Ok(())
    }

    /// Writes the rows collected so far as one batch (one Parquet row group).
    fn flush(&mut self) -> Result<()> {
        if self.pending == 0 {
            return Ok(());
        }
        // `to_record_batch` takes the collected rows out of the builder,
        // leaving it empty for the next batch.
        let batch = self.builder.to_record_batch()?;
        self.writer
            .write(&batch)
            .with_context(|| format!("writing {}", self.part.display()))?;
        self.written += self.pending;
        self.pending = 0;
        Ok(())
    }

    /// Writes the last batch and the Parquet footer, then renames the file into
    /// place. Returns the number of rows written. If `finish` is never called
    /// (an error earlier), only the `.part` file is left: the old file stays.
    pub fn finish(mut self) -> Result<usize> {
        self.flush()?;
        let part_file = self
            .writer
            .into_inner()
            .with_context(|| format!("finishing {}", self.part.display()))?;
        safe_fs::commit(&self.root, part_file, &self.part, &self.destination)?;
        println!("wrote {} ({} rows)", self.destination.display(), self.written);
        Ok(self.written)
    }
}

/// The columns of `Row`, worked out from the struct by `serde_arrow`.
fn schema_fields<Row: Serialize + DeserializeOwned>() -> Result<Vec<FieldRef>> {
    let options = TracingOptions::default()
        // Plain `Utf8` text columns, like the step 5 tables.
        .strings_as_large_utf8(false)
        // Enums like `UsernameSource::Link` are stored as the text "link".
        .enums_without_data_as_strings(true);
    Vec::<FieldRef>::from_type::<Row>(options).context("working out the Parquet schema from the struct")
}

/// A Parquet writer with `fields` as columns, on a fresh `part` file next to `destination`.
fn open_part_writer(
    root: &Path,
    destination: &Path,
    part: &Path,
    fields: &[FieldRef],
    batch_rows: usize,
) -> Result<ArrowWriter<BufWriter<File>>> {
    if let Some(parent) = destination.parent() {
        safe_fs::create_dir_all(root, parent)?;
    }
    let part_file = safe_fs::create_fresh(root, part)?;
    let schema = Arc::new(Schema::new(fields.to_vec()));
    Ok(ArrowWriter::try_new(
        part_file,
        schema,
        Some(writer_properties(batch_rows)),
    )?)
}

/// Snappy compression, and one row group per batch. The default (~1M rows) made the writer
/// hold 10 of our batches in memory before writing them out.
fn writer_properties(batch_rows: usize) -> WriterProperties {
    WriterProperties::builder()
        .set_compression(Compression::SNAPPY)
        .set_max_row_group_row_count(Some(batch_rows))
        .build()
}

#[cfg(test)]
mod tests;
