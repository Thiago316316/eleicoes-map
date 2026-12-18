//! Copying the page, its libraries and the map tiles into `data/site/`.
//!
//! # What this file does, function by function
//!
//! 1. [`copy_page`]: the page's files, then each library once its hash is checked.
//!    1. [`read_checksums`]: `web/vendor/SHA256SUMS`, name → hash.
//!    2. [`read_checked_library`]: one library's bytes, refused if its hash differs.
//!       - [`hex_sha256`]: the hash of some bytes, as hex (also used by [`crate::manifest`]).
//! 2. [`copy_wasm_module`]: the WASM module and its JS glue, by name (step 13c).
//! 3. [`copy_file`]: one file to its place in the site (also used for the tiles and the engine's files).
//!
//! # Only named files
//!
//! Only files named here are copied (an allowlist): a stray file in `web/`
//! (a note, a backup, a key) can never end up on the server by accident.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use files::safe_fs;
use sha2::{Digest, Sha256};

/// The page's own files, in `web/`.
const PAGE_FILES: &[&str] = &[
    "index.html",
    "sobre.html",
    "style.css",
    "main.js",
    "page_text.js",
    "labels.js",
    "search.js",
    "map.js",
    "cards.js",
    "timeline.js",
    "resizers.js",
    "compare.js",
    "party_colours.js",
    "explanations.js",
    "downloads.js",
    "sources.js",
    "charts.js",
    "chart_data.js",
    "chart_options.js",
];

/// Libraries in `web/vendor/`. Each must match its hash in `web/vendor/SHA256SUMS`.
const VENDOR_FILES: &[&str] = &[
    "maplibre-gl.mjs",
    "maplibre-gl-worker.mjs",
    "maplibre-gl.css",
    "pmtiles.js",
    "echarts.esm.min.mjs",
];

/// The WASM module and its glue, as `wasm-bindgen` names them in `target/site-engine/` (`just build-wasm`).
const WASM_FILES: [&str; 2] = ["site_engine_bg.wasm", "site_engine.js"];

/// Copies the page and vendored libraries from `web_folder` into `site_folder`.
pub fn copy_page(root: &Path, web_folder: &Path, site_folder: &Path) -> Result<()> {
    for name in PAGE_FILES {
        copy_file(root, &web_folder.join(name), &site_folder.join(name))?;
    }
    let vendor_folder = web_folder.join("vendor");
    let expected_hashes = read_checksums(&vendor_folder.join("SHA256SUMS"))?;
    safe_fs::create_dir_all(root, &site_folder.join("vendor"))?;
    for name in VENDOR_FILES {
        let bytes = read_checked_library(&vendor_folder, name, &expected_hashes)?;
        safe_fs::write_atomic(root, &site_folder.join("vendor").join(name), &bytes)?;
    }
    Ok(())
}

/// Copies the WASM module and its glue from `wasm_folder` into `<site_folder>/wasm/`; a missing file stops
/// the build (run `just build-wasm`).
pub fn copy_wasm_module(root: &Path, wasm_folder: &Path, site_folder: &Path) -> Result<()> {
    for name in WASM_FILES {
        let source = wasm_folder.join(name);
        ensure!(
            source.is_file(),
            "{} is missing: run `just build-wasm`",
            source.display()
        );
        copy_file(root, &source, &site_folder.join("wasm").join(name))?;
    }
    Ok(())
}

/// A library's bytes, if their SHA-256 is the one `SHA256SUMS` lists for it.
fn read_checked_library(
    vendor_folder: &Path,
    name: &str,
    expected_hashes: &HashMap<String, String>,
) -> Result<Vec<u8>> {
    let source = vendor_folder.join(name);
    let bytes = fs::read(&source).with_context(|| format!("reading {}", source.display()))?;
    let actual = hex_sha256(&bytes);
    match expected_hashes.get(name) {
        Some(expected) if *expected == actual => Ok(bytes),
        Some(expected) => {
            bail!("{name}: SHA-256 is {actual}, but SHA256SUMS says {expected}; refusing to copy it")
        }
        None => bail!("{name} is not listed in SHA256SUMS"),
    }
}

/// Copies one file (read fully: the largest, the tiles, is ~50 MB).
pub fn copy_file(root: &Path, source: &Path, destination: &Path) -> Result<()> {
    let bytes = fs::read(source).with_context(|| format!("reading {}", source.display()))?;
    if let Some(parent) = destination.parent() {
        safe_fs::create_dir_all(root, parent)?;
    }
    safe_fs::write_atomic(root, destination, &bytes)
}

/// Reads `sha256sum` output: `<64 hex digits>  <file name>` per line.
fn read_checksums(path: &Path) -> Result<HashMap<String, String>> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut hashes = HashMap::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let Some((hash, name)) = line.split_once("  ") else {
            bail!("{}: can't read line {line:?}", path.display());
        };
        ensure!(
            hash.len() == 64 && hash.chars().all(|character| character.is_ascii_hexdigit()),
            "{}: {hash:?} is not a SHA-256",
            path.display()
        );
        hashes.insert(name.to_owned(), hash.to_ascii_lowercase());
    }
    Ok(hashes)
}

/// The SHA-256 of `bytes` as 64 lowercase hex digits.
pub(crate) fn hex_sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_of_abc() {
        assert_eq!(
            hex_sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_library_with_another_hash_or_not_listed_is_refused() {
        let vendor_folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/vendor");
        let wrong = HashMap::from([("pmtiles.js".to_owned(), "0".repeat(64))]);
        let error = read_checked_library(&vendor_folder, "pmtiles.js", &wrong).unwrap_err();
        assert!(error.to_string().contains("refusing"), "{error}");
        assert!(read_checked_library(&vendor_folder, "pmtiles.js", &HashMap::new()).is_err());
    }

    #[test]
    fn vendored_files_match_their_checksums() {
        // The real web/vendor folder: fails if a library was changed without
        // updating SHA256SUMS (or SHA256SUMS without the library).
        let vendor_folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/vendor");
        let expected = read_checksums(&vendor_folder.join("SHA256SUMS")).unwrap();
        for name in VENDOR_FILES {
            let bytes = fs::read(vendor_folder.join(name)).unwrap();
            assert_eq!(expected[*name], hex_sha256(&bytes), "{name}");
        }
    }
}
