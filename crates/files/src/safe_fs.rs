//! File-system helpers that refuse to follow symlinks inside the data folder
//! (risk #8 in docs/security_risc_to_evaluate.md).
//!
//! # What this file does, function by function
//!
//! Every function starts with [`ensure_no_symlinks`]: `path` is below the data root, and no
//! folder on the way is a symlink.
//!
//! 1. Writing one file:
//!    1. [`write_atomic`]: bytes → `<path>.part` → `path`, in one call.
//!       - [`part_path`]: `foo.zip` → `foo.zip.part`.
//!    2. [`create_fresh`]: opens a brand-new file (never through a symlink), for streaming.
//!       - [`remove_file_if_present`]: deletes what was there; nothing there is fine.
//!    3. [`finish`]: flushes and `fsync`s it.
//!    4. [`commit`]: finishes a `.part` file and renames it into place.
//!       - [`rename`]: renames, both ends checked.
//! 2. Folders:
//!    1. [`create_dir_all`]: creates a folder and its parents.
//!    2. [`remove_dir_all`]: deletes a folder and everything in it.
//! 3. Replacing a whole folder only once its new version is complete:
//!    1. [`start_folder_replacement`]: an empty `<folder>.part` to fill.
//!    2. [`continue_folder_replacement`]: the same, but an unfinished `.part` is kept to continue.
//!    3. [`replace_folder`]: the complete `.part` takes the folder's place.
//! 4. [`clear_for_external_writer`]: makes room for a file another program creates (tippecanoe).
//!
//! # Rules
//!
//! The data root itself may be a symlink (e.g. to a bigger disk): it is resolved once with
//! `canonicalize`. Below the root, no path component may be a symlink.
//!
//! This is the **only** module allowed to modify the file system: `clippy.toml` bans
//! `std::fs::write`, `File::create`, `rename`, etc. everywhere else, so new code can't bypass
//! these checks by accident. Every function here checks the path at the moment of use (not
//! earlier), because that's when it matters.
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
    for ancestor in path
        .ancestors()
        .take_while(|ancestor| ancestor.starts_with(root) && *ancestor != root)
    {
        match fs::symlink_metadata(ancestor) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                bail!("refusing to use {}: it is a symlink", ancestor.display())
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error).with_context(|| format!("checking {}", ancestor.display())),
        }
    }
    Ok(())
}

/// Creates the folder `folder` (and parents) under `root`, refusing symlinks.
pub fn create_dir_all(root: &Path, folder: &Path) -> Result<()> {
    ensure_no_symlinks(root, folder)?;
    fs::create_dir_all(folder).with_context(|| format!("creating {}", folder.display()))
}

/// Opens a brand-new file for writing at `path`, replacing any existing file.
///
/// The old file (or symlink) is removed first, then the new one is opened with
/// `create_new` (O_EXCL), which never follows a symlink: if something appears
/// at `path` in between, opening fails instead of writing somewhere else.
pub fn create_fresh(root: &Path, path: &Path) -> Result<BufWriter<File>> {
    ensure_no_symlinks(root, path)?;
    remove_file_if_present(path)?;
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("creating {}", path.display()))?;
    Ok(BufWriter::new(file))
}

/// Flushes and `fsync`s a writer from [`create_fresh`], so the data is really on
/// disk before we rename it or record its hash. Errors are reported, not dropped.
pub fn finish(writer: BufWriter<File>, path: &Path) -> Result<()> {
    let file = writer
        .into_inner()
        .map_err(|error| error.into_error())
        .with_context(|| format!("flushing {}", path.display()))?;
    file.sync_all()
        .with_context(|| format!("syncing {}", path.display()))
}

/// Finishes a file written to `part` (see [`create_fresh`]) and moves it to
/// `destination`. Readers see either the old file or the complete new one, never half.
pub fn commit(root: &Path, writer: BufWriter<File>, part: &Path, destination: &Path) -> Result<()> {
    finish(writer, part)?;
    rename(root, part, destination)
}

/// Renames `from` to `destination`, both below `root` and not through symlinks.
pub fn rename(root: &Path, from: &Path, destination: &Path) -> Result<()> {
    ensure_no_symlinks(root, from)?;
    ensure_no_symlinks(root, destination)?;
    fs::rename(from, destination).with_context(|| format!("renaming to {}", destination.display()))
}

/// Writes `bytes` to `path` atomically: to `<path>.part` first, then renamed.
pub fn write_atomic(root: &Path, path: &Path, bytes: &[u8]) -> Result<()> {
    let part = part_path(path);
    let mut writer = create_fresh(root, &part)?;
    writer
        .write_all(bytes)
        .with_context(|| format!("writing {}", part.display()))?;
    commit(root, writer, &part, path)
}

