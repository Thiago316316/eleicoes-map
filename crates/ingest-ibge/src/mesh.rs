//! Reading IBGE's shapefile, one municipality at a time (it's 320 MB of shapes,
//! so nothing is kept in memory): attributes to Parquet, shapes to GeoJSON.
//!
//! # What this file does, function by function
//!
//! 1. [`convert`]: the shapefile → the municipalities table and the GeoJSON file.
//!    1. [`check_projection`]: longitude/latitude in degrees, or the run stops.
//!    2. [`check_encoding`]: the attributes are UTF-8, or the run stops.
//!    3. [`open_mesh`]: one reader walking the shapes and their attributes in step.
//!    4. [`write_each_municipality`]: each shape → a GeoJSON line, its attributes → a table row.
//!       - [`municipality`]: one attributes record → a [`Municipality`].
//!         - [`text`], [`number_text`], [`number`], [`optional`]: one column, by type.
//!       - [`geojson::polygons`], [`geojson::write_feature`]: the shape as GeoJSON.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufReader, Write};
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use files::safe_fs;
use shapefile::dbase::{self, FieldValue, Record};
use shapefile::{Polygon, ShapeReader};
use tables::ParquetSink;
use tables::ibge::Municipality;

use crate::geojson;

/// The shapes (`.shp` + `.shx`) and the attributes (`.dbf`), read in step.
type MeshReader = shapefile::Reader<BufReader<File>, BufReader<File>>;

/// Writes `municipalities_<year>.parquet` and the GeoJSON file `geojson_path`.
/// Returns the number of municipalities.
pub fn convert(root: &Path, shp_path: &Path, year: u16, geojson_path: &Path) -> Result<usize> {
    // A shapefile is several files with the same name. `with_extension` only
    // builds the name of a sibling (`BR_Municipios_2025.shp` -> `.prj`); it
    // doesn't open or check anything. The check_* functions read them.
    check_projection(&shp_path.with_extension("prj"))?;
    check_encoding(&shp_path.with_extension("cpg"))?;
    let mut reader = open_mesh(shp_path)?;

    // `parent()` is just the folder part of the path (`.../processed/ibge`).
    // `safe_fs::create_dir_all` is what checks it is below `root` with no symlinks.
    if let Some(parent) = geojson_path.parent() {
        safe_fs::create_dir_all(root, parent)?;
    }
    // Written as `municipalities_2025.geojsonl.part`; renamed by `commit` below once
    // complete, so a run that fails halfway never leaves a half-written file.
    let part = safe_fs::part_path(geojson_path);
    let mut geojson_file = safe_fs::create_fresh(root, &part)?;
    // The Parquet table gets the attributes only; the shapes go to the GeoJSON.
    let mut sink = ParquetSink::<Municipality>::for_table(root, year)?;
    let count = write_each_municipality(&mut reader, shp_path, &mut geojson_file, &part, &mut sink)?;
    sink.finish()?;
    safe_fs::commit(root, geojson_file, &part, geojson_path)?;
    println!("wrote {}", geojson_path.display());
    Ok(count)
}

/// Two files are read side by side, each through its own reader:
/// - `.shp` (+ its `.shx` index): the shapes. `ShapeReader` opens them itself.
/// - `.dbf`: the attributes (code, name...). We open it ourselves to choose
///   strict UTF-8: a wrong byte is an error, not a silent "�" in a name (the
///   crate's default would be the lossy version). `build` reads only the
///   header (the list of columns) here; the rows come later, in the loop.
///
/// The result is not a third reader: it holds the two and walks them in step, because
/// row i of the .dbf describes shape i of the .shp.
fn open_mesh(shp_path: &Path) -> Result<MeshReader> {
    let shapes =
        ShapeReader::from_path(shp_path).with_context(|| format!("opening {}", shp_path.display()))?;
    let dbf_path = shp_path.with_extension("dbf");
    let attributes = dbase::ReaderBuilder::new()
        .with_encoding(dbase::encoding::Unicode)
        .build(BufReader::new(
            File::open(&dbf_path).with_context(|| format!("opening {}", dbf_path.display()))?,
        ))?;
    Ok(shapefile::Reader::new(shapes, attributes))
}

