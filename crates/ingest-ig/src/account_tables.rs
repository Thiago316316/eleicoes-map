//! Step 10b: the raw answers in `data/raw/meta/instagram/<sample>/<username>/` → the tables
//! `instagram/accounts` and `instagram/posts`. Offline: only reads saved files.
//!
//! Each username folder holds either `not_visible.json` or `answer_001.json`, `answer_002.json`...
//! (the profile is repeated in each answer; the first one is used). Anything unexpected (a
//! timestamp not in UTC, a count that isn't a whole number) stops the run.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use tables::instagram::{InstagramAccount, InstagramAccountOutcome, InstagramPost};

use crate::calendar;

const NOT_VISIBLE_FILE: &str = "not_visible.json";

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

fn read_account(rows: &mut AccountRows, sample: &str, folder: &Path) -> Result<()> {
    let username = file_name(folder);
    let not_visible = folder.join(NOT_VISIBLE_FILE);
    if not_visible.exists() {
        rows.accounts.push(InstagramAccount {
            username,
            sample: sample.to_owned(),
            outcome: InstagramAccountOutcome::NotVisible,
            instagram_user_id: None,
            profile_name: None,
            followers_count: None,
            follows_count: None,
            media_count: None,
            posts_fetched: 0,
            fetched_date: fetched_date(&read_json(&not_visible)?, &not_visible)?,
        });
        return Ok(());
    }
    let mut answers = sorted_entries(folder)?;
    answers.retain(|path| path.extension().is_some_and(|extension| extension == "json"));
    let Some(first_answer) = answers.first() else {
        bail!("no answers and no {NOT_VISIBLE_FILE}");
    };
    let first = read_json(first_answer)?;
    let profile = first.get("profile").context("no `profile`")?;

    let mut seen = HashSet::new();
    let mut posts_fetched: u32 = 0;
    for answer in &answers {
        let body = read_json(answer)?;
        let posts = body
            .get("posts")
            .and_then(Value::as_array)
            .with_context(|| format!("{}: no `posts` list", answer.display()))?;
        for post in posts {
            let post = read_post(post, &username, sample)
                .with_context(|| format!("a post in {}", answer.display()))?;
            if seen.insert(post.post_id) {
                posts_fetched += 1;
                rows.posts.push(post);
            } else {
                rows.repeated_posts += 1;
            }
        }
    }
    rows.accounts.push(InstagramAccount {
        username,
        sample: sample.to_owned(),
        outcome: InstagramAccountOutcome::Fetched,
        instagram_user_id: Some(id_text(profile, "id")?.context("the profile has no `id`")?),
        profile_name: profile.get("name").and_then(Value::as_str).map(str::to_owned),
        followers_count: count(profile, "followers_count")?,
        follows_count: count(profile, "follows_count")?,
        media_count: count(profile, "media_count")?,
        posts_fetched,
        fetched_date: fetched_date(&first, first_answer)?,
    });
    Ok(())
}

fn read_post(post: &Value, username: &str, sample: &str) -> Result<InstagramPost> {
    let published_at = post
        .get("timestamp")
        .and_then(Value::as_str)
        .context("no `timestamp`")?;
    // Meta sends UTC with a `+0000` offset; the day below is only right for UTC.
    let published_date = published_at
        .strip_suffix("+0000")
        .and_then(|time| time.get(..10))
        .filter(|day| is_iso_date(day))
        .with_context(|| format!("not a UTC timestamp: {published_at:?}"))?;
    let (carousel_item_count, carousel_media_types) = carousel_parts(post)?;
    Ok(InstagramPost {
        post_id: id_text(post, "id")?.context("no `id`")?,
        username: username.to_owned(),
        sample: sample.to_owned(),
        published_date: published_date.to_owned(),
        published_at: published_at.to_owned(),
        media_type: post
            .get("media_type")
            .and_then(Value::as_str)
            .context("no `media_type`")?
            .to_owned(),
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

fn read_json(path: &Path) -> Result<Value> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    serde_json::from_reader(BufReader::new(file)).with_context(|| format!("{} is not JSON", path.display()))
}

fn sorted_entries(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder)
        .with_context(|| format!("reading {}", folder.display()))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    entries.sort();
    Ok(entries)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_post_becomes_a_row() {
        let post = json!({"id": "18026193797707802", "timestamp": "2026-11-24T18:55:36+0000",
            "media_type": "CAROUSEL_ALBUM", "media_product_type": "FEED", "comments_count": 1833});
        let row = read_post(&post, "lulaoficial", "sample").unwrap();
        assert_eq!(row.post_id, 18_026_193_797_707_802);
        assert_eq!(row.published_date, "2026-11-24");
        // Likes hidden on this post.
        assert_eq!((row.like_count, row.comments_count), (None, Some(1833)));
        // Fetched before step 11a: no caption, link or parts.
        assert_eq!(
            (row.caption, row.permalink, row.carousel_item_count),
            (None, None, None)
        );
    }

    #[test]
    fn captions_links_and_carousel_parts() {
        let post = json!({"id": "1", "timestamp": "2026-10-20T12:00:00+0000", "media_type": "CAROUSEL_ALBUM",
            "view_count": 7_567_232, "caption": "Obrigado, Brasil! 🇧🇷 #lula13", "permalink": "https://www.instagram.com/p/DQx_1-a/",
            "children": {"data": [{"media_type": "IMAGE", "id": "2"}, {"media_type": "VIDEO", "id": "3"}]}});
        let row = read_post(&post, "lulaoficial", "sample").unwrap();
        assert_eq!(row.view_count, Some(7_567_232));
        assert_eq!(row.caption.as_deref(), Some("Obrigado, Brasil! 🇧🇷 #lula13"));
        assert_eq!(
            row.permalink.as_deref(),
            Some("https://www.instagram.com/p/DQx_1-a/")
        );
        assert_eq!(
            (row.carousel_item_count, row.carousel_media_types.as_deref()),
            (Some(2), Some("IMAGE,VIDEO"))
        );
        for link in [
            "javascript:alert(1)",
            "https://evil.example/p/1",
            "https://www.instagram.com/p/<x>",
        ] {
            let mut bad = post.clone();
            bad["permalink"] = json!(link);
            assert!(read_post(&bad, "user", "sample").is_err(), "{link}");
        }
    }

    #[test]
    fn unexpected_formats_stop_the_run() {
        let base = json!({"id": "1", "timestamp": "2026-11-24T18:55:36+0000", "media_type": "IMAGE"});
        for (field, value) in [
            ("timestamp", json!("2026-11-24T15:55:36-0300")),
            ("timestamp", json!("24/11/2026")),
            ("id", json!("18a")),
            ("like_count", json!("43347")),
            ("like_count", json!(-1)),
        ] {
            let mut post = base.clone();
            post[field] = value.clone();
            assert!(read_post(&post, "user", "sample").is_err(), "{field} = {value}");
        }
    }

    #[test]
    fn the_saved_fetch_date_wins_over_the_file_date() {
        let body = json!({"request": {"fetched_date": "2026-11-25"}});
        assert_eq!(
            fetched_date(&body, Path::new("/nonexistent")).unwrap(),
            "2026-11-25"
        );
        assert!(fetched_date(&json!({"request": {"fetched_date": "25/11"}}), Path::new("/x")).is_err());
    }
}
