//! ingest-ibge: the map base (step 7b–7c).
//!
//! 1. download IBGE's municipal mesh (`BR_Municipios_<year>.zip`, a shapefile)
//!    from `geoftp.ibge.gov.br`, with the same protections as the TSE files (`files` crate);
//! 2. read it ([`mesh`]): the attributes go to `processed/ibge/municipios_<year>.parquet`,
//!    the shapes to `processed/ibge/municipios_<year>.geojsonl` (one GeoJSON feature per line);
//! 3. run tippecanoe ([`tiles`]) on that file to make `processed/tiles/municipios_<year>.pmtiles`.
//!
//! The tiles hold only shapes, the IBGE code, name and state. Votes are joined
//! in the browser by IBGE code (see `tables::tse::MunicipioTseIbge`).

mod geojson;
mod mesh;
mod tiles;

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use files::download::{self, Outcome};
use files::extract;

/// The only host this crate downloads from (#1, #2). Approved 2026-11-16.
const IBGE_HOST: &str = "geoftp.ibge.gov.br";
/// Year of the IBGE mesh. 2025 is the first with Boa Esperança do Norte (MT),
/// which has votes in 2026.
const MESH_YEAR: u16 = 2025;

fn main() -> Result<()> {
    let root = files::data_root()?;
    let shp = fetch_mesh(&root, MESH_YEAR)?;

    let geojson = root.join(format!("processed/ibge/municipios_{MESH_YEAR}.geojsonl"));
    let count = mesh::convert(&root, &shp, MESH_YEAR, &geojson)?;
    println!("{count} municipalities");

    let pmtiles = root.join(format!("processed/tiles/municipios_{MESH_YEAR}.pmtiles"));
    tiles::build(&root, &geojson, &pmtiles, MESH_YEAR)?;
    Ok(())
}

/// Downloads the mesh ZIP if it changed and extracts the shapefile's parts.
/// Returns the path of the `.shp` (the other parts sit next to it).
fn fetch_mesh(root: &Path, year: u16) -> Result<PathBuf> {
    let name = format!("BR_Municipios_{year}");
    let url = format!(
        "https://{IBGE_HOST}/organizacao_do_territorio/malhas_territoriais/malhas_municipais/municipio_{year}/Brasil/{name}.zip"
    );
    let zip_path = root.join(format!("raw/ibge/municipio_{year}/{name}.zip"));
    let out_dir = zip_path.with_extension("");

    let (outcome, _meta) = download::fetch(root, IBGE_HOST, &url, &zip_path)?;
    // A shapefile is several files with the same name: .shp (shapes), .shx (index),
    // .dbf (attributes), .prj (coordinate system), .cpg (text encoding of the .dbf).
    let wanted = |p: &Path| {
        p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| ["shp", "shx", "dbf", "prj", "cpg"].contains(&e.to_ascii_lowercase().as_str()))
    };
    let files = extract::extract(
        root,
        &zip_path,
        &out_dir,
        outcome == Outcome::Downloaded,
        extract::DEFAULT_LIMITS,
        wanted,
    )?;
    let shp: Vec<_> = files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "shp"))
        .collect();
    match shp.as_slice() {
        [one] => Ok((*one).clone()),
        _ => bail!("expected one .shp in {}, found {}", zip_path.display(), shp.len()),
    }
}
