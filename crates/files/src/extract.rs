//! Extracting a ZIP safely: every entry checked before anything is written.
//!
//! # What this file does, function by function
//!
//! 1. [`extract`]: extracts the files kept from a ZIP into a folder.
//!    1. [`open_archive`]: opens the ZIP file.
//!    2. [`check_archive`]: checks every entry against [`Limits`] and returns the ones to write.
//!       - [`check_entry`]: one entry: not a symlink, a safe path, not a zip bomb.
//!         - [`check_compression_ratio`]: a big file can't compress more than the limit.
//!    3. [`prepare_extract_folder`]: an empty folder for a new ZIP, or the existing one.
//!    4. [`extract_entry`]: one entry → its file, unless an identical file is already there.
//!       - [`matches_entry`]: whether the file on disk has the entry's size and CRC32.
//!         - [`crc32_of_file`]: the CRC32 of a file on disk.
//!       - [`write_entry`]: writes the entry, never more bytes than the ZIP declared.
//!
//! # Rules
//!
//! The whole archive is checked against [`Limits`] *before* anything is written, so a bad ZIP
//! leaves the disk untouched (#5). Risk numbers refer to docs/security_risc_to_evaluate.md.

use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use zip::ZipArchive;
use zip::read::ZipFile;

use crate::safe_fs;

#[cfg(test)]
mod tests;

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

/// What happened to one entry: written now, or an identical file already there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum EntryOutcome {
    Written,
    Reused,
}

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
    let mut archive = open_archive(zip_path)?;
    let mut plan = check_archive(&mut archive, limits)
        .with_context(|| format!("refusing to extract {}", zip_path.display()))?;
    plan.retain(|(_, name)| keep(name));
    prepare_extract_folder(root, extract_folder, fresh)?;

    let (mut written, mut reused) = (0, 0);
    let mut paths = Vec::with_capacity(plan.len());
    for (index, name) in plan {
        let destination = extract_folder.join(&name);
        match extract_entry(root, archive.by_index(index)?, &destination, fresh)? {
            EntryOutcome::Written => written += 1,
            EntryOutcome::Reused => reused += 1,
        }
        paths.push(destination);
    }
    println!(
        "extracted {written} files, reused {reused} verified files in {}",
        extract_folder.display()
    );
    Ok(paths)
}

/// Opens the ZIP at `zip_path`; not a ZIP stops the run.
fn open_archive(zip_path: &Path) -> Result<ZipArchive<BufReader<File>>> {
    let file = File::open(zip_path).with_context(|| format!("opening {}", zip_path.display()))?;
    ZipArchive::new(BufReader::new(file))
        .with_context(|| format!("{} is not a valid ZIP", zip_path.display()))
}

/// Checks every entry before writing anything. Returns (index, safe relative
/// path) for each file to extract.
fn check_archive<Archive: Read + io::Seek>(
    archive: &mut ZipArchive<Archive>,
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
        let Some(name) = check_entry(&entry, limits)? else {
            continue;
        };
        total = total.saturating_add(entry.size());
        ensure!(
            total <= limits.max_total_bytes,
            "files add up to more than {} bytes once extracted",
            limits.max_total_bytes
        );
        plan.push((index, name));
    }
    Ok(plan)
}

/// One entry's safe relative path; `None` for a folder. A symlink, an unsafe path
/// (zip-slip) or a zip bomb stops the run.
fn check_entry<Entry: Read>(entry: &ZipFile<'_, Entry>, limits: Limits) -> Result<Option<PathBuf>> {
    if entry.is_dir() {
        return Ok(None);
    }
    if entry.is_symlink() {
        bail!("entry {:?} is a symlink", entry.name());
    }
    // `enclosed_name` rejects "../x" and absolute paths (zip-slip).
    let Some(name) = entry.enclosed_name() else {
        bail!("entry {:?} has an unsafe path", entry.name());
    };
    check_compression_ratio(&name, entry.size(), entry.compressed_size(), limits)?;
    Ok(Some(name))
}

/// Above [`RATIO_MIN_BYTES`], a file can't be more than `max_ratio` times its packed size.
fn check_compression_ratio(name: &Path, size: u64, packed: u64, limits: Limits) -> Result<()> {
    if size > RATIO_MIN_BYTES {
        let ratio = size / packed.max(1);
        ensure!(
            ratio <= limits.max_ratio,
            "entry {name:?} compresses {ratio}:1, above the limit of {}:1",
            limits.max_ratio
        );
    }
    Ok(())
}

/// A new ZIP (`fresh`) starts from an empty folder; otherwise the folder is kept.
fn prepare_extract_folder(root: &Path, extract_folder: &Path, fresh: bool) -> Result<()> {
    if fresh && extract_folder.exists() {
        safe_fs::remove_dir_all(root, extract_folder)?;
    }
    safe_fs::create_dir_all(root, extract_folder)
}

/// Writes one entry to `destination`, unless (not `fresh`) an identical file is there.
fn extract_entry<Entry: Read>(
    root: &Path,
    entry: ZipFile<'_, Entry>,
    destination: &Path,
    fresh: bool,
) -> Result<EntryOutcome> {
    if !fresh && matches_entry(root, destination, entry.size(), entry.crc32())? {
        return Ok(EntryOutcome::Reused);
    }
    if let Some(parent) = destination.parent() {
        safe_fs::create_dir_all(root, parent)?;
    }
    write_entry(root, entry, destination)?;
    Ok(EntryOutcome::Written)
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
    Ok(crc32_of_file(destination)? == crc32)
}

/// The CRC32 of the file at `path`, read in 64 KiB chunks.
fn crc32_of_file(path: &Path) -> Result<u32> {
    let mut file = BufReader::new(File::open(path)?);
    let mut hasher = crc32fast::Hasher::new();
    let mut chunk = vec![0; 64 * 1024];
    loop {
        let read = file.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        hasher.update(&chunk[..read]);
    }
    Ok(hasher.finalize())
}

/// Never writes more than the size the ZIP declared (+1 byte to detect a lie). The zip
/// crate also checks the CRC32 when the entry ends.
fn write_entry<Entry: Read>(root: &Path, mut entry: ZipFile<'_, Entry>, destination: &Path) -> Result<()> {
    let declared = entry.size();
    let mut destination_file = safe_fs::create_fresh(root, destination)?;
    let copied = io::copy(&mut (&mut entry).take(declared + 1), &mut destination_file)
        .with_context(|| format!("extracting {}", destination.display()))?;
    ensure!(
        copied == declared,
        "{:?}: declared {declared} bytes but contains more",
        entry.name()
    );
    safe_fs::finish(destination_file, destination)
}
