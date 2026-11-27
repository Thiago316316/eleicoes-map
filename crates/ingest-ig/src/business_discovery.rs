//! Step 10a: a candidate's public Instagram profile and posts, from Business Discovery,
//! kept raw under `data/raw/meta/instagram/<sample>/<username>/`.
//!
//! Business Discovery is asked **as our own account** (`META_INSTAGRAM_ACCOUNT_ID`, from `.env`):
//! `GET /<our id>?fields=business_discovery.username(<theirs>){...}`. It only sees Business
//! and Creator accounts, and nothing from age-restricted ones. Needs a token with
//! `instagram_basic`, `instagram_manage_insights`, `pages_read_engagement` (roadmap).
//!
//! The username goes **inside the `fields` text**, where `(`, `)`, `{`, `}` and `,` have
//! meaning. A username comes from what candidates typed for the TSE, so it is checked
//! against Instagram's own rule (letters, digits, `.`, `_`, at most 30) before use, and
//! so is the paging cursor. Otherwise `lula){...` could change what we ask for.
//!
//! The token (deployment rule 6) is handled by `files::api` as for the ads: header only,
//! answers saved without `paging`, nothing saved that contains `access_token`.

use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, bail, ensure};
use files::api::{self, AccessToken, GraphError};
use files::safe_fs;

use crate::calendar;
use serde_json::{Value, json};

const GRAPH_HOST: &str = "graph.facebook.com";
const GRAPH_API_VERSION: &str = "v27.0";
pub const TOKEN_VARIABLE: &str = "META_INSTAGRAM_TOKEN";
/// Our Instagram account (`instagram_business_account` of the Page `Eleicoes-map`), the
/// one Business Discovery asks as. Found with `me/accounts?fields=name,instagram_business_account`.
/// Not a secret (it only says which account asks, and gives no access without the token),
/// but it does identify the project's account, so it stays out of the repository: it is
/// set in `.env` (git-ignored; `.env.example` shows the line), which `just` loads.
pub const ACCOUNT_VARIABLE: &str = "META_INSTAGRAM_ACCOUNT_ID";

/// Posts per answer.
const POSTS_PER_ANSWER: u32 = 50;
/// A safety stop for one account (50 × 400 = 20,000 posts).
const MOST_ANSWERS_PER_ACCOUNT: usize = 400;
/// Time between calls. Business Discovery allows about 200 calls an hour per account.
const PAUSE_BETWEEN_CALLS: Duration = Duration::from_secs(3);
const LONGEST_USERNAME: usize = 30;
/// On a rate-limit error, wait this long and ask again, up to [`MOST_RATE_LIMIT_WAITS`] times in a run.
const RATE_LIMIT_WAIT: Duration = Duration::from_secs(15 * 60);
const MOST_RATE_LIMIT_WAITS: u32 = 8;

/// The profile: counts are **today's**, not the campaign's (roadmap, "Followers are a snapshot").
const PROFILE_FIELDS: &[&str] = &[
    "id",
    "username",
    "name",
    "followers_count",
    "follows_count",
    "media_count",
];
/// Each post. Since step 11a also the caption (kept in `data/`, never deployed; the site shows it cut, with
/// `@mentions` removed: step 13), the link to the post, and the type of each carousel part.
/// Not `media_url`: it points at Meta's servers and expires, and we don't store media.
const POST_FIELDS: &[&str] = &[
    "id",
    "timestamp",
    "media_type",
    "media_product_type",
    "like_count",
    "comments_count",
    // Plays; sent only for some posts (videos and reels). Tested 2026-11-26 in the Explorer,
    // with `category` (profile) and `collaborators` (post), which Business Discovery refuses.
    "view_count",
    "caption",
    "permalink",
    "children{media_type}",
];

/// One race to fetch: its folder name and how far back to go.
pub struct Sample {
    pub name: &'static str,
    /// Posts are fetched newest first until one older than this day (`yyyy-mm-dd`).
    pub posts_since: &'static str,
}

