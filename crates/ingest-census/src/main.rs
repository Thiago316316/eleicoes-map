//! ingest-census: the 2022 census per municipality (roadmap step 11e).
//!
//! 1. [`census_api`]: four answers of the IBGE's tables API (`servicodados.ibge.gov.br`, the API
//!    behind SIDRA), saved raw in `data/raw/ibge/census_2022/`. Asked only when missing: the census
//!    doesn't change (delete a file to ask again, e.g. when the IBGE publishes final religion results).
//! 2. [`census_tables`]: those answers → one row per municipality, `ibge/census_municipalities_2022`.

mod census_api;
mod census_tables;

use anyhow::Result;
use tables::ParquetSink;
use tables::ibge::CensusMunicipality;

const CENSUS_YEAR: u16 = 2022;

fn main() -> Result<()> {
    let root = files::data_root()?;
    let answers = census_api::fetch_missing(&root)?;
    let municipalities = census_tables::municipalities(&answers)?;
    let mut sink = ParquetSink::<CensusMunicipality>::for_table(&root, CENSUS_YEAR)?;
    for municipality in &municipalities {
        sink.push(municipality)?;
    }
    sink.finish()?;
    println!("census {CENSUS_YEAR}: {} municipalities", municipalities.len());
    Ok(())
}
