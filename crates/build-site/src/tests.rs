//! Tests of `main.rs`: the whole site built into a temporary data folder, from small tables and engine
//! files; the manifest; a file not on the list.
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
    write_engine_site_files(root);
    write_wasm_build(root);
}

/// A built WASM module and its glue, as `just build-wasm` leaves them.
fn write_wasm_build(root: &Path) {
    fs::create_dir_all(root.join("wasm_build")).unwrap();
    fs::write(root.join("wasm_build/site_engine_bg.wasm"), b"\0asm").unwrap();
    fs::write(root.join("wasm_build/site_engine.js"), b"export default 1;").unwrap();
}

/// The engine's site files: the search index, the themes, one map and one candidate.
fn write_engine_site_files(root: &Path) {
    let engine_folder = root.join("processed/engine/site");
    for folder in ["maps", "candidates"] {
        fs::create_dir_all(engine_folder.join(folder)).unwrap();
    }
    for (name, text) in [
        ("search.json", "{\"version\":1,\"candidates\":[]}"),
        ("themes.json", "{\"version\":1}"),
        ("settings.json", "{\"version\":1}"),
        ("maps/president_round_1.json", "{\"version\":1}"),
        ("candidates/10.json", "{\"version\":1,\"candidate_id\":10}"),
    ] {
        fs::write(engine_folder.join(name), text).unwrap();
    }
}

#[test]
fn the_site_is_built_from_scratch_with_page_tiles_and_results() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    example_data_folder(&root);
    fs::create_dir_all(root.join("site")).unwrap();
    fs::write(root.join("site/stray.txt"), b"old").unwrap();
    let web_folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");

    let site_folder = build_site(&root, (&web_folder, &root.join("wasm_build"))).unwrap();
    assert!(!site_folder.join("stray.txt").exists());
    for file in [
        "index.html",
        "vendor/pmtiles.js",
        "tiles/municipalities_2025.pmtiles",
        "search.json",
        "themes.json",
        "maps/president_round_1.json",
        "candidates/10.json",
        "settings.json",
        "wasm/site_engine_bg.wasm",
        "wasm/site_engine.js",
        "municipalities.json",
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
fn the_manifest_lists_every_other_file_with_its_hash() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    example_data_folder(&root);
    let web_folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
    let site_folder = build_site(&root, (&web_folder, &root.join("wasm_build"))).unwrap();
    let manifest = fs::read_to_string(site_folder.join("manifest.sha256")).unwrap();
    let candidate_hash = site_files::hex_sha256(b"{\"version\":1,\"candidate_id\":10}");
    assert!(
        manifest.contains(&format!("{candidate_hash}  candidates/10.json\n")),
        "{manifest}"
    );
    assert!(manifest.contains("  vendor/pmtiles.js\n") && !manifest.contains("manifest.sha256"));
    assert_eq!(manifest.lines().count(), 34, "{manifest}");
}

#[test]
fn a_file_not_on_the_list_stops_the_build() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    example_data_folder(&root);
    fs::write(root.join("processed/engine/site/candidates/notes.txt"), b"x").unwrap();
    let web_folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
    let error = build_site(&root, (&web_folder, &root.join("wasm_build"))).unwrap_err();
    assert!(error.to_string().contains("refusing"), "{error}");
}

#[test]
fn a_missing_wasm_module_stops_the_build() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    example_data_folder(&root);
    fs::remove_file(root.join("wasm_build/site_engine_bg.wasm")).unwrap();
    let web_folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
    let error = build_site(&root, (&web_folder, &root.join("wasm_build"))).unwrap_err();
    assert!(error.to_string().contains("just build-wasm"), "{error}");
}

#[test]
fn missing_tiles_stop_the_build() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let site_folder = root.join("site");
    fs::create_dir_all(&site_folder).unwrap();
    assert!(copy_tiles(&root, &site_folder).is_err());
}