/// The president's 2nd round, like the ads sample. Posts back to the start of the year, so the
/// campaign (from 2026-08-16) can be compared with the months before it.
pub const PRESIDENT_ROUND_2: Sample = Sample {
    name: "president_2026_round_2",
    posts_since: "2026-01-01",
};

/// What happened to one username.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountOutcome {
    /// Profile and posts saved.
    Fetched { posts: usize },
    /// Meta found no Business or Creator account with that name (it doesn't exist, it is a
    /// personal account, or it is age-restricted). Meta's message is saved.
    NotVisible,
    /// The declared text can't be an Instagram username; nothing was asked.
    InvalidUsername,
}

/// The token and our account id, both from the environment.
pub struct Credentials {
    token: AccessToken,
    account_id: String,
}

impl Credentials {
    pub fn from_environment() -> Result<Self> {
        let account_id = std::env::var(ACCOUNT_VARIABLE).with_context(|| {
            format!(
                "{ACCOUNT_VARIABLE} is not set: copy .env.example to .env, fill in the id, \
                 and run through `just fetch-instagram-sample` (just loads .env)"
            )
        })?;
        // It goes into the URL path, so digits only.
        ensure!(
            !account_id.is_empty() && account_id.bytes().all(|byte| byte.is_ascii_digit()),
            "{ACCOUNT_VARIABLE} must be digits only"
        );
        Ok(Self {
            token: AccessToken::from_environment(TOKEN_VARIABLE)?,
            account_id,
        })
    }
}

/// Starts a fetch in `<sample>.part/`; [`finish_sample`] puts it in place of the previous
/// one. A failed run (wrong or expired token, rate limit) keeps the previous fetch.
pub fn start_sample(root: &Path, sample: &Sample) -> Result<PathBuf> {
    safe_fs::start_folder_replacement(root, &sample_folder(root, sample))
}

/// Replaces the previous fetch with the complete new one.
pub fn finish_sample(root: &Path, sample: &Sample, part: &Path) -> Result<()> {
    safe_fs::replace_folder(root, part, &sample_folder(root, sample))
}

fn sample_folder(root: &Path, sample: &Sample) -> PathBuf {
    root.join("raw/meta/instagram").join(sample.name)
}

/// Fetches one account: profile, then posts newest first, until a post older than
/// `sample.posts_since` or the end. Saves every answer.
pub fn fetch_account(
    root: &Path,
    sample: &Sample,
    sample_part: &Path,
    credentials: &Credentials,
    username: &str,
) -> Result<AccountOutcome> {
    // The day of the fetch, saved in every answer: followers are a snapshot of that day.
    let fetched_date = calendar::utc_day(SystemTime::now())?;
    if !is_valid_username(username) {
        return Ok(AccountOutcome::InvalidUsername);
    }
    let folder = sample_part.join(username);
    safe_fs::create_dir_all(root, &folder)?;
    let mut cursor: Option<String> = None;
    let mut posts_saved = 0;
    let mut rate_limit_waits = 0;
    for answer_index in 0..MOST_ANSWERS_PER_ACCOUNT {
        let url = discovery_url(&credentials.account_id, username, cursor.as_deref())?;
        // The same call again after a rate-limit wait; everything saved so far stays in the `.part` folder.
        let answer = loop {
            thread::sleep(PAUSE_BETWEEN_CALLS);
            let response = api::get_json(GRAPH_HOST, &url, &credentials.token)?;
            match read_answer(&response.body)? {
                Answer::RateLimited(error) => {
                    rate_limit_waits += 1;
                    ensure!(
                        rate_limit_waits <= MOST_RATE_LIMIT_WAITS,
                        "Business Discovery: still rate-limited after {MOST_RATE_LIMIT_WAITS} waits: {error}\n  \
                         hint: run again later; nothing was replaced"
                    );
                    println!(
                        "  rate limit ({error}): waiting {} minutes ({rate_limit_waits} of {MOST_RATE_LIMIT_WAITS})",
                        RATE_LIMIT_WAIT.as_secs() / 60
                    );
                    thread::sleep(RATE_LIMIT_WAIT);
                }
                Answer::NotVisible(error) => {
                    save(
                        root,
                        &folder.join("not_visible.json"),
                        &json!({
                            "request": {"username": username, "fetched_date": fetched_date},
                            "username": username,
                            "error": error.message,
                        }),
                    )?;
                    return Ok(AccountOutcome::NotVisible);
                }
                Answer::Page(page) => break page,
            }
        };
        posts_saved += answer.posts.len();
        save(
            root,
            &folder.join(format!("answer_{:03}.json", answer_index + 1)),
            &json!({
                "request": {
                    "username": username,
                    "after": cursor,
                    "posts_since": sample.posts_since,
                    "fetched_date": fetched_date,
                },
                "profile": answer.profile,
                "posts": answer.posts,
            }),
        )?;
        let reached_the_start = answer
            .posts
            .last()
            .and_then(|post| post.get("timestamp"))
            .and_then(Value::as_str)
            .is_some_and(|timestamp| timestamp.get(..10).is_some_and(|day| day < sample.posts_since));
        match answer.next_cursor {
            Some(next) if !reached_the_start => cursor = Some(next),
            _ => return Ok(AccountOutcome::Fetched { posts: posts_saved }),
        }
    }
    bail!("{username}: stopped after {MOST_ANSWERS_PER_ACCOUNT} answers: is the cursor looping?")
}

