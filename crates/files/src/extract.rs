//! Extracting a ZIP safely. Risk numbers refer to
//! docs/security_risc_to_evaluate.md.
//!
//! The whole archive is checked against [`Limits`] *before* anything is
//! written, so a bad ZIP leaves the disk untouched (#5).

use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};

use crate::safe_fs;

/// Zip-bomb limits (#5).
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Most files a ZIP may contain (TSE ZIPs have ~30: 27 states, BR, BRASIL, PDF).
    pub max_entries: usize,
    /// Most bytes all files may add up to once extracted.
    pub max_total_bytes: u64,
    /// Highest compression ratio accepted for files bigger than 1 MiB.
    /// TSE CSVs compress about 7:1; a zip bomb is typically 1000:1 or more.
    pub max_ratio: u64,
}

pub const DEFAULT_LIMITS: Limits = Limits {
    max_entries: 200,
    max_total_bytes: 20 * 1024 * 1024 * 1024, // 20 GiB
    max_ratio: 100,
};

/// The ratio check only applies above this size; tiny files can compress
/// absurdly well without being dangerous.
const RATIO_MIN_BYTES: u64 = 1024 * 1024;

/// Extracts `zip_path` into `extract_folder` (inside the data folder `root`).
///
/// - `fresh = true` (a new ZIP was downloaded): `extract_folder` is deleted and rebuilt,
///   so no file from an older version survives.
/// - `fresh = false`: files that already exist are reused only if their size
///   **and CRC32** match the ZIP's record; otherwise they are rewritten (#6).
/// - `keep` chooses which files to extract (e.g. only `_BRASIL.csv`). Every
///   entry is still checked against the limits, extracted or not.
///
/// Returns the paths of the extracted files.
pub fn extract(
    root: &Path,
    zip_path: &Path,
    extract_folder: &Path,
    fresh: bool,
    limits: Limits,
    keep: impl Fn(&Path) -> bool,
) -> Result<Vec<PathBuf>> {
    let file = File::open(zip_path).with_context(|| format!("opening {}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file))
        .with_context(|| format!("{} is not a valid ZIP", zip_path.display()))?;

    let mut plan = check_archive(&mut archive, limits)
        .with_context(|| format!("refusing to extract {}", zip_path.display()))?;
    plan.retain(|(_, name)| keep(name));

    if fresh && extract_folder.exists() {
        safe_fs::remove_dir_all(root, extract_folder)?;
    }
    safe_fs::create_dir_all(root, extract_folder)?;

    let (mut written, mut reused) = (0, 0);
    let mut paths = Vec::with_capacity(plan.len());
    for (index, name) in plan {
        let mut entry = archive.by_index(index)?;
        let destination = extract_folder.join(&name);

        if !fresh && matches_entry(root, &destination, entry.size(), entry.crc32())? {
            reused += 1;
        } else {
            if let Some(parent) = destination.parent() {
                safe_fs::create_dir_all(root, parent)?;
            }
            let declared = entry.size();
            let mut destination_file = safe_fs::create_fresh(root, &destination)?;
            // Never write more than the size the ZIP declared (+1 byte to detect
            // a lie). The zip crate also checks the CRC32 when the entry ends.
            let copied = io::copy(&mut (&mut entry).take(declared + 1), &mut destination_file)
                .with_context(|| format!("extracting {}", destination.display()))?;
            ensure!(
                copied == declared,
                "{name:?}: declared {declared} bytes but contains more"
            );
            safe_fs::finish(destination_file, &destination)?;
            written += 1;
        }
        paths.push(destination);
    }
    println!(
        "extracted {written} files, reused {reused} verified files in {}",
        extract_folder.display()
    );
    Ok(paths)
}

/// Checks every entry before writing anything. Returns (index, safe relative
/// path) for each file to extract.
fn check_archive<Archive: Read + io::Seek>(
    archive: &mut zip::ZipArchive<Archive>,
    limits: Limits,
) -> Result<Vec<(usize, PathBuf)>> {
    ensure!(
        archive.len() <= limits.max_entries,
        "{} entries, above the limit of {}",
        archive.len(),
        limits.max_entries
    );
    let mut total: u64 = 0;
    let mut plan = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index)?;
        if entry.is_dir() {
            continue;
        }
        if entry.is_symlink() {
            bail!("entry {:?} is a symlink", entry.name());
        }
        // `enclosed_name` rejects "../x" and absolute paths (zip-slip).
        let Some(name) = entry.enclosed_name() else {
            bail!("entry {:?} has an unsafe path", entry.name());
        };
        let (size, packed) = (entry.size(), entry.compressed_size());
        if size > RATIO_MIN_BYTES {
            let ratio = size / packed.max(1);
            ensure!(
                ratio <= limits.max_ratio,
                "entry {name:?} compresses {ratio}:1, above the limit of {}:1",
                limits.max_ratio
            );
        }
        total = total.saturating_add(size);
        ensure!(
            total <= limits.max_total_bytes,
            "files add up to more than {} bytes once extracted",
            limits.max_total_bytes
        );
        plan.push((index, name));
    }
    Ok(plan)
}

