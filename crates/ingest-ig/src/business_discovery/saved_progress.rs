//! What a stopped run left for one account in the `.part` folder, so the next run continues.
//!
//! # What this file does, function by function
//!
//! 1. [`saved_progress`]: nothing to continue, not visible, finished, or unfinished from a cursor.
//!    1. [`saved_answer_paths`]: the account's `answer_<n>.json` files, sorted.
//!    2. [`check_numbered_in_order`]: they are `answer_001` to `answer_<count>`, none missing.
//!    3. [`count_posts_and_read_last`]: the posts in all of them, and the last answer.
//!    4. [`check_same_start_day`]: the stopped run asked for the same start day as this one.
//!    5. [`progress_from_last_answer`]: the last answer's `next_after` says how it ended.
//!       - [`reached_the_start`]: the page's last post is older than the start day (also used
//!         when fetching).
//! 2. [`answer_file_name`]: `answer_001.json`, `answer_002.json`...

use std::path::{Path, PathBuf};

use anyhow::{Result, bail, ensure};
use serde_json::Value;

use super::{POSTS_PER_ANSWER, Sample};
use crate::saved_files::{NOT_VISIBLE_FILE, read_json, sorted_entries};

/// What a stopped run left for one account in the `.part` folder.
#[derive(Debug, PartialEq)]
pub(super) enum SavedProgress {
    /// Nothing that can be continued: ask from the first answer.
    Nothing,
    NotVisible,
    Finished {
        posts: usize,
    },
    /// `answers` saved, holding `posts`; the next one is asked from `cursor`.
    Unfinished {
        answers: usize,
        posts: usize,
        cursor: String,
    },
}

/// Reads the account's folder: what was saved, and how the last answer ended. Answers not
/// numbered in order, or asked for another start day, stop the run.
pub(super) fn saved_progress(folder: &Path, sample: &Sample) -> Result<SavedProgress> {
    if !folder.is_dir() {
        return Ok(SavedProgress::Nothing);
    }
    if folder.join(NOT_VISIBLE_FILE).exists() {
        return Ok(SavedProgress::NotVisible);
    }
    let answers = saved_answer_paths(folder)?;
    let Some(last_path) = answers.last() else {
        return Ok(SavedProgress::Nothing);
    };
    check_numbered_in_order(folder, &answers)?;
    let (posts, last) = count_posts_and_read_last(&answers)?;
    check_same_start_day(folder, &last, sample)?;
    progress_from_last_answer(&last, last_path, answers.len(), posts, sample)
}

/// The `answer_*.json` files in `folder`, sorted.
fn saved_answer_paths(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut answers = sorted_entries(folder)?;
    answers.retain(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("answer_") && name.ends_with(".json"))
    });
    Ok(answers)
}

/// Sorted, the last answer must be `answer_<count>`: then none is missing.
fn check_numbered_in_order(folder: &Path, answers: &[PathBuf]) -> Result<()> {
    ensure!(
        answers.last() == Some(&folder.join(answer_file_name(answers.len()))),
        "{}: the answers are not numbered 1 to {}: delete the folder to fetch the account again",
        folder.display(),
        answers.len()
    );
    Ok(())
}

/// The number of posts in all the answers, and the last answer itself.
fn count_posts_and_read_last(answers: &[PathBuf]) -> Result<(usize, Value)> {
    let mut posts = 0;
    let mut last = Value::Null;
    for path in answers {
        last = read_json(path)?;
        posts += last.get("posts").and_then(Value::as_array).map_or(0, Vec::len);
    }
    Ok((posts, last))
}

/// A stopped run that asked for posts since another day can't be continued by this one.
fn check_same_start_day(folder: &Path, last: &Value, sample: &Sample) -> Result<()> {
    let asked_since = last.pointer("/request/posts_since").and_then(Value::as_str);
    ensure!(
        asked_since == Some(sample.posts_since),
        "{}: the unfinished fetch asked for posts since {asked_since:?}, this one since {}: \
         delete the `.part` folder to start over",
        folder.display(),
        sample.posts_since
    );
    Ok(())
}

