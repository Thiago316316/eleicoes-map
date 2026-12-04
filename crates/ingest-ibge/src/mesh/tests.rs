//! Tests of `mesh.rs` on a tiny shapefile written here: two municipalities, one with its
//! optional columns empty.
#![allow(clippy::disallowed_methods)] // tests build fixtures in temporary folders

use std::path::PathBuf;

use shapefile::dbase::{FieldName, TableWriterBuilder};
use shapefile::{Point, PolygonRing};
use tables::ibge::Municipality;

use super::*;

const PROJECTION: &str = "GEOGCS[\"GCS_SIRGAS_2000\",DATUM[\"D_SIRGAS_2000\"]]";

fn field(name: &str) -> FieldName {
    name.try_into().unwrap()
}

/// The attributes of one municipality; `region` empty leaves the optional columns empty.
fn attributes(code: &str, name: &str, region: Option<&str>) -> Record {
    let mut record = Record::default();
    let text = |value: Option<&str>| FieldValue::Character(value.map(str::to_owned));
    for (column, value) in [
        ("CD_MUN", Some(code)),
        ("NM_MUN", Some(name)),
        ("SIGLA_UF", Some("SP")),
        ("CD_RGI", region.map(|_| "350001")),
        ("NM_RGI", region),
        ("CD_RGINT", region.map(|_| "3501")),
        ("NM_RGINT", region),
        ("NM_REGIAO", Some("Sudeste")),
    ] {
        record.insert(column.to_owned(), text(value));
    }
    record.insert("AREA_KM2".to_owned(), FieldValue::Numeric(Some(1521.2)));
    record
}

/// A square around (longitude, latitude), clockwise as shapefiles keep outer rings.
fn square(longitude: f64, latitude: f64) -> Polygon {
    let corners = [(0.0, 0.0), (0.1, 0.0), (0.1, -0.1), (0.0, -0.1), (0.0, 0.0)];
    let points = corners
        .iter()
        .map(|(east, south)| Point::new(longitude + east, latitude + south))
        .collect();
    Polygon::new(PolygonRing::Outer(points))
}

/// Writes `mesh.shp` (+ .shx, .dbf, .prj, .cpg) with these municipalities; returns its path.
fn write_mesh(folder: &Path, municipalities: &[Record]) -> PathBuf {
    let shp_path = folder.join("mesh.shp");
    let mut table = TableWriterBuilder::with_encoding(dbase::encoding::Unicode);
    for column in [
        "CD_MUN",
        "NM_MUN",
        "SIGLA_UF",
        "CD_RGI",
        "NM_RGI",
        "CD_RGINT",
        "NM_RGINT",
        "NM_REGIAO",
    ] {
        table = table.add_character_field(field(column), 60);
    }
    table = table.add_numeric_field(field("AREA_KM2"), 18, 3);
    let mut writer = shapefile::Writer::from_path(&shp_path, table).unwrap();
    for (index, record) in municipalities.iter().enumerate() {
        writer
            .write_shape_and_record(&square(-46.6 + index as f64, -23.5), record)
            .unwrap();
    }
    drop(writer);
    fs::write(shp_path.with_extension("prj"), PROJECTION).unwrap();
    fs::write(shp_path.with_extension("cpg"), "UTF-8").unwrap();
    shp_path
}

fn temporary_root() -> (tempfile::TempDir, PathBuf) {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    (temporary_folder, root)
}

#[test]
fn every_municipality_goes_to_the_table_and_the_geojson() {
    let (_temporary_folder, root) = temporary_root();
    let municipalities = [
        attributes("3550308", "São Paulo", Some("São Paulo")),
        attributes("3509502", "Campinas", None),
    ];
    let shp_path = write_mesh(&root, &municipalities);
    let geojson_path = root.join("processed/ibge/municipalities_2025.geojsonl");
    assert_eq!(convert(&root, &shp_path, 2025, &geojson_path).unwrap(), 2);
    let rows: Vec<Municipality> = tables::read_all(&root, 2025).unwrap();
    assert_eq!(
        (rows[0].ibge_municipality_code, rows[0].municipality_name.as_str()),
        (3_550_308, "São Paulo")
    );
    assert_eq!(
        (rows[1].immediate_region_code, rows[1].area_square_kilometres),
        (None, 1521.2)
    );
    let geojson = fs::read_to_string(&geojson_path).unwrap();
    assert_eq!(geojson.lines().count(), 2);
}

#[test]
fn a_municipality_twice_stops_the_run() {
    let (_temporary_folder, root) = temporary_root();
    let twice = [
        attributes("3550308", "São Paulo", None),
        attributes("3550308", "São Paulo", None),
    ];
    let shp_path = write_mesh(&root, &twice);
    let error = convert(&root, &shp_path, 2025, &root.join("mesh.geojsonl")).unwrap_err();
    assert!(error.to_string().contains("twice"), "{error}");
}

#[test]
fn another_projection_or_encoding_stops_the_run() {
    let (_temporary_folder, root) = temporary_root();
    let shp_path = write_mesh(&root, &[attributes("3550308", "São Paulo", None)]);
    fs::write(shp_path.with_extension("cpg"), "ISO-8859-1").unwrap();
    assert!(check_encoding(&shp_path.with_extension("cpg")).is_err());
    fs::write(shp_path.with_extension("prj"), "PROJCS[\"SIRGAS_2000_UTM\"]").unwrap();
    assert!(convert(&root, &shp_path, 2025, &root.join("mesh.geojsonl")).is_err());
}

#[test]
fn a_column_of_the_wrong_kind_is_an_error() {
    let mut record = attributes("35A", "São Paulo", None);
    assert!(number_text(&record, "CD_MUN").is_err());
    record.insert("NM_MUN".to_owned(), FieldValue::Numeric(Some(1.0)));
    assert!(text(&record, "NM_MUN").is_err());
    assert!(number(&record, "SIGLA_UF").is_err());
    assert!(municipality(&record).is_err());
}