/// True if `destination` is a regular file with exactly this size and CRC32.
fn matches_entry(root: &Path, destination: &Path, size: u64, crc32: u32) -> Result<bool> {
    safe_fs::ensure_no_symlinks(root, destination)?;
    let Ok(metadata) = fs::symlink_metadata(destination) else {
        return Ok(false);
    };
    if !metadata.is_file() || metadata.len() != size {
        return Ok(false);
    }
    let mut file = BufReader::new(File::open(destination)?);
    let mut hasher = crc32fast::Hasher::new();
    let mut chunk = vec![0; 64 * 1024];
    loop {
        let read = file.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        hasher.update(&chunk[..read]);
    }
    Ok(hasher.finalize() == crc32)
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)] // tests build fixtures in temporary folders
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn make_zip(path: &Path, files: &[(&str, &[u8])]) {
        let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, data) in files {
            writer.start_file(*name, SimpleFileOptions::default()).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }

    fn setup() -> (tempfile::TempDir, PathBuf) {
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        (temporary_folder, root)
    }

    #[test]
    fn extracts_then_reuses_then_repairs_a_tampered_file() {
        let (_temporary_folder, root) = setup();
        let zip = root.join("a.zip");
        make_zip(&zip, &[("x_BRASIL.csv", b"hello"), ("sub/y.csv", b"world")]);
        let extract_folder = root.join("a");

        let files = extract(&root, &zip, &extract_folder, true, DEFAULT_LIMITS, |_| true).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(fs::read(extract_folder.join("sub/y.csv")).unwrap(), b"world");

        // Same size, different content: the CRC32 check catches it.
        fs::write(extract_folder.join("x_BRASIL.csv"), b"HELLO").unwrap();
        extract(&root, &zip, &extract_folder, false, DEFAULT_LIMITS, |_| true).unwrap();
        assert_eq!(fs::read(extract_folder.join("x_BRASIL.csv")).unwrap(), b"hello");
    }

    #[test]
    fn extracts_only_the_files_kept() {
        let (_temporary_folder, root) = setup();
        let zip = root.join("a.zip");
        make_zip(&zip, &[("x_SP.csv", b"1"), ("x_BRASIL.csv", b"2")]);
        let extract_folder = root.join("a");
        let keep = |path: &Path| path.to_string_lossy().ends_with("_BRASIL.csv");
        let files = extract(&root, &zip, &extract_folder, true, DEFAULT_LIMITS, keep).unwrap();
        assert_eq!(files, vec![extract_folder.join("x_BRASIL.csv")]);
        assert!(!extract_folder.join("x_SP.csv").exists());
    }

    #[test]
    fn fresh_extract_removes_files_from_an_older_version() {
        let (_temporary_folder, root) = setup();
        let zip = root.join("a.zip");
        let extract_folder = root.join("a");
        make_zip(&zip, &[("old.csv", b"1")]);
        extract(&root, &zip, &extract_folder, true, DEFAULT_LIMITS, |_| true).unwrap();
        make_zip(&zip, &[("new.csv", b"2")]);
        extract(&root, &zip, &extract_folder, true, DEFAULT_LIMITS, |_| true).unwrap();
        assert!(!extract_folder.join("old.csv").exists());
        assert!(extract_folder.join("new.csv").exists());
    }

    #[test]
    fn rejects_path_traversal_without_writing_anything() {
        let (_temporary_folder, root) = setup();
        let zip = root.join("a.zip");
        make_zip(&zip, &[("ok.csv", b"1"), ("../evil.csv", b"2")]);
        let error = extract(&root, &zip, &root.join("a"), true, DEFAULT_LIMITS, |_| true).unwrap_err();
        assert!(format!("{error:#}").contains("unsafe path"), "{error:#}");
        assert!(!root.join("a/ok.csv").exists(), "checked before writing");
        assert!(!root.join("evil.csv").exists());
    }

    #[test]
    fn rejects_symlink_entries() {
        let (_temporary_folder, root) = setup();
        let zip = root.join("a.zip");
        let mut writer = zip::ZipWriter::new(File::create(&zip).unwrap());
        writer
            .add_symlink("link.csv", "/etc/passwd", SimpleFileOptions::default())
            .unwrap();
        writer.finish().unwrap();
        let error = extract(&root, &zip, &root.join("a"), true, DEFAULT_LIMITS, |_| true).unwrap_err();
        assert!(format!("{error:#}").contains("symlink"), "{error:#}");
    }

    #[test]
    fn rejects_zip_bombs() {
        let (_temporary_folder, root) = setup();
        let zip = root.join("bomb.zip");
        // 8 MiB of zeros compresses about 1000:1.
        make_zip(&zip, &[("zeros.csv", &vec![0u8; 8 * 1024 * 1024])]);
        let error = extract(&root, &zip, &root.join("a"), true, DEFAULT_LIMITS, |_| true).unwrap_err();
        assert!(format!("{error:#}").contains("compresses"), "{error:#}");

        let small = Limits {
            max_total_bytes: 3,
            ..DEFAULT_LIMITS
        };
        make_zip(&zip, &[("a.csv", b"12"), ("b.csv", b"34")]);
        assert!(extract(&root, &zip, &root.join("a"), true, small, |_| true).is_err());

        let one_entry_only = Limits {
            max_entries: 1,
            ..DEFAULT_LIMITS
        };
        assert!(extract(&root, &zip, &root.join("a"), true, one_entry_only, |_| true).is_err());
    }
}
