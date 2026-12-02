//! Making the map tiles with tippecanoe, an external program (installed with
//! `sudo apt install tippecanoe`). It runs only here, at build time; never on
//! the server (deployment rule #12).
//!
//! # What this file does, function by function
//!
//! 1. [`build`]: the GeoJSON → a `.pmtiles` file, through a `.part.pmtiles` renamed at the end.
//!    1. [`print_tippecanoe_version`]: which tippecanoe runs (and that there is one).
//!    2. [`run_tippecanoe`]: runs it with our options; a failure stops the run.
//!
//! Arguments are passed as a list to `Command`, never through a shell, so a
//! file name can't be read as a command.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};
use files::safe_fs;

/// `geojson_path` -> `destination` (`.pmtiles`).
pub fn build(root: &Path, geojson_path: &Path, destination: &Path, year: u16) -> Result<()> {
    print_tippecanoe_version()?;
    if let Some(parent) = destination.parent() {
        safe_fs::create_dir_all(root, parent)?;
    }
    // tippecanoe picks the output format from the extension, so the temporary
    // name must still end in .pmtiles: `<name>.part.pmtiles`, renamed to `<name>.pmtiles` at the end.
    let part = destination.with_extension("part.pmtiles");
    safe_fs::clear_for_external_writer(root, &part)?;
    run_tippecanoe(geojson_path, &part, year)?;
    safe_fs::rename(root, &part, destination)?;
    println!("wrote {}", destination.display());
    Ok(())
}

/// Prints tippecanoe's version (it writes it to stderr); not installed stops the run.
fn print_tippecanoe_version() -> Result<()> {
    let version = Command::new("tippecanoe")
        .arg("--version")
        .output()
        .context("tippecanoe not found; install it with `sudo apt install tippecanoe`")?;
    println!("using {}", String::from_utf8_lossy(&version.stderr).trim());
    Ok(())
}

/// tippecanoe `geojson_path` → `part`, with the options below.
fn run_tippecanoe(geojson_path: &Path, part: &Path, year: u16) -> Result<()> {
    let status = Command::new("tippecanoe")
        .arg("--output")
        .arg(part)
        .args([
            // Layer name the map style refers to.
            "--layer=municipalities",
            &format!("--name=Municípios IBGE {year}"),
            "--attribution=IBGE",
            // Pick the highest zoom from the detail of the shapes.
            "--maximum-zoom=g",
            // Simplify each border shared by two municipalities once, the same
            // way for both: no gaps or overlaps between neighbours.
            "--detect-shared-borders",
            // If a tile is too big at low zoom, merge the smallest shapes.
            "--coalesce-densest-as-needed",
            // Our input has one feature per line: read it in parallel.
            "--read-parallel",
            // Only progress at the end, not one line per tile.
            "--quiet",
        ])
        .arg(geojson_path)
        .status()
        .context("running tippecanoe")?;
    ensure!(status.success(), "tippecanoe failed ({status})");
    Ok(())
}
