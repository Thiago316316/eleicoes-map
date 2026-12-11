//! `tables`: the Parquet tables under `data/processed/`, for every crate to share.
//!
//! # What this crate does, module by module
//!
//! 1. [`Table`] (this file): a struct that is one row of a table, and [`Table::NAME`], its file.
//!    - [`path`] (this file): `<root>/processed/<NAME>_<year>.parquet`.
//! 2. [`sink`]: writes a table, one row at a time ([`ParquetSink`]).
//! 3. [`read`]: reads it back ([`read_all`], [`read_batches`]).
//! 4. The tables, one module per source: [`tse`], [`ibge`], [`meta`], [`instagram`], and
//!    [`engine`] (what `correlation-engine` builds from them).
//! 5. [`race_selection`]: which candidates of a race the fetches ask about (everyone, or the
//!    elected and the runners-up).
//! 6. [`name_text`]: names as the tables compare them (folded accents, one space between words).
//!
//! Each table is **one struct** that implements [`Table`]. The struct is the
//! schema (see [`sink`]), and [`Table::NAME`] says where its file lives. So the
//! crate that writes a table and the crates that read it can't disagree on
//! the columns or the file name: they use the same type.
//!
//! ```ignore
//! // In ingest-tse (writing):
//! let mut sink = ParquetSink::<Candidate>::for_table(&root, 2026)?;
//! // In a later crate, e.g. ingest-ig (reading):
//! let usernames: Vec<InstagramUsername> = tables::read_all(&root, 2026)?;
//! ```

pub mod engine;
pub mod ibge;
pub mod instagram;
pub mod meta;
pub mod name_text;
pub mod race_selection;
pub mod read;
pub mod sink;
pub mod tse;

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

pub use read::{read_all, read_batches};
pub use sink::ParquetSink;

/// A struct that is one row of a Parquet table.
pub trait Table: Serialize + DeserializeOwned {
    /// Path below `data/processed/`, without year or extension, e.g. `"tse/candidates"`.
    const NAME: &'static str;
}

/// `<root>/processed/<NAME>_<year>.parquet`, e.g. `data/processed/tse/candidates_2026.parquet`.
pub fn path<Row: Table>(root: &Path, year: u16) -> PathBuf {
    root.join("processed")
        .join(format!("{}_{year}.parquet", Row::NAME))
}
