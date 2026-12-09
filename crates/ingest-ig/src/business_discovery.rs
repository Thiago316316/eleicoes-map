//! Step 10a: a candidate's public Instagram profile and posts, from Business Discovery,
//! kept raw under `data/raw/meta/instagram/<sample>/<username>/`.
//!
//! # What this file does, function by function
//!
//! 1. [`Credentials::from_environment`]: the token and our account id.
//!    - [`Credentials::ask_meta`]: one call to Meta with the token; [`Credentials::asker`]: that,
//!      as the [`DiscoveryAsker`] the fetch uses (tests make theirs with their own answers).
//!    - `samples::sample_named`: the sample a `--sample <name>` asks for ([`samples`]).
//! 2. [`sample_folders`]: [`start_sample`] / [`start_sample_again`] before the accounts,
//!    [`finish_sample`] after them.
//! 3. [`fetch_account`]: one account's profile and posts, every answer saved.
//!    1. `discovery_answer::is_valid_username`: Instagram's rule, checked before asking.
//!    2. [`where_to_start`]: from nothing, from a stopped run's cursor, or already done.
//!       - `saved_progress::saved_progress`: what a stopped run left for the account.
//!    3. `account_fetch::AccountFetch::fetch_answers_from`: asks page after page until the end
//!       or the sample's start day, saving each answer ([`account_fetch`]).
//!
//! # How Business Discovery is asked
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
//!
//! A run that stops (rate limit, expired token) **continues** next time: the answers stay in
//! `<sample>.part/`, each one saves the cursor of the next (`next_after`, `null` on the last), and
//! the next run skips finished accounts and asks the unfinished one from that cursor.

mod account_fetch;
mod discovery_answer;
mod sample_folders;
mod samples;
mod saved_progress;

use std::path::Path;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, ensure};
use files::api::{self, AccessToken, ApiResponse};
use files::safe_fs;

use crate::calendar;
use account_fetch::AccountFetch;
use discovery_answer::is_valid_username;
pub use sample_folders::{finish_sample, start_sample, start_sample_again};
pub use samples::{PRESIDENT_ROUND_2, Sample, sample_named};
use saved_progress::{SavedProgress, saved_progress};

const GRAPH_HOST: &str = "graph.facebook.com";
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
/// On a rate-limit error, wait this long and ask again, up to [`MOST_RATE_LIMIT_WAITS`] times in a row
/// (the count starts again after any answer that is not a rate limit).
const RATE_LIMIT_WAIT: Duration = Duration::from_secs(15 * 60);
pub(crate) const MOST_RATE_LIMIT_WAITS: u32 = 8;

/// What happened to one username.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountOutcome {
    /// Profile and posts saved: `posts` in all, of which `from_earlier_run` were saved by a run
    /// that stopped (the rest by this one).
    Fetched { posts: usize, from_earlier_run: usize },
    /// Meta found no Business or Creator account with that name (it doesn't exist, it is a
    /// personal account, or it is age-restricted). Meta's message is saved.
    NotVisible,
    /// The declared text can't be an Instagram username; nothing was asked.
    InvalidUsername,
}

/// One call to the API: the URL → its answer. Meta in a real run; a test's answers in tests.
pub type AskApi<'ask> = &'ask mut dyn FnMut(&str) -> Result<ApiResponse>;

/// How long a fetch waits: between calls, and on a rate limit (zero in tests).
#[derive(Clone, Copy)]
pub struct Waits {
    pub between_calls: Duration,
    pub on_rate_limit: Duration,
}

/// How the accounts are asked: as which account, through which call, with which waits.
pub struct DiscoveryAsker<'ask> {
    /// Our account id: digits only (it goes in the URL path).
    pub account_id: String,
    pub ask: AskApi<'ask>,
    pub waits: Waits,
}

/// The token and our account id, both from the environment.
pub struct Credentials {
    token: AccessToken,
    account_id: String,
}