fn save(root: &Path, path: &Path, value: &Value) -> Result<()> {
    let text = serde_json::to_string_pretty(value)?;
    api::refuse_tokens(&text)?;
    safe_fs::write_atomic(root, path, text.as_bytes())
}

/// Instagram's rule: 1–30 of `a–z 0–9 . _` (we store usernames lowercase).
fn is_valid_username(username: &str) -> bool {
    (1..=LONGEST_USERNAME).contains(&username.len())
        && username
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_'))
}

/// The request URL. Everything in `fields` is ours or checked: the username by
/// [`is_valid_username`], the cursor here. The whole value is then percent-encoded.
fn discovery_url(account_id: &str, username: &str, after: Option<&str>) -> Result<String> {
    let mut media = format!("media.limit({POSTS_PER_ANSWER})");
    if let Some(cursor) = after {
        ensure!(
            !cursor.is_empty()
                && cursor
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'=')),
            "unexpected characters or empty in a paging cursor"
        );
        media.push_str(&format!(".after({cursor})"));
    }
    let fields = format!(
        "business_discovery.username({username}){{{},{media}{{{}}}}}",
        PROFILE_FIELDS.join(","),
        POST_FIELDS.join(",")
    );
    Ok(format!(
        "https://{GRAPH_HOST}/{GRAPH_API_VERSION}/{account_id}?fields={}",
        api::encode_query_value(&fields)
    ))
}

/// One answer, once checked.
#[derive(Debug, PartialEq)]
enum Answer {
    Page(AccountPage),
    NotVisible(GraphError),
    /// Too many calls: wait and ask again.
    RateLimited(GraphError),
}

#[derive(Debug, PartialEq)]
struct AccountPage {
    /// The profile fields, without `media`.
    profile: Value,
    posts: Vec<Value>,
    next_cursor: Option<String>,
}

