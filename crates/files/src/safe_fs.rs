//! File-system helpers that refuse to follow symlinks inside the data folder
//! (risk #8 in docs/security_risc_to_evaluate.md).
//!
//! The data root itself may be a symlink (e.g. to a bigger disk): it is
//! resolved once with `canonicalize`. Below the root, no path component may
//! be a symlink.
//!
//! This is the **only** module allowed to modify the file system: `clippy.toml`
//! bans `std::fs::write`, `File::create`, `rename`, etc. everywhere else, so
//! new code can't bypass these checks by accident. Every function here checks
//! the path at the moment of use (not earlier), because that's when it matters.
#![allow(clippy::disallowed_methods)]

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};

/// Fails if `path` or any of its parents up to `root` is a symlink.
/// Missing components are fine (they'll be created as real folders).
pub fn ensure_no_symlinks(root: &Path, path: &Path) -> Result<()> {
    if !path.starts_with(root) {
        bail!("{} is outside the data folder {}", path.display(), root.display());
    }
    for p in path.ancestors().take_while(|p| p.starts_with(root) && *p != root) {
        match fs::symlink_metadata(p) {
            Ok(m) if m.file_type().is_symlink() => {
                bail!("refusing to use {}: it is a symlink", p.display())
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e).with_context(|| format!("checking {}", p.display())),
        }
    }
    Ok(())
}

/// Creates the folder `dir` (and parents) under `root`, refusing symlinks.
pub fn create_dir_all(root: &Path, dir: &Path) -> Result<()> {
    ensure_no_symlinks(root, dir)?;
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))
}

/// Opens a brand-new file for writing at `path`, replacing any existing file.
///
/// The old file (or symlink) is removed first, then the new one is opened with
/// `create_new` (O_EXCL), which never follows a symlink: if something appears
/// at `path` in between, opening fails instead of writing somewhere else.
pub fn create_fresh(root: &Path, path: &Path) -> Result<BufWriter<File>> {
    ensure_no_symlinks(root, path)?;
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e).with_context(|| format!("removing old {}", path.display())),
    }
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("creating {}", path.display()))?;
    Ok(BufWriter::new(file))
}

/// Flushes and `fsync`s a writer from [`create_fresh`], so the data is really on
/// disk before we rename it or record its hash. Errors are reported, not dropped.
pub fn finish(out: BufWriter<File>, path: &Path) -> Result<()> {
    let file = out
        .into_inner()
        .map_err(|e| e.into_error())
        .with_context(|| format!("flushing {}", path.display()))?;
    file.sync_all()
        .with_context(|| format!("syncing {}", path.display()))
}

/// Finishes a file written to `part` (see [`create_fresh`]) and moves it to
/// `dest`. Readers see either the old file or the complete new one, never half.
pub fn commit(root: &Path, out: BufWriter<File>, part: &Path, dest: &Path) -> Result<()> {
    finish(out, part)?;
    rename(root, part, dest)
}

/// Renames `from` to `to`, both below `root` and not through symlinks.
pub fn rename(root: &Path, from: &Path, to: &Path) -> Result<()> {
    ensure_no_symlinks(root, from)?;
    ensure_no_symlinks(root, to)?;
    fs::rename(from, to).with_context(|| format!("renaming to {}", to.display()))
}

/// Writes `bytes` to `path` atomically: to `<path>.part` first, then renamed.
pub fn write_atomic(root: &Path, path: &Path, bytes: &[u8]) -> Result<()> {
    let part = part_path(path);
    let mut out = create_fresh(root, &part)?;
    out.write_all(bytes)
        .with_context(|| format!("writing {}", part.display()))?;
    commit(root, out, &part, path)
}

/// Deletes the folder `dir` (below `root`) and everything in it.
/// `dir` must be a real folder, not a symlink; std's `remove_dir_all` doesn't
/// follow symlinks found inside it.
pub fn remove_dir_all(root: &Path, dir: &Path) -> Result<()> {
    ensure_no_symlinks(root, dir)?;
    fs::remove_dir_all(dir).with_context(|| format!("removing {}", dir.display()))
}

/// Prepares `path` for an **external program** (e.g. tippecanoe) that will
/// create the file itself: no symlinks on the way, and nothing at `path`.
/// The program must be told not to overwrite (tippecanoe does that by default),
/// so if something appears at `path` in between, it fails instead of writing there.
pub fn clear_for_external_writer(root: &Path, path: &Path) -> Result<()> {
    ensure_no_symlinks(root, path)?;
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| format!("removing old {}", path.display())),
    }
}

/// `foo.zip` -> `foo.zip.part`
pub fn part_path(path: &Path) -> std::path::PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".part");
    s.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_symlinked_folder_below_root() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("raw")).unwrap();

        let err = create_fresh(&root, &root.join("raw/file.csv")).unwrap_err();
        assert!(err.to_string().contains("symlink"), "{err:#}");
    }

    #[test]
    fn replaces_a_symlinked_file_instead_of_writing_through_it() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let victim = root.join("victim.txt");
        fs::write(&victim, "keep me").unwrap();
        let link = root.join("dir/link.csv");
        fs::create_dir(root.join("dir")).unwrap();
        std::os::unix::fs::symlink(&victim, &link).unwrap();

        // The leaf being a symlink is caught by ensure_no_symlinks...
        assert!(create_fresh(&root, &link).is_err());
        // ...and the file it pointed to is untouched.
        assert_eq!(fs::read_to_string(&victim).unwrap(), "keep me");
    }

    #[test]
    fn refuses_paths_outside_root() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        assert!(ensure_no_symlinks(&root, Path::new("/etc/passwd")).is_err());
    }
}
