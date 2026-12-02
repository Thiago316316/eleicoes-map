//! Step 10b: the raw answers in `data/raw/meta/instagram/<sample>/<username>/` → the tables
//! `instagram/accounts` and `instagram/posts`. Offline: only reads saved files.
//!
//! # What this file does, function by function
//!
//! 1. [`sample_folders`]: every finished sample folder (not `<sample>.part`).
//! 2. [`read_samples`]: every account of every sample → account and post rows.
//!    - [`read_account`]: one account folder.
//!      1. [`not_visible_account`]: the row of an account Business Discovery can't see.
//!      2. [`answer_paths`]: the account's saved answers.
//!      3. [`read_posts`]: the posts of all its answers, each once.
//!         - [`read_post`]: one post → a row.
//!           - [`published_date_of`]: the UTC day of the post's timestamp.
//!           - [`required_text`]: a text field that must be there.
//!           - [`permalink`]: the post's link, only if it is an Instagram one.
//!           - [`carousel_parts`]: how many parts a carousel has, and their types.
//!      4. [`fetched_account`]: the row of an account with its profile.
//!    - Shared readers: [`fetched_date`], [`id_text`], [`count`], [`is_iso_date`], [`file_name`].
//!
//! # The saved answers
//!
//! Each username folder holds either `not_visible.json` or `answer_001.json`, `answer_002.json`...
//! (the profile is repeated in each answer; the first one is used). Anything unexpected (a
//! timestamp not in UTC, a count that isn't a whole number) stops the run.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use tables::instagram::{InstagramAccount, InstagramAccountOutcome, InstagramPost};

use crate::calendar;
use crate::saved_files::{NOT_VISIBLE_FILE, read_json, sorted_entries};

#[derive(Default)]
pub struct AccountRows {
    pub accounts: Vec<InstagramAccount>,
    pub posts: Vec<InstagramPost>,
    /// Posts found twice for one account (kept once).
    pub repeated_posts: usize,
}

/// Every finished sample folder under `data/raw/meta/instagram/` (not `<sample>.part`).
pub fn sample_folders(root: &Path) -> Result<Vec<PathBuf>> {
    let folder = root.join("raw/meta/instagram");
    if !folder.exists() {
        return Ok(Vec::new());
    }
    let mut samples = sorted_entries(&folder)?;
    samples.retain(|path| path.is_dir() && path.extension().is_none_or(|extension| extension != "part"));
    Ok(samples)
}

/// Every account folder of every sample → rows; the first problem stops the run (with the folder).
pub fn read_samples(samples: &[PathBuf]) -> Result<AccountRows> {
    let mut rows = AccountRows::default();
    for sample in samples {
        let sample_name = file_name(sample);
        for account_folder in sorted_entries(sample)? {
            if account_folder.is_dir() {
                read_account(&mut rows, &sample_name, &account_folder)
                    .with_context(|| format!("reading {}", account_folder.display()))?;
            }
        }
    }
    Ok(rows)
}

/// One account folder → its account row, and its posts' rows (each post once).
fn read_account(rows: &mut AccountRows, sample: &str, folder: &Path) -> Result<()> {
    let username = file_name(folder);
    let not_visible = folder.join(NOT_VISIBLE_FILE);
    if not_visible.exists() {
        rows.accounts
            .push(not_visible_account(username, sample, &not_visible)?);
        return Ok(());
    }
    let answers = answer_paths(folder)?;
    let Some(first_answer) = answers.first() else {
        bail!("no answers and no {NOT_VISIBLE_FILE}");
    };
    let first = read_json(first_answer)?;
    let profile = first.get("profile").context("no `profile`")?;
    let posts_fetched = read_posts(rows, &answers, &username, sample)?;
    let fetched_date = fetched_date(&first, first_answer)?;
    rows.accounts.push(fetched_account(
        username,
        sample,
        profile,
        posts_fetched,
        fetched_date,
    )?);
    Ok(())
}

/// An account Business Discovery can't see: no profile, no posts; the day it was asked.
fn not_visible_account(username: String, sample: &str, not_visible: &Path) -> Result<InstagramAccount> {
    Ok(InstagramAccount {
        username,
        sample: sample.to_owned(),
        outcome: InstagramAccountOutcome::NotVisible,
        instagram_user_id: None,
        profile_name: None,
        followers_count: None,
        follows_count: None,
        media_count: None,
        posts_fetched: 0,
        fetched_date: fetched_date(&read_json(not_visible)?, not_visible)?,
    })
}

/// The `.json` files in the account folder, sorted (`answer_001.json` first).
fn answer_paths(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut answers = sorted_entries(folder)?;
    answers.retain(|path| path.extension().is_some_and(|extension| extension == "json"));
    Ok(answers)
}

/// Adds the posts of every answer to `rows`, a post seen before only counted as repeated.
/// Returns how many posts were added.
fn read_posts(rows: &mut AccountRows, answers: &[PathBuf], username: &str, sample: &str) -> Result<u32> {
    let mut seen = HashSet::new();
    let mut posts_fetched: u32 = 0;
    for answer in answers {
        let body = read_json(answer)?;
        let posts = body
            .get("posts")
            .and_then(Value::as_array)
            .with_context(|| format!("{}: no `posts` list", answer.display()))?;
        for post in posts {
            let post = read_post(post, username, sample)
                .with_context(|| format!("a post in {}", answer.display()))?;
            if seen.insert(post.post_id) {
                posts_fetched += 1;
                rows.posts.push(post);
            } else {
                rows.repeated_posts += 1;
            }
        }
    }
    Ok(posts_fetched)
}