impl Credentials {
    /// Our account id from `.env` (digits only, it goes in the URL path) and the token.
    pub fn from_environment() -> Result<Self> {
        let account_id = std::env::var(ACCOUNT_VARIABLE).with_context(|| {
            format!(
                "{ACCOUNT_VARIABLE} is not set: copy .env.example to .env, fill in the id, \
                 and run through `just fetch-instagram-sample` (just loads .env)"
            )
        })?;
        ensure!(
            !account_id.is_empty() && account_id.bytes().all(|byte| byte.is_ascii_digit()),
            "{ACCOUNT_VARIABLE} must be digits only"
        );
        Ok(Self {
            token: AccessToken::from_environment(TOKEN_VARIABLE)?,
            account_id,
        })
    }

    /// One call to Meta, the token in the header.
    pub fn ask_meta(&self, url: &str) -> Result<ApiResponse> {
        api::get_json(GRAPH_HOST, url, &self.token)
    }

    /// The asker of a real run: our account, `ask_meta` (passed in as `ask`), and the real waits.
    pub fn asker<'ask>(&self, ask: AskApi<'ask>) -> DiscoveryAsker<'ask> {
        DiscoveryAsker {
            account_id: self.account_id.clone(),
            ask,
            waits: Waits {
                between_calls: PAUSE_BETWEEN_CALLS,
                on_rate_limit: RATE_LIMIT_WAIT,
            },
        }
    }
}

/// Where an account's fetch starts: the answer number, the cursor to ask from, and the posts
/// a stopped run already saved.
struct ResumePoint {
    first_answer: usize,
    cursor: Option<String>,
    from_earlier_run: usize,
}

/// An account already done by a stopped run, or where to go on.
enum StartFrom {
    AlreadyDone(AccountOutcome),
    Resume(ResumePoint),
}

/// Fetches one account: profile, then posts newest first, until a post older than
/// `sample.posts_since` or the end. Saves every answer. What a stopped run saved is kept: a
/// finished account isn't asked again, an unfinished one continues from its last cursor.
pub fn fetch_account(
    root: &Path,
    sample: &Sample,
    sample_part: &Path,
    asker: &mut DiscoveryAsker,
    username: &str,
) -> Result<AccountOutcome> {
    // The day of the fetch, saved in every answer: followers are a snapshot of that day.
    let fetched_date = calendar::utc_day(SystemTime::now())?;
    if !is_valid_username(username) {
        return Ok(AccountOutcome::InvalidUsername);
    }
    let folder = sample_part.join(username);
    let resume = match where_to_start(root, &folder, sample)? {
        StartFrom::AlreadyDone(outcome) => return Ok(outcome),
        StartFrom::Resume(resume) => resume,
    };
    safe_fs::create_dir_all(root, &folder)?;
    let mut fetch = AccountFetch {
        root,
        sample,
        folder,
        asker,
        username,
        fetched_date,
        rate_limit_waits: 0,
    };
    fetch.fetch_answers_from(resume)
}

/// What a stopped run left decides where to start. Answers that can't be continued (saved
/// before `next_after` existed) are deleted and the account is asked again from the start.
/// The answers after a stop are saved with that day's `fetched_date`; the tables take the
/// profile (and its date) from the first answer.
fn where_to_start(root: &Path, folder: &Path, sample: &Sample) -> Result<StartFrom> {
    Ok(match saved_progress(folder, sample)? {
        SavedProgress::NotVisible => StartFrom::AlreadyDone(AccountOutcome::NotVisible),
        SavedProgress::Finished { posts } => StartFrom::AlreadyDone(AccountOutcome::Fetched {
            posts,
            from_earlier_run: posts,
        }),
        SavedProgress::Unfinished {
            answers,
            posts,
            cursor,
        } => StartFrom::Resume(ResumePoint {
            first_answer: answers,
            cursor: Some(cursor),
            from_earlier_run: posts,
        }),
        SavedProgress::Nothing => {
            if folder.exists() {
                safe_fs::remove_dir_all(root, folder)?;
            }
            StartFrom::Resume(ResumePoint {
                first_answer: 0,
                cursor: None,
                from_earlier_run: 0,
            })
        }
    })
}