/// Takes out the profile, the posts and the next cursor; `paging` is read and dropped.
/// "No such Business/Creator account" is an outcome; every other error stops the run.
fn read_answer(body: &Value) -> Result<Answer> {
    if let Some(error) = GraphError::in_answer(body) {
        // 110 "Cannot find User", or 100 with subcode 2207013 (not a Business/Creator account).
        if error.code == 110 || (error.code == 100 && error.subcode == 2_207_013) {
            return Ok(Answer::NotVisible(error));
        }
        if error.is_rate_limit() {
            return Ok(Answer::RateLimited(error));
        }
        let hint = match error.code {
            190 => "the token expired or is invalid: make a new one in the Graph API Explorer",
            10 => "a permission is missing: the token needs instagram_manage_insights too (roadmap)",
            _ => "see Meta's error code list",
        };
        bail!("Business Discovery: {error}\n  hint: {hint}");
    }
    let mut profile = body
        .get("business_discovery")
        .cloned()
        .context("the answer has no `business_discovery`")?;
    let media = profile
        .as_object_mut()
        .context("`business_discovery` is not an object")?
        .remove("media");
    let posts = media
        .as_ref()
        .and_then(|media| media.get("data"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    // Business Discovery gives cursors but no `next` URL: an `after` on a full page means more.
    let next_cursor = media
        .as_ref()
        .and_then(|media| media.pointer("/paging/cursors/after"))
        .and_then(Value::as_str)
        .filter(|_| posts.len() == POSTS_PER_ANSWER as usize)
        .map(str::to_owned);
    Ok(Answer::Page(AccountPage {
        profile,
        posts,
        next_cursor,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames_must_follow_instagram_rules() {
        for valid in ["lulaoficial", "denunciabr_", "tvcelular.com.br", "a"] {
            assert!(is_valid_username(valid), "{valid}");
        }
        for invalid in [
            "",
            "Lula",
            "lula){id}",
            "lula oficial",
            "lula,flavio",
            "lulaoficialbluesky.bsky.social1",
            "joão",
        ] {
            assert!(!is_valid_username(invalid), "{invalid}");
        }
    }

    #[test]
    fn the_url_asks_as_our_account_with_no_token() {
        let url = discovery_url("17841479914647518", "lulaoficial", None).unwrap();
        assert!(url.starts_with("https://graph.facebook.com/v27.0/17841479914647518?fields=business_discovery.username%28lulaoficial%29"));
        assert!(url.contains("media.limit%2850%29%7Bid%2Ctimestamp"));
        assert!(url.contains("view_count%2Ccaption%2Cpermalink%2Cchildren%7Bmedia_type%7D%7D"));
        assert!(!url.contains("access_token") && !url.contains("media_url"));
        let next = discovery_url("1", "lulaoficial", Some("QVFIUm-x_y=")).unwrap();
        assert!(next.contains("media.limit%2850%29.after%28QVFIUm-x_y%3D%29"));
        assert!(discovery_url("1", "lulaoficial", Some("abc){id}")).is_err());
    }

    fn page_body(posts: usize, cursor: Option<&str>) -> Value {
        let data: Vec<Value> = (0..posts)
            .map(|index| json!({"id": index.to_string(), "timestamp": "2026-11-24T18:55:36+0000"}))
            .collect();
        let mut media = json!({"data": data});
        if let Some(cursor) = cursor {
            media["paging"] = json!({"cursors": {"after": cursor}});
        }
        json!({"id": "1", "business_discovery": {"id": "2", "username": "lulaoficial", "followers_count": 21055367, "media": media}})
    }

    #[test]
    fn the_profile_is_kept_without_media_and_paging() {
        let Answer::Page(page) = read_answer(&page_body(50, Some("QVFI"))).unwrap() else {
            panic!("expected a page");
        };
        assert_eq!(
            page.profile,
            json!({"id": "2", "username": "lulaoficial", "followers_count": 21055367})
        );
        assert_eq!(
            (page.posts.len(), page.next_cursor.as_deref()),
            (50, Some("QVFI"))
        );
        // A short page is the last one, even with a cursor.
        let Answer::Page(last) = read_answer(&page_body(3, Some("QVFI"))).unwrap() else {
            panic!("expected a page");
        };
        assert_eq!(last.next_cursor, None);
    }

    #[test]
    fn a_missing_account_is_an_outcome_and_other_errors_stop() {
        let not_found =
            json!({"error": {"message": "Invalid user id", "code": 100, "error_subcode": 2207013}});
        assert!(matches!(read_answer(&not_found).unwrap(), Answer::NotVisible(_)));
        let permission =
            json!({"error": {"message": "(#10) Application does not have permission", "code": 10}});
        let error = read_answer(&permission).unwrap_err().to_string();
        assert!(error.contains("instagram_manage_insights"), "{error}");
        // A rate limit is waited out, not an error.
        let busy = json!({"error": {"message": "(#4) Application request limit reached", "code": 4}});
        assert!(matches!(read_answer(&busy).unwrap(), Answer::RateLimited(_)));
    }
}
