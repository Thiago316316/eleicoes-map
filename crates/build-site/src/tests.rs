//! Tests of `main.rs`: the whole site built into a temporary data folder, from small tables.
#![allow(clippy::disallowed_methods)] // tests build fixtures in temporary folders

use std::fs;

use tables::{ParquetSink, Table};

use super::*;
use crate::race_results::tests::{candidate, codes, vote};

/// Writes `rows` as their table, for [`ELECTION_YEAR`], under `root`.
fn write_rows<Row: Table>(root: &Path, rows: &[Row]) {
    let mut sink = ParquetSink::<Row>::for_table(root, ELECTION_YEAR).unwrap();
    for row in rows {
        sink.push(row).unwrap();
    }
    sink.finish().unwrap();
}

/// A data folder with two candidates, their votes in São Paulo, and the tiles.
fn example_data_folder(root: &Path) {
    write_rows(root, &[candidate(10, "ANA"), candidate(20, "BIA")]);
    write_rows(root, &[codes(71072, 3550308)]);
    write_rows(
        root,
        &[vote("SP", 71072, 1, 10, 100), vote("SP", 71072, 1, 20, 400)],
    );
    fs::create_dir_all(root.join("processed/tiles")).unwrap();
    fs::write(root.join("processed/tiles/municipalities_2025.pmtiles"), b"tiles").unwrap();
}

#[test]
fn the_site_is_built_from_scratch_with_page_tiles_and_results() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    example_data_folder(&root);
    fs::create_dir_all(root.join("site")).unwrap();
    fs::write(root.join("site/stray.txt"), b"old").unwrap();
    let web_folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");

    let site_folder = build_site(&root, &web_folder).unwrap();
    assert!(!site_folder.join("stray.txt").exists());
    for file in [
        "index.html",
        "vendor/pmtiles.js",
        "tiles/municipalities_2025.pmtiles",
    ] {
        assert!(site_folder.join(file).is_file(), "{file}");
    }
    let results = fs::read_to_string(site_folder.join("results/president_2026_round_2.json")).unwrap();
    assert!(
        results.contains("\"BIA\"") && results.contains("3550308"),
        "{results}"
    );
}

#[test]
fn missing_tiles_stop_the_build() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let site_folder = root.join("site");
    fs::create_dir_all(&site_folder).unwrap();
    assert!(copy_tiles(&root, &site_folder).is_err());
}
