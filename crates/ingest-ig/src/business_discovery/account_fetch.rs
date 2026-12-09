//! One account being fetched: page after page, each answer saved, rate limits waited out.
//!
//! # What this file does, function by function
//!
//! 1. [`AccountFetch::fetch_answers_from`]: asks page after page until the end or the sample's
//!    start day.
//!    - `discovery_answer::discovery_url`: the request URL.
//!    - [`AccountFetch::ask_for_page`]: one page, waiting out rate limits.
//!      - `discovery_answer::read_answer`: a page, "not visible", or "rate-limited".
//!      - [`AccountFetch::wait_out_rate_limit`]: waits, or stops after too many waits in a row.
//!      - [`AccountFetch::save_not_visible`]: saves Meta's message for that account.
//!    - [`AccountFetch::next_cursor_unless_at_start`]: the next cursor, unless the page reached
//!      the sample's start day.
//!    - [`AccountFetch::save_page`]: saves one page with its request and next cursor.
//!      - [`save`]: JSON → file, refusing any text that carries a token.

use std::path::{Path, PathBuf};
use std::thread;

use anyhow::{Result, bail, ensure};
use files::api::{self, GraphError};
use files::safe_fs;
use serde_json::{Value, json};

use super::discovery_answer::{AccountPage, Answer, discovery_url, read_answer};
use super::saved_progress::{answer_file_name, reached_the_start};
use super::{
    AccountOutcome, DiscoveryAsker, MOST_ANSWERS_PER_ACCOUNT, MOST_RATE_LIMIT_WAITS, ResumePoint, Sample,
};
use crate::saved_files::NOT_VISIBLE_FILE;

/// One account's fetch in progress: where its answers go, who asks, and the rate-limit
/// waits in a row (back to 0 after any other answer).
pub(super) struct AccountFetch<'run, 'ask> {
    pub(super) root: &'run Path,
    pub(super) sample: &'run Sample,
    pub(super) folder: PathBuf,
    pub(super) asker: &'run mut DiscoveryAsker<'ask>,
    pub(super) username: &'run str,
    pub(super) fetched_date: String,
    pub(super) rate_limit_waits: u32,
}

impl AccountFetch<'_, '_> {
    /// Asks page after page from `resume`, saving each, until there's no next cursor (the end,
    /// or the sample's start reached). More than [`MOST_ANSWERS_PER_ACCOUNT`] stops the run.
    pub(super) fn fetch_answers_from(&mut self, resume: ResumePoint) -> Result<AccountOutcome> {
        let ResumePoint {
            first_answer,
            mut cursor,
            from_earlier_run,
        } = resume;
        let mut posts_saved = from_earlier_run;
        for answer_index in first_answer..MOST_ANSWERS_PER_ACCOUNT {
            let url = discovery_url(&self.asker.account_id, self.username, cursor.as_deref())?;
            let Some(page) = self.ask_for_page(&url)? else {
                return Ok(AccountOutcome::NotVisible);
            };
            posts_saved += page.posts.len();
            let next_cursor = self.next_cursor_unless_at_start(&page);
            self.save_page(answer_index + 1, cursor.as_deref(), &page, next_cursor.as_deref())?;
            match next_cursor {
                Some(next) => cursor = Some(next),
                None => {
                    return Ok(AccountOutcome::Fetched {
                        posts: posts_saved,
                        from_earlier_run,
                    });
                }
            }
        }
        bail!(
            "{}: stopped after {MOST_ANSWERS_PER_ACCOUNT} answers: is the cursor looping?",
            self.username
        )
    }

    /// The page's cursor; `None` ends the account: no more pages, or the sample's start reached.
    fn next_cursor_unless_at_start(&self, page: &AccountPage) -> Option<String> {
        page.next_cursor
            .clone()
            .filter(|_| !reached_the_start(&page.posts, self.sample))
    }

    /// The page at `url`. A rate limit is waited out and the same call made again (everything
    /// saved so far stays in the `.part` folder). `None`: the account is not visible (saved).
    fn ask_for_page(&mut self, url: &str) -> Result<Option<AccountPage>> {
        loop {
            thread::sleep(self.asker.waits.between_calls);
            let response = (self.asker.ask)(url)?;
            match read_answer(&response.body)? {
                Answer::RateLimited(error) => self.wait_out_rate_limit(&error)?,
                Answer::NotVisible(error) => {
                    self.save_not_visible(&error)?;
                    return Ok(None);
                }
                Answer::Page(page) => {
                    // The block is over: the next one gets all its waits again.
                    self.rate_limit_waits = 0;
                    return Ok(Some(page));
                }
            }
        }
    }

    /// Waits [`super::Waits::on_rate_limit`] (15 minutes in a real run); past [`MOST_RATE_LIMIT_WAITS`] in a
    /// row (a block of 2 hours: Meta's last 60 minutes), stops instead.
    fn wait_out_rate_limit(&mut self, error: &GraphError) -> Result<()> {
        self.rate_limit_waits += 1;
        ensure!(
            self.rate_limit_waits <= MOST_RATE_LIMIT_WAITS,
            "Business Discovery: still rate-limited after {MOST_RATE_LIMIT_WAITS} waits: {error}\n  \
             hint: run again later: it continues where it stopped (nothing was replaced)"
        );
        println!(
            "  rate limit ({error}): waiting {} minutes ({} of {MOST_RATE_LIMIT_WAITS})",
            self.asker.waits.on_rate_limit.as_secs() / 60,
            self.rate_limit_waits
        );
        thread::sleep(self.asker.waits.on_rate_limit);
        Ok(())
    }

    /// Saves Meta's "not visible" message as [`NOT_VISIBLE_FILE`] in the account's folder.
    fn save_not_visible(&self, error: &GraphError) -> Result<()> {
        save(
            self.root,
            &self.folder.join(NOT_VISIBLE_FILE),
            &json!({
                "request": {"username": self.username, "fetched_date": self.fetched_date},
                "username": self.username,
                "error": error.message,
            }),
        )
    }

    /// Saves one page as `answer_<number>.json`: what was asked, the profile, the posts and
    /// the cursor of the next page (`null` on the last).
    fn save_page(
        &self,
        answer_number: usize,
        cursor: Option<&str>,
        page: &AccountPage,
        next_cursor: Option<&str>,
    ) -> Result<()> {
        save(
            self.root,
            &self.folder.join(answer_file_name(answer_number)),
            &json!({
                "request": {
                    "username": self.username,
                    "after": cursor,
                    "posts_since": self.sample.posts_since,
                    "fetched_date": self.fetched_date,
                },
                "profile": page.profile,
                "posts": page.posts,
                // A paging cursor, not a token (those are refused by `save`).
                "next_after": next_cursor,
            }),
        )
    }
}

/// Writes `value` as pretty JSON to `path`, after checking it carries no token.
fn save(root: &Path, path: &Path, value: &Value) -> Result<()> {
    let text = serde_json::to_string_pretty(value)?;
    api::refuse_tokens(&text)?;
    safe_fs::write_atomic(root, path, text.as_bytes())
}
