//! The sample's folder: filled in `<sample>.part/`, put in place only once complete.
//!
//! # What this file does, function by function
//!
//! 1. [`start_sample`]: a `<sample>.part/` to fill, or the one a stopped run left (to continue).
//! 2. [`start_sample_again`]: a `<sample>.part/` with every account of the finished sample except
//!    those to ask again.
//!    - [`check_can_ask_again`]: there is a finished sample and no unfinished one.
//!    - [`folder_name`]: an account folder's name (its username).
//!    - [`copy_account_folder`]: copies one account's answers into the new `.part`.
//! 3. [`finish_sample`]: the complete `.part` replaces the previous fetch.
//!    - [`sample_folder`]: the sample's folder, `data/raw/meta/instagram/<sample>/`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use files::safe_fs;

use super::Sample;
use crate::saved_files::sorted_entries;

/// Starts a fetch in `<sample>.part/`, or continues the one a stopped run left there (then the
/// `bool` is true); [`finish_sample`] puts it in place of the previous one. A failed run (wrong
/// or expired token, rate limit) keeps the previous fetch, and its own answers for the next run.
pub fn start_sample(root: &Path, sample: &Sample) -> Result<(PathBuf, bool)> {
    safe_fs::continue_folder_replacement(root, &sample_folder(root, sample))
}

/// Starts a fetch that asks only `usernames` again: the finished sample is copied to
/// `<sample>.part/` without their folders, so `fetch_account` skips every other account and
/// asks these from their first post. [`finish_sample`] then swaps it in as usual.
/// Refused while an unfinished fetch is in `.part` (finish it first, or delete it).
pub fn start_sample_again(root: &Path, sample: &Sample, usernames: &[String]) -> Result<PathBuf> {
    let finished = sample_folder(root, sample);
    check_can_ask_again(&finished)?;
    let part = safe_fs::start_folder_replacement(root, &finished)?;
    for account in sorted_entries(&finished)? {
        let username = folder_name(&account);
        if account.is_dir() && !usernames.iter().any(|again| again == username) {
            copy_account_folder(root, &account, &part.join(username))?;
        }
    }
    Ok(part)
}

/// A finished fetch must exist, and no unfinished one may be in its `.part`.
fn check_can_ask_again(finished: &Path) -> Result<()> {
    ensure!(
        finished.is_dir(),
        "no finished fetch in {} to ask accounts again: run the whole fetch first",
        finished.display()
    );
    let part = safe_fs::part_path(finished);
    ensure!(
        !part.exists(),
        "an unfinished fetch is in {}: run `just fetch-instagram-sample` to finish it first, or delete it",
        part.display()
    );
    Ok(())
}

/// The last part of `path` as text (an account folder is named after its username).
fn folder_name(path: &Path) -> &str {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
}

/// Copies every file of `account` into `copy` (created), through `safe_fs`.
fn copy_account_folder(root: &Path, account: &Path, copy: &Path) -> Result<()> {
    safe_fs::create_dir_all(root, copy)?;
    for file in sorted_entries(account)? {
        let bytes = fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
        safe_fs::write_atomic(
            root,
            &copy.join(file.file_name().context("a file with no name")?),
            &bytes,
        )?;
    }
    Ok(())
}

/// Replaces the previous fetch with the complete new one.
pub fn finish_sample(root: &Path, sample: &Sample, part: &Path) -> Result<()> {
    safe_fs::replace_folder(root, part, &sample_folder(root, sample))
}

/// `data/raw/meta/instagram/<sample>/`.
pub(super) fn sample_folder(root: &Path, sample: &Sample) -> PathBuf {
    root.join("raw/meta/instagram").join(sample.name)
}

#[cfg(test)]
mod tests {
    use super::super::PRESIDENT_ROUND_2;
    use super::super::saved_progress::answer_file_name;
    use super::*;

    #[test]
    fn asking_accounts_again_keeps_the_others() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let finished = sample_folder(&root, &PRESIDENT_ROUND_2);
        for username in ["lulaoficial", "geracaolula"] {
            let path = finished.join(username).join(answer_file_name(1));
            safe_fs::create_dir_all(&root, path.parent().unwrap()).unwrap();
            safe_fs::write_atomic(&root, &path, b"{}").unwrap();
        }
        let again = ["geracaolula".to_owned()];
        let part = start_sample_again(&root, &PRESIDENT_ROUND_2, &again).unwrap();
        assert!(part.join("lulaoficial").join(answer_file_name(1)).exists());
        assert!(!part.join("geracaolula").exists());
        // The finished fetch is untouched until the new one is swapped in.
        assert!(finished.join("geracaolula").join(answer_file_name(1)).exists());
        // Not over an unfinished fetch.
        assert!(start_sample_again(&root, &PRESIDENT_ROUND_2, &again).is_err());
    }
}