/// Deletes the folder `folder` (below `root`) and everything in it.
/// `folder` must be a real folder, not a symlink; std's `remove_dir_all` doesn't
/// follow symlinks found inside it.
pub fn remove_dir_all(root: &Path, folder: &Path) -> Result<()> {
    ensure_no_symlinks(root, folder)?;
    fs::remove_dir_all(folder).with_context(|| format!("removing {}", folder.display()))
}

/// Starts filling a folder that replaces `folder` only once complete: returns an empty
/// `<folder>.part` to write into (a leftover from a failed run is deleted first).
/// Finish with [`replace_folder`]. Until then `folder` keeps its previous contents, so a
/// run that fails half way (expired token, network) never loses the last good copy.
pub fn start_folder_replacement(root: &Path, folder: &Path) -> Result<std::path::PathBuf> {
    let part = part_path(folder);
    if part.exists() {
        remove_dir_all(root, &part)?;
    }
    create_dir_all(root, &part)?;
    Ok(part)
}

/// Like [`start_folder_replacement`], but an unfinished `<folder>.part` from an earlier run is
/// **kept**, so a long fetch (rate limits, tokens that expire in an hour or two) continues where it
/// stopped instead of starting over. Returns the `.part` folder and whether it was kept.
/// Once [`replace_folder`] has run there's no `.part`, so the next run starts fresh.
pub fn continue_folder_replacement(root: &Path, folder: &Path) -> Result<(std::path::PathBuf, bool)> {
    let part = part_path(folder);
    ensure_no_symlinks(root, &part)?;
    let kept = part.is_dir();
    create_dir_all(root, &part)?;
    Ok((part, kept))
}

/// Puts the complete `<folder>.part` from [`start_folder_replacement`] or
/// [`continue_folder_replacement`] in place of `folder`.
pub fn replace_folder(root: &Path, part: &Path, folder: &Path) -> Result<()> {
    if folder.exists() {
        remove_dir_all(root, folder)?;
    }
    rename(root, part, folder)
}

/// Prepares `path` for an **external program** (e.g. tippecanoe) that will
/// create the file itself: no symlinks on the way, and nothing at `path`.
/// The program must be told not to overwrite (tippecanoe does that by default),
/// so if something appears at `path` in between, it fails instead of writing there.
pub fn clear_for_external_writer(root: &Path, path: &Path) -> Result<()> {
    ensure_no_symlinks(root, path)?;
    remove_file_if_present(path)
}

/// Deletes the file (or symlink) at `path`; nothing there is fine. Call
/// [`ensure_no_symlinks`] first.
fn remove_file_if_present(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("removing old {}", path.display())),
    }
}

/// `foo.zip` -> `foo.zip.part`: where a file or folder is written before it takes its place.
pub fn part_path(path: &Path) -> std::path::PathBuf {
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    part.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_replaced_only_when_the_new_one_is_complete() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let folder = root.join("raw/sample");
        create_dir_all(&root, &folder).unwrap();
        write_atomic(&root, &folder.join("old.json"), b"old").unwrap();

        // A run that fails half way: the old folder is untouched.
        let part = start_folder_replacement(&root, &folder).unwrap();
        write_atomic(&root, &part.join("new.json"), b"half").unwrap();
        assert!(folder.join("old.json").exists());

        // The next run starts from an empty .part and, once done, takes the old one's place.
        let part = start_folder_replacement(&root, &folder).unwrap();
        assert!(!part.join("new.json").exists());
        write_atomic(&root, &part.join("new.json"), b"new").unwrap();
        replace_folder(&root, &part, &folder).unwrap();
        assert!(folder.join("new.json").exists() && !folder.join("old.json").exists());
        assert!(!part.exists());
    }

    #[test]
    fn an_unfinished_folder_is_kept_to_continue() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let folder = root.join("raw/sample");

        let (part, kept) = continue_folder_replacement(&root, &folder).unwrap();
        assert!(!kept);
        write_atomic(&root, &part.join("answer_001.json"), b"half").unwrap();
        // The run stopped; the next one finds what it saved.
        let (part, kept) = continue_folder_replacement(&root, &folder).unwrap();
        assert!(kept && part.join("answer_001.json").exists());
        replace_folder(&root, &part, &folder).unwrap();
        // Finished: the run after that starts from nothing.
        let (_, kept) = continue_folder_replacement(&root, &folder).unwrap();
        assert!(!kept);
    }

    #[test]
    fn refuses_symlinked_folder_below_root() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("raw")).unwrap();

        let error = create_fresh(&root, &root.join("raw/file.csv")).unwrap_err();
        assert!(error.to_string().contains("symlink"), "{error:#}");
    }

    #[test]
    fn replaces_a_symlinked_file_instead_of_writing_through_it() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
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
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        assert!(ensure_no_symlinks(&root, Path::new("/etc/passwd")).is_err());
    }
}
