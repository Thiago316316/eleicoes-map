//! ingest-census: the 2022 census per municipality (roadmap step 11e).
//!
//! # What this file does, function by function
//!
//! 1. [`main`]: the data folder, then [`ingest_census`].
//! 2. [`ingest_census`]: the three steps below, then prints how many municipalities were written.
//!    1. [`census_api::fetch_missing`]: four answers of the IBGE's tables API
//!       (`servicodados.ibge.gov.br`, the API behind SIDRA), saved raw in
//!       `data/raw/ibge/census_2022/`. Asked only when missing: the census doesn't change (delete a
//!       file to ask again, e.g. when the IBGE publishes final religion results).
//!    2. [`census_tables::municipalities`]: those answers → one checked row per municipality.
//!    3. [`write_census_table`]: the rows → `ibge/census_municipalities_2022.parquet`.

mod census_api;
mod census_tables;

use std::path::Path;

use anyhow::Result;
use tables::ParquetSink;
use tables::ibge::CensusMunicipality;

const CENSUS_YEAR: u16 = 2022;

/// The census table, in the data folder.
fn main() -> Result<()> {
    ingest_census(&files::data_root()?)?;
    Ok(())
}

/// Fetches what's missing, builds the rows, writes the table; returns how many rows.
fn ingest_census(root: &Path) -> Result<usize> {
    let answers = census_api::fetch_missing(root)?;
    let municipalities = census_tables::municipalities(&answers)?;
    write_census_table(root, &municipalities)?;
    println!("census {CENSUS_YEAR}: {} municipalities", municipalities.len());
    Ok(municipalities.len())
}

/// Writes every row to the census table of [`CENSUS_YEAR`].
fn write_census_table(root: &Path, municipalities: &[CensusMunicipality]) -> Result<()> {
    let mut sink = ParquetSink::<CensusMunicipality>::for_table(root, CENSUS_YEAR)?;
    for municipality in municipalities {
        sink.push(municipality)?;
    }
    sink.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests;
