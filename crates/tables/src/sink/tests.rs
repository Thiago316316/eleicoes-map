//! Tests of [`super::ParquetSink`]: batches and nulls here; every table read back equal in the
//! files below, one per source.
//!
//! # What this file does, function by function
//!
//! 1. [`temporary_root`]: an empty data folder for one test.
//! 2. [`write_and_read_back`]: writes rows as a table, reads them back (used by every file below).
//! 3. [`read_numbers`]: the `number` column of every batch, in order.
//! 4. Read-back tests, one file per source: [`tse_tables`], [`meta_tables`], [`instagram_tables`].

mod instagram_tables;
mod meta_tables;
mod tse_tables;

use std::path::{Path, PathBuf};

use arrow_array::{Array, RecordBatch, StringArray, UInt64Array};
use arrow_schema::DataType;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use serde::Deserialize;
use tempfile::TempDir;

use super::*;

#[derive(Serialize, Deserialize)]
struct TestRow {
    number: u64,
    name: Option<String>,
}

/// An empty data folder (resolved, like `files::data_root`); dropping the `TempDir` deletes it.
fn temporary_root() -> (TempDir, PathBuf) {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    (temporary_folder, root)
}

/// Writes `rows` as the 2026 table `Row` in `root`, then reads the table back.
fn write_and_read_back<Row: Table>(root: &Path, rows: &[Row]) -> Vec<Row> {
    let mut sink = ParquetSink::<Row>::for_table(root, 2026).unwrap();
    for row in rows {
        sink.push(row).unwrap();
    }
    sink.finish().unwrap();
    crate::read_all::<Row>(root, 2026).unwrap()
}

/// The first column (`number`) of every batch, in order.
fn read_numbers(batches: &[RecordBatch]) -> Vec<u64> {
    batches
        .iter()
        .flat_map(|batch| {
            batch
                .column(0)
                .as_any()
                .downcast_ref::<UInt64Array>()
                .unwrap()
                .values()
                .to_vec()
        })
        .collect()
}

#[test]
fn writes_several_batches_and_nulls() {
    let (_temporary_folder, root) = temporary_root();
    let destination = root.join("output/test.parquet");
    // Batches of 2 rows, 5 rows: three batches, the last one partial.
    let mut sink = ParquetSink::<TestRow>::with_batch_rows(&root, &destination, 2).unwrap();
    for number in 0..5 {
        let name = (number % 2 == 0).then(|| format!("n{number}"));
        sink.push(&TestRow { number, name }).unwrap();
    }
    assert_eq!(sink.finish().unwrap(), 5);
    assert!(!safe_fs::part_path(&destination).exists());

    let builder = ParquetRecordBatchReaderBuilder::try_new(File::open(&destination).unwrap()).unwrap();
    let schema = builder.schema().clone();
    assert_eq!(schema.field(0).data_type(), &DataType::UInt64);
    assert_eq!(schema.field(1).data_type(), &DataType::Utf8);
    assert!(schema.field(1).is_nullable());

    let batches: Vec<_> = builder.build().unwrap().map(Result::unwrap).collect();
    assert_eq!(read_numbers(&batches), vec![0, 1, 2, 3, 4]);
    let names = batches[0]
        .column(1)
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap();
    assert_eq!(names.value(0), "n0");
    assert!(names.is_null(1));
}
