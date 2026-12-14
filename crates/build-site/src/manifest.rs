//! `data/site/manifest.sha256`: the SHA-256 of every file the build put in the folder (security #13, step
//! [2]). After an upload, the live site's files are compared with it.
//!
//! # What this file does, function by function
//!
//! 1. [`write_manifest`]: one `sha256sum` line per file, sorted by path; returns how many files.
//!    1. [`site_file_paths`]: every file under the site folder, as paths relative to it.
//!       - [`add_folder_files`]: the files of one folder and of the folders inside it.
//!    2. [`site_files::hex_sha256`]: each file's hash.
//!
//! The lines are in `sha256sum` format (`<hash>  <path>`, `/` between folders), so `sha256sum -c
//! manifest.sha256` checks a copy of the folder.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use files::safe_fs;

use crate::site_files;

/// The manifest's name, in the site folder.
pub const MANIFEST_NAME: &str = "manifest.sha256";

/// Writes `<site_folder>/manifest.sha256`, every other file of the folder in it; returns how many.
pub fn write_manifest(root: &Path, site_folder: &Path) -> Result<usize> {
    let paths = site_file_paths(site_folder)?;
    let mut manifest = String::new();
    for relative_path in &paths {
        let bytes = fs::read(site_folder.join(relative_path))
            .with_context(|| format!("reading {}", relative_path.display()))?;
        let slash_path = relative_path
            .components()
            .map(|component| component.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        manifest.push_str(&format!("{}  {slash_path}\n", site_files::hex_sha256(&bytes)));
    }
    safe_fs::write_atomic(root, &site_folder.join(MANIFEST_NAME), manifest.as_bytes())?;
    Ok(paths.len())
}

/// Every file under `site_folder` but the manifest, relative to it, sorted.
fn site_file_paths(site_folder: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    add_folder_files(site_folder, Path::new(""), &mut paths)?;
    paths.retain(|path| path != Path::new(MANIFEST_NAME));
    paths.sort();
    Ok(paths)
}

/// Adds the files of `<site_folder>/<relative_folder>` and of every folder inside it to `paths`.
fn add_folder_files(site_folder: &Path, relative_folder: &Path, paths: &mut Vec<PathBuf>) -> Result<()> {
    let folder = site_folder.join(relative_folder);
    for entry in fs::read_dir(&folder).with_context(|| format!("reading {}", folder.display()))? {
        let entry = entry?;
        let relative_path = relative_folder.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            add_folder_files(site_folder, &relative_path, paths)?;
        } else {
            paths.push(relative_path);
        }
    }
    Ok(())
}
