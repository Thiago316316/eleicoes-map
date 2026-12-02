//! One Business Discovery call: the request URL we build, and what we take from the answer.
//!
//! # What this file does, function by function
//!
//! 1. [`is_valid_username`]: Instagram's rule, checked before a username goes in a URL.
//! 2. [`discovery_url`]: the request URL for one account and page.
//!    - [`check_cursor`]: a paging cursor has only the characters cursors have.
//! 3. [`read_answer`]: one answer → a page, "not visible", "rate-limited", or an error.
//!    1. [`answer_for_error`]: what an error answer means.
//!    2. [`split_profile_and_media`]: the profile without `media`, and `media` itself.
//!    3. [`posts_of`]: the posts in `media`.
//!    4. [`next_cursor_of`]: the cursor of the next page, if there is one to follow.

use anyhow::{Context, Result, bail, ensure};
use files::api::{self, GraphError};
use serde_json::Value;

use super::{GRAPH_HOST, POSTS_PER_ANSWER};

const GRAPH_API_VERSION: &str = "v27.0";
const LONGEST_USERNAME: usize = 30;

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

/// One answer, once checked.
#[derive(Debug, PartialEq)]
pub(super) enum Answer {
    Page(AccountPage),
    NotVisible(GraphError),
    /// Too many calls: wait and ask again.
    RateLimited(GraphError),
}

#[derive(Debug, PartialEq)]
pub(super) struct AccountPage {
    /// The profile fields, without `media`.
    pub(super) profile: Value,
    pub(super) posts: Vec<Value>,
    pub(super) next_cursor: Option<String>,
}

/// Instagram's rule: 1–30 of `a–z 0–9 . _` (we store usernames lowercase).
pub(super) fn is_valid_username(username: &str) -> bool {
    (1..=LONGEST_USERNAME).contains(&username.len())
        && username
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_'))
}

/// The request URL. Everything in `fields` is ours or checked: the username by
/// [`is_valid_username`], the cursor by [`check_cursor`]. The whole value is then percent-encoded.
pub(super) fn discovery_url(account_id: &str, username: &str, after: Option<&str>) -> Result<String> {
    let mut media = format!("media.limit({POSTS_PER_ANSWER})");
    if let Some(cursor) = after {
        check_cursor(cursor)?;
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

/// A cursor is letters, digits, `-`, `_` and `=`; anything else (or empty) stops the run.
fn check_cursor(cursor: &str) -> Result<()> {
    ensure!(
        !cursor.is_empty()
            && cursor
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'=')),
        "unexpected characters or empty in a paging cursor"
    );
    Ok(())
}

/// Takes out the profile, the posts and the next cursor; `paging` is read and dropped.
/// "No such Business/Creator account" is an outcome; every other error stops the run.
pub(super) fn read_answer(body: &Value) -> Result<Answer> {
    if let Some(error) = GraphError::in_answer(body) {
        return answer_for_error(error);
    }
    let (profile, media) = split_profile_and_media(body)?;
    let posts = posts_of(media.as_ref());
    let next_cursor = next_cursor_of(media.as_ref(), &posts);
    Ok(Answer::Page(AccountPage {
        profile,
        posts,
        next_cursor,
    }))
}

/// Not visible (110 "Cannot find User", or 100 with subcode 2207013: not a Business/Creator
/// account) and rate limits are outcomes; any other error stops the run, with a hint.
fn answer_for_error(error: GraphError) -> Result<Answer> {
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
    bail!("Business Discovery: {error}\n  hint: {hint}")
}

/// `business_discovery` without its `media`, and the `media` taken out of it.
fn split_profile_and_media(body: &Value) -> Result<(Value, Option<Value>)> {
    let mut profile = body
        .get("business_discovery")
        .cloned()
        .context("the answer has no `business_discovery`")?;
    let media = profile
        .as_object_mut()
        .context("`business_discovery` is not an object")?
        .remove("media");
    Ok((profile, media))
}

/// `media.data`: the page's posts (none if missing).
fn posts_of(media: Option<&Value>) -> Vec<Value> {
    media
        .and_then(|media| media.get("data"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// Business Discovery gives cursors but no `next` URL. A page shorter than asked is **not** the
/// end: four accounts stopped on one with hundreds of posts left on the profile (2026-11-27).
/// So the cursor is followed until a page comes back empty (or without a cursor).
fn next_cursor_of(media: Option<&Value>, posts: &[Value]) -> Option<String> {
    media
        .and_then(|media| media.pointer("/paging/cursors/after"))
        .and_then(Value::as_str)
        .filter(|cursor| !cursor.is_empty() && !posts.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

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

    /// An answer with `posts` posts and, if given, a next-page cursor.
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

    /// The page in an answer that must be one.
    fn read_page(body: &Value) -> AccountPage {
        let Answer::Page(page) = read_answer(body).unwrap() else {
            panic!("expected a page");
        };
        page
    }

    #[test]
    fn the_profile_is_kept_without_media_and_paging() {
        let page = read_page(&page_body(50, Some("QVFI")));
        assert_eq!(
            page.profile,
            json!({"id": "2", "username": "lulaoficial", "followers_count": 21055367})
        );
        assert_eq!(
            (page.posts.len(), page.next_cursor.as_deref()),
            (50, Some("QVFI"))
        );
        // A short page may not be the last one: its cursor is followed...
        assert_eq!(
            read_page(&page_body(3, Some("QVFJ"))).next_cursor.as_deref(),
            Some("QVFJ")
        );
        // ...until an empty page, or one without a cursor.
        for body in [page_body(0, Some("QVFK")), page_body(3, None)] {
            assert_eq!(read_page(&body).next_cursor, None);
        }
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