/// `next_after` `null`: finished; a cursor: unfinished from there. Answers saved before
/// `next_after` existed count as finished if the last page looked like the end (the rule then:
/// a short page), else they are asked again.
fn progress_from_last_answer(
    last: &Value,
    last_path: &Path,
    answer_count: usize,
    posts: usize,
    sample: &Sample,
) -> Result<SavedProgress> {
    let last_posts = last
        .get("posts")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    Ok(match last.get("next_after") {
        Some(Value::Null) => SavedProgress::Finished { posts },
        Some(Value::String(cursor)) => SavedProgress::Unfinished {
            answers: answer_count,
            posts,
            cursor: cursor.clone(),
        },
        Some(other) => bail!("{}: `next_after` is not a cursor: {other}", last_path.display()),
        None if last_posts.len() < POSTS_PER_ANSWER as usize || reached_the_start(last_posts, sample) => {
            SavedProgress::Finished { posts }
        }
        None => SavedProgress::Nothing,
    })
}

/// Posts come newest first: the last one older than the start day means the start was reached.
pub(super) fn reached_the_start(posts: &[Value], sample: &Sample) -> bool {
    posts
        .last()
        .and_then(|post| post.get("timestamp"))
        .and_then(Value::as_str)
        .is_some_and(|timestamp| timestamp.get(..10).is_some_and(|day| day < sample.posts_since))
}

/// `answer_001.json` for 1: three digits, so the files sort in order.
pub(super) fn answer_file_name(number: usize) -> String {
    format!("answer_{number:03}.json")
}

#[cfg(test)]
mod tests {
    use files::safe_fs;
    use serde_json::json;

    use super::super::PRESIDENT_ROUND_2;
    use super::*;

    /// `count` posts all published on `day`.
    fn posts(count: usize, day: &str) -> Vec<Value> {
        (0..count)
            .map(|index| json!({"id": index.to_string(), "timestamp": format!("{day}T12:00:00+0000")}))
            .collect()
    }

    /// Saves `body` as answer `number` in the account folder `account`.
    fn write_answer(root: &Path, account: &Path, number: usize, body: &Value) {
        safe_fs::write_atomic(
            root,
            &account.join(answer_file_name(number)),
            body.to_string().as_bytes(),
        )
        .unwrap();
    }

    /// The `request` of a saved answer, asked for the sample's start day.
    fn request() -> Value {
        json!({"posts_since": PRESIDENT_ROUND_2.posts_since})
    }

    #[test]
    fn a_stopped_fetch_continues_from_the_saved_cursor() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let account = temporary_folder.path().canonicalize().unwrap();
        let progress = || saved_progress(&account, &PRESIDENT_ROUND_2).unwrap();
        assert_eq!(progress(), SavedProgress::Nothing);
        let first = json!({"request": request(), "posts": posts(50, "2026-11-01"), "next_after": "QVFI"});
        write_answer(&account, &account, 1, &first);
        let unfinished = SavedProgress::Unfinished {
            answers: 1,
            posts: 50,
            cursor: "QVFI".to_owned(),
        };
        assert_eq!(progress(), unfinished);
        let last = json!({"request": request(), "posts": posts(10, "2026-10-01"), "next_after": null});
        write_answer(&account, &account, 2, &last);
        assert_eq!(progress(), SavedProgress::Finished { posts: 60 });
    }

    #[test]
    fn answers_saved_before_next_after_count_as_finished_only_at_the_end() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let account = temporary_folder.path().canonicalize().unwrap();
        let progress = || saved_progress(&account, &PRESIDENT_ROUND_2).unwrap();
        let first = json!({"request": request(), "posts": posts(50, "2026-11-01"), "next_after": "QVFI"});
        write_answer(&account, &account, 1, &first);
        // A full page that didn't reach the start can't be continued...
        write_answer(
            &account,
            &account,
            2,
            &json!({"request": request(), "posts": posts(50, "2026-10-01")}),
        );
        assert_eq!(progress(), SavedProgress::Nothing);
        // ...but one that reached it is finished.
        write_answer(
            &account,
            &account,
            2,
            &json!({"request": request(), "posts": posts(50, "2025-12-20")}),
        );
        assert_eq!(progress(), SavedProgress::Finished { posts: 100 });
    }

    #[test]
    fn a_fetch_for_another_start_day_is_not_mixed() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let account = temporary_folder.path().canonicalize().unwrap();
        let other_day = json!({"request": {"posts_since": "2026-08-16"}, "posts": [], "next_after": null});
        write_answer(&account, &account, 1, &other_day);
        assert!(saved_progress(&account, &PRESIDENT_ROUND_2).is_err());
    }
}