/// One turn per municipality (not per point): read its shape and its row, write the shape
/// as one GeoJSON line and the row to Parquet, then drop both. A code seen twice stops the
/// run. Returns how many municipalities were written.
fn write_each_municipality(
    reader: &mut MeshReader,
    shp_path: &Path,
    geojson_file: &mut impl Write,
    part: &Path,
    sink: &mut ParquetSink<Municipality>,
) -> Result<usize> {
    let dbf_path = shp_path.with_extension("dbf");
    let mut seen_codes = HashSet::new();
    for (record_number, shape_and_record) in
        reader.iter_shapes_and_records_as::<Polygon, Record>().enumerate()
    {
        let (polygon, record) = shape_and_record
            .with_context(|| format!("reading record {record_number} of {}", shp_path.display()))?;
        let municipality = municipality(&record)
            .with_context(|| format!("record {record_number} of {}", dbf_path.display()))?;
        let code = municipality.ibge_municipality_code;
        ensure!(seen_codes.insert(code), "municipality {code} appears twice");
        let polygons = geojson::polygons(polygon.rings()).with_context(|| format!("shape of {code}"))?;
        geojson::write_feature(geojson_file, &municipality, &polygons)
            .with_context(|| format!("writing {}", part.display()))?;
        sink.push(&municipality)?;
    }
    Ok(seen_codes.len())
}

/// The coordinates must be longitude/latitude in degrees (SIRGAS 2000, which
/// matches WGS 84, the web maps' system, within centimetres). A projected
/// system (metres) would put every shape in the wrong place, so we stop.
fn check_projection(prj_path: &Path) -> Result<()> {
    let text = fs::read_to_string(prj_path).with_context(|| format!("reading {}", prj_path.display()))?;
    ensure!(
        text.starts_with("GEOGCS[") && text.contains("SIRGAS_2000"),
        "{}: expected geographic SIRGAS 2000 coordinates, got {text}",
        prj_path.display()
    );
    Ok(())
}

/// The `.cpg` says how the `.dbf` text is encoded; we read it as UTF-8.
fn check_encoding(cpg_path: &Path) -> Result<()> {
    let text = fs::read_to_string(cpg_path).with_context(|| format!("reading {}", cpg_path.display()))?;
    ensure!(
        text.trim().eq_ignore_ascii_case("UTF-8"),
        "{}: expected UTF-8, got {text:?}",
        cpg_path.display()
    );
    Ok(())
}

/// One `.dbf` record -> our struct. Columns are looked up by their IBGE name
/// (also listed in docs/columns.md).
fn municipality(record: &Record) -> Result<Municipality> {
    Ok(Municipality {
        ibge_municipality_code: number_text(record, "CD_MUN")?,
        municipality_name: text(record, "NM_MUN")?,
        state_abbreviation: text(record, "SIGLA_UF")?,
        immediate_region_code: optional(record, "CD_RGI", number_text)?,
        immediate_region_name: optional(record, "NM_RGI", text)?,
        intermediate_region_code: optional(record, "CD_RGINT", number_text)?,
        intermediate_region_name: optional(record, "NM_RGINT", text)?,
        major_region_name: text(record, "NM_REGIAO")?,
        area_square_kilometres: number(record, "AREA_KM2")?,
    })
}

/// A text column, trimmed (the dbf pads with spaces); empty is an error.
fn text(record: &Record, column: &str) -> Result<String> {
    match record.get(column) {
        Some(FieldValue::Character(Some(value))) => Ok(value.trim().to_owned()),
        other => bail!("{column}: expected text, got {other:?}"),
    }
}

/// `None` if the field is empty (the dbf pads it with spaces); otherwise `read` it.
/// Only for fields that may really be empty: elsewhere an empty field is an error.
fn optional<Value>(
    record: &Record,
    column: &str,
    read: fn(&Record, &str) -> Result<Value>,
) -> Result<Option<Value>> {
    match record.get(column) {
        Some(FieldValue::Character(None)) => Ok(None),
        _ => read(record, column).map(Some),
    }
}

/// Codes are stored as text (`"3550308"`); we keep them as numbers, like the TSE tables.
fn number_text(record: &Record, column: &str) -> Result<u32> {
    let value = text(record, column)?;
    value
        .parse()
        .with_context(|| format!("{column}: {value:?} is not a code"))
}

/// A numeric column (`AREA_KM2`); empty is an error.
fn number(record: &Record, column: &str) -> Result<f64> {
    match record.get(column) {
        Some(FieldValue::Numeric(Some(value))) => Ok(*value),
        other => bail!("{column}: expected a number, got {other:?}"),
    }
}

#[cfg(test)]
mod tests;
