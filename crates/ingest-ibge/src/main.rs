//! ingest-ibge: the map base (step 7b–7c).
//!
//! # What this file does, function by function
//!
//! 1. [`main`]: the three steps below.
//!    1. [`fetch_mesh`]: downloads IBGE's municipal mesh (`BR_Municipios_<year>.zip`, a
//!       shapefile) from `geoftp.ibge.gov.br` and extracts it (`files` crate, same protections
//!       as the TSE files).
//!       - [`mesh_url`]: the mesh ZIP's address for a year.
//!       - [`is_shapefile_part`]: the five files a shapefile is made of.
//!       - [`the_only_shp`]: the one `.shp` among them.
//!    2. [`mesh::convert`]: the attributes → `processed/ibge/municipalities_<year>.parquet`,
//!       the shapes → `processed/ibge/municipalities_<year>.geojsonl` (one feature per line).
//!    3. [`tiles::build`]: tippecanoe on that file → `processed/tiles/municipalities_<year>.pmtiles`.
//!
//! The tiles hold only shapes, the IBGE code, name and state. Votes are joined
//! in the browser by IBGE code (see `tables::tse::MunicipalityCodes`).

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

/// Mesh → table and GeoJSON → tiles.
fn main() -> Result<()> {
    let root = files::data_root()?;
    let shp_path = fetch_mesh(&root, MESH_YEAR)?;

    let geojson_path = root.join(format!("processed/ibge/municipalities_{MESH_YEAR}.geojsonl"));
    let count = mesh::convert(&root, &shp_path, MESH_YEAR, &geojson_path)?;
    println!("{count} municipalities");

    let pmtiles_path = root.join(format!("processed/tiles/municipalities_{MESH_YEAR}.pmtiles"));
    tiles::build(&root, &geojson_path, &pmtiles_path, MESH_YEAR)?;
    Ok(())
}

/// Downloads the mesh ZIP if it changed and extracts the shapefile's parts.
/// Returns the path of the `.shp` (the other parts sit next to it).
fn fetch_mesh(root: &Path, year: u16) -> Result<PathBuf> {
    let name = format!("BR_Municipios_{year}");
    let zip_path = root.join(format!("raw/ibge/municipio_{year}/{name}.zip"));
    let extract_folder = zip_path.with_extension("");
    let (outcome, _download_record) = download::fetch(root, IBGE_HOST, &mesh_url(year, &name), &zip_path)?;
    let extracted = extract::extract(
        root,
        &zip_path,
        &extract_folder,
        outcome == Outcome::Downloaded,
        extract::DEFAULT_LIMITS,
        is_shapefile_part,
    )?;
    the_only_shp(&extracted, &zip_path)
}

/// `https://geoftp.ibge.gov.br/.../municipio_<year>/Brasil/<name>.zip`.
fn mesh_url(year: u16, name: &str) -> String {
    format!(
        "https://{IBGE_HOST}/organizacao_do_territorio/malhas_territoriais/malhas_municipais/municipio_{year}/Brasil/{name}.zip"
    )
}

/// A shapefile is several files with the same name: .shp (shapes), .shx (index),
/// .dbf (attributes), .prj (coordinate system), .cpg (text encoding of the .dbf).
fn is_shapefile_part(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["shp", "shx", "dbf", "prj", "cpg"].contains(&extension.to_ascii_lowercase().as_str())
        })
}

/// The one `.shp` among the extracted files; none or several stops the run.
fn the_only_shp(extracted: &[PathBuf], zip_path: &Path) -> Result<PathBuf> {
    let shp_paths: Vec<_> = extracted
        .iter()
        .filter(|path| path.extension().is_some_and(|extension| extension == "shp"))
        .collect();
    match shp_paths.as_slice() {
        [only_shp] => Ok((*only_shp).clone()),
        _ => bail!(
            "expected one .shp in {}, found {}",
            zip_path.display(),
            shp_paths.len()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mesh_address_and_its_parts() {
        assert!(
            mesh_url(2025, "BR_Municipios_2025").ends_with("/municipio_2025/Brasil/BR_Municipios_2025.zip")
        );
        assert!(is_shapefile_part(Path::new("a/BR.SHP")) && is_shapefile_part(Path::new("BR.cpg")));
        assert!(!is_shapefile_part(Path::new("BR.pdf")) && !is_shapefile_part(Path::new("BR")));
    }

    #[test]
    fn exactly_one_shp_is_expected() {
        let zip_path = Path::new("BR.zip");
        let shp = PathBuf::from("BR.shp");
        assert_eq!(
            the_only_shp(&[shp.clone(), PathBuf::from("BR.dbf")], zip_path).unwrap(),
            shp
        );
        assert!(the_only_shp(&[PathBuf::from("BR.dbf")], zip_path).is_err());
        assert!(the_only_shp(&[shp.clone(), PathBuf::from("other.shp")], zip_path).is_err());
    }
}