/// An account with its profile (from the first answer) and the number of posts read.
fn fetched_account(
    username: String,
    sample: &str,
    profile: &Value,
    posts_fetched: u32,
    fetched_date: String,
) -> Result<InstagramAccount> {
    Ok(InstagramAccount {
        username,
        sample: sample.to_owned(),
        outcome: InstagramAccountOutcome::Fetched,
        instagram_user_id: Some(id_text(profile, "id")?.context("the profile has no `id`")?),
        profile_name: profile.get("name").and_then(Value::as_str).map(str::to_owned),
        followers_count: count(profile, "followers_count")?,
        follows_count: count(profile, "follows_count")?,
        media_count: count(profile, "media_count")?,
        posts_fetched,
        fetched_date,
    })
}

/// One post of an answer → its row.
fn read_post(post: &Value, username: &str, sample: &str) -> Result<InstagramPost> {
    let published_at = required_text(post, "timestamp")?;
    let (carousel_item_count, carousel_media_types) = carousel_parts(post)?;
    Ok(InstagramPost {
        post_id: id_text(post, "id")?.context("no `id`")?,
        username: username.to_owned(),
        sample: sample.to_owned(),
        published_date: published_date_of(published_at)?.to_owned(),
        published_at: published_at.to_owned(),
        media_type: required_text(post, "media_type")?.to_owned(),
        media_product_type: post
            .get("media_product_type")
            .and_then(Value::as_str)
            .map(str::to_owned),
        like_count: count(post, "like_count")?,
        comments_count: count(post, "comments_count")?,
        view_count: count(post, "view_count")?,
        caption: post.get("caption").and_then(Value::as_str).map(str::to_owned),
        permalink: permalink(post)?,
        carousel_item_count,
        carousel_media_types,
    })
}

/// Meta sends UTC with a `+0000` offset; the day is only right for UTC, so any other offset
/// stops the run.
fn published_date_of(published_at: &str) -> Result<&str> {
    published_at
        .strip_suffix("+0000")
        .and_then(|time| time.get(..10))
        .filter(|day| is_iso_date(day))
        .with_context(|| format!("not a UTC timestamp: {published_at:?}"))
}

/// The text of `field`; missing (or not text) stops the run.
fn required_text<'post>(post: &'post Value, field: &str) -> Result<&'post str> {
    post.get(field)
        .and_then(Value::as_str)
        .with_context(|| format!("no `{field}`"))
}

/// The site will link to it, so only an `https://www.instagram.com/` address is accepted.
fn permalink(post: &Value) -> Result<Option<String>> {
    let Some(link) = post.get("permalink").and_then(Value::as_str) else {
        return Ok(None);
    };
    ensure!(
        link.starts_with("https://www.instagram.com/")
            && link
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"/:._-?=&".contains(&byte)),
        "not an Instagram link: {link:?}"
    );
    Ok(Some(link.to_owned()))
}

/// `children.data[].media_type` of a carousel → (count, `IMAGE,VIDEO,...`).
fn carousel_parts(post: &Value) -> Result<(Option<u32>, Option<String>)> {
    let Some(children) = post.pointer("/children/data").and_then(Value::as_array) else {
        return Ok((None, None));
    };
    let types: Vec<&str> = children
        .iter()
        .map(|child| {
            child
                .get("media_type")
                .and_then(Value::as_str)
                .context("a carousel part has no `media_type`")
        })
        .collect::<Result<_>>()?;
    Ok((Some(u32::try_from(types.len())?), Some(types.join(","))))
}

/// The day the answer was fetched: `request.fetched_date` (saved since 2026-11-25), or for
/// older fetches the file's modification day (every file of a fetch is written in one run).
fn fetched_date(body: &Value, path: &Path) -> Result<String> {
    if let Some(day) = body.pointer("/request/fetched_date").and_then(Value::as_str) {
        ensure!(is_iso_date(day), "fetched_date {day:?} is not yyyy-mm-dd");
        return Ok(day.to_owned());
    }
    let modified = fs::metadata(path)?.modified()?;
    calendar::utc_day(modified)
}

/// An id Meta sends as text of digits (`"17841405984892919"`).
fn id_text(object: &Value, field: &str) -> Result<Option<u64>> {
    let Some(text) = object.get(field).and_then(Value::as_str) else {
        return Ok(None);
    };
    ensure!(
        !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()),
        "`{field}` is not an id: {text:?}"
    );
    Ok(Some(text.parse()?))
}

/// A count Meta sends as a JSON number; missing is `None` (likes hidden), anything else an error.
fn count(object: &Value, field: &str) -> Result<Option<u64>> {
    match object.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .map(Some)
            .with_context(|| format!("`{field}` is not a whole number: {value}")),
    }
}

/// `yyyy-mm-dd`: ten characters, digits with `-` in places 5 and 8.
fn is_iso_date(text: &str) -> bool {
    text.len() == 10
        && text.char_indices().all(|(position, character)| {
            if position == 4 || position == 7 {
                character == '-'
            } else {
                character.is_ascii_digit()
            }
        })
}

/// The last part of `path` (a sample or an account folder's name).
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
