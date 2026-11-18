//! Reading IBGE's shapefile, one municipality at a time (it's 320 MB of shapes,
//! so nothing is kept in memory): attributes to Parquet, shapes to GeoJSON.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use files::safe_fs;
use shapefile::dbase::{self, FieldValue, Record};
use shapefile::{Polygon, ShapeReader};
use tables::ParquetSink;
use tables::ibge::Municipio;

use crate::geojson;

/// Writes `municipios_<year>.parquet` and the GeoJSON file `geojson`.
/// Returns the number of municipalities.
pub fn convert(root: &Path, shp: &Path, year: u16, geojson_path: &Path) -> Result<usize> {
    // A shapefile is several files with the same name. `with_extension` only
    // builds the name of a sibling (`BR_Municipios_2025.shp` -> `.prj`); it
    // doesn't open or check anything. The check_* functions read them.
    check_projection(&shp.with_extension("prj"))?;
    check_encoding(&shp.with_extension("cpg"))?;

    // Two files are read side by side, each through its own reader:
    // - `.shp` (+ its `.shx` index): the shapes. `ShapeReader` opens them itself.
    // - `.dbf`: the attributes (code, name...). We open it ourselves to choose
    //   strict UTF-8: a wrong byte is an error, not a silent "�" in a name (the
    //   crate's default would be the lossy version). `build` reads only the
    //   header (the list of columns) here; the rows come later, in the loop.
    let shapes = ShapeReader::from_path(shp).with_context(|| format!("opening {}", shp.display()))?;
    let dbf_path = shp.with_extension("dbf");
    let dbf = dbase::ReaderBuilder::new()
        .with_encoding(dbase::encoding::Unicode)
        .build(BufReader::new(
            File::open(&dbf_path).with_context(|| format!("opening {}", dbf_path.display()))?,
        ))?;
    // Not a third reader: it holds the two above and walks them in step, because
    // row i of the .dbf describes shape i of the .shp.
    let mut reader = shapefile::Reader::new(shapes, dbf);

    // `parent()` is just the folder part of the path (`.../processed/ibge`).
    // `safe_fs::create_dir_all` is what checks it is below `root` with no symlinks.
    if let Some(parent) = geojson_path.parent() {
        safe_fs::create_dir_all(root, parent)?;
    }
    // Written as `municipios_2025.geojsonl.part`; renamed by `commit` below once
    // complete, so a run that fails halfway never leaves a half-written file.
    let part = safe_fs::part_path(geojson_path);
    let mut out = safe_fs::create_fresh(root, &part)?;
    // The Parquet table gets the attributes only; the shapes go to the GeoJSON.
    let mut sink = ParquetSink::<Municipio>::for_table(root, year)?;
    let mut seen = HashSet::new();

    // One turn per municipality (not per point): read its shape and its row,
    // write the shape as one GeoJSON line and the row to Parquet, then drop both.
    for (i, item) in reader.iter_shapes_and_records_as::<Polygon, Record>().enumerate() {
        let (polygon, record) = item.with_context(|| format!("reading record {i} of {}", shp.display()))?;
        let m = municipio(&record).with_context(|| format!("record {i} of {}", dbf_path.display()))?;
        ensure!(seen.insert(m.cd_mun), "municipality {} appears twice", m.cd_mun);
        let polygons =
            geojson::polygons(polygon.rings()).with_context(|| format!("shape of {}", m.cd_mun))?;
        geojson::write_feature(&mut out, &m, &polygons)
            .with_context(|| format!("writing {}", part.display()))?;
        sink.push(&m)?;
    }
    sink.finish()?;
    safe_fs::commit(root, out, &part, geojson_path)?;
    println!("wrote {}", geojson_path.display());
    Ok(seen.len())
}

/// The coordinates must be longitude/latitude in degrees (SIRGAS 2000, which
/// matches WGS 84, the web maps' system, within centimetres). A projected
/// system (metres) would put every shape in the wrong place, so we stop.
fn check_projection(prj: &Path) -> Result<()> {
    let text = fs::read_to_string(prj).with_context(|| format!("reading {}", prj.display()))?;
    ensure!(
        text.starts_with("GEOGCS[") && text.contains("SIRGAS_2000"),
        "{}: expected geographic SIRGAS 2000 coordinates, got {text}",
        prj.display()
    );
    Ok(())
}

/// The `.cpg` says how the `.dbf` text is encoded; we read it as UTF-8.
fn check_encoding(cpg: &Path) -> Result<()> {
    let text = fs::read_to_string(cpg).with_context(|| format!("reading {}", cpg.display()))?;
    ensure!(
        text.trim().eq_ignore_ascii_case("UTF-8"),
        "{}: expected UTF-8, got {text:?}",
        cpg.display()
    );
    Ok(())
}

/// One `.dbf` record -> our struct. Columns are looked up by name.
fn municipio(r: &Record) -> Result<Municipio> {
    Ok(Municipio {
        cd_mun: number_text(r, "CD_MUN")?,
        nm_mun: text(r, "NM_MUN")?,
        sg_uf: text(r, "SIGLA_UF")?,
        cd_rgi: optional(r, "CD_RGI", number_text)?,
        nm_rgi: optional(r, "NM_RGI", text)?,
        cd_rgint: optional(r, "CD_RGINT", number_text)?,
        nm_rgint: optional(r, "NM_RGINT", text)?,
        nm_regiao: text(r, "NM_REGIAO")?,
        area_km2: match r.get("AREA_KM2") {
            Some(FieldValue::Numeric(Some(v))) => *v,
            other => bail!("AREA_KM2: expected a number, got {other:?}"),
        },
    })
}

fn text(r: &Record, name: &str) -> Result<String> {
    match r.get(name) {
        Some(FieldValue::Character(Some(s))) => Ok(s.trim().to_owned()),
        other => bail!("{name}: expected text, got {other:?}"),
    }
}

/// `None` if the field is empty (the dbf pads it with spaces); otherwise `read` it.
/// Only for fields that may really be empty: elsewhere an empty field is an error.
fn optional<T>(r: &Record, name: &str, read: fn(&Record, &str) -> Result<T>) -> Result<Option<T>> {
    match r.get(name) {
        Some(FieldValue::Character(None)) => Ok(None),
        _ => read(r, name).map(Some),
    }
}

/// Codes are stored as text (`"3550308"`); we keep them as numbers, like the TSE tables.
fn number_text(r: &Record, name: &str) -> Result<u32> {
    let s = text(r, name)?;
    s.parse().with_context(|| format!("{name}: {s:?} is not a code"))
}
