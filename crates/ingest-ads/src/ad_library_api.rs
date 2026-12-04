//! Steps 9b and 11c: fetch ads from Meta's Ad Library API (`ads_archive`), by page or by a
//! candidate's name, and keep the raw answers under `data/raw/meta/ads/<sample>/`.
//!
//! # What this file does, function by function
//!
//! 1. [`fetch_sample`]: refuses a finished sample unless asked to refresh
//!    (`safe_fs::check_fetch_may_start`), reads the token, then [`fetch_sample_with`] asking Meta.
//! 2. [`fetch_sample_with`]: every request, through any way of asking (the tests give answers
//!    themselves), then the `.part` folder swapped in.
//!    1. [`start_or_continue_part`]: a new `<sample>.part/`, or the one a stopped run left.
//!    2. [`SampleFetch::fetch_request`]: one request (up to 10 pages, or one name), answer after
//!       answer.
//!       1. [`ad_search::AdSearch::request_record`]: what the request asks, saved with each answer.
//!       2. [`SampleFetch::where_to_start`]: skip it, continue it, or start it
//!          (`saved_progress::saved_progress`).
//!       3. [`SampleFetch::ask_until_not_rate_limited`]: one call, again after a rate-limit wait.
//!          - [`SampleFetch::wait_out_rate_limit`]: counts the waits and sleeps.
//!       4. [`ads_archive_answer::read_answer`]: the answer's ads and next cursor.
//!       5. [`SampleFetch::save_answer`]: the answer, without `paging`, checked for tokens.
//!       6. [`ads_archive_answer::print_answer_line`]: ads and API usage of the answer.
//!       7. [`check_not_looping`]: a repeated cursor, or too many answers, stops the run (also
//!          checked before continuing a stopped request).
//! 3. [`ad_search`]: what a request searches (pages or a name); [`ads_archive_answer`]: the
//!    request URL, and reading the answer.
//! 4. [`saved_progress`]: what a stopped run left, to continue from.
//! 5. [`samples`]: the samples (races, dates, folders) a `--sample <name>` picks from.
//!
//! # Pages, token, and continuing
//!
//! The candidates' own ads: the pages come from the Report links (step 9d), so we ask by **page
//! id** (`search_page_ids`, up to 10 per request) and campaign dates. Search terms match ad
//! text, so they would also bring ads that only mention the candidate.
//!
//! Those are what step 11c wants: the ads that **mention** a candidate's name, from any page
//! (party, supporters, opponents), in their own sample folder (`<sample>_name_search`). Which
//! candidate's name each request searched is saved with it. Tables come later (9c), from these
//! saved files.
//!
//! The token (deployment rule 6):
//! - read from `META_ACCESS_TOKEN` only, sent in the `Authorization` header (`files::api`);
//! - Meta puts it in `paging.next` URLs and in `ad_snapshot_url`. We never request
//!   `ad_snapshot_url`, follow pages with the `after` cursor instead of `paging.next`,
//!   save the answers **without** their `paging` block, and refuse to save any text
//!   containing `access_token`.
//!
//! A run that stops (rate limit, expired token) **continues** next time: the answers stay in
//! `<sample>.part/`, each one saves the cursor of the next (`next_after`, `null` on the last),
//! and the next run skips finished requests and asks the unfinished one from that cursor.

use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use anyhow::{Result, ensure};
use files::api::{self, AccessToken, ApiResponse, GraphError};
use files::safe_fs;
use serde_json::{Value, json};

pub use ad_search::{AdSearch, page_searches};
use ads_archive_answer::{AnswerPage, FIELDS, ads_archive_url, print_answer_line, read_answer};
pub use samples::{PRESIDENT_ROUND_2, Sample, sample_named};
pub use saved_progress::answer_order;
use saved_progress::{SavedProgress, answer_file_name, saved_progress};

mod ad_search;
mod ads_archive_answer;
mod samples;
mod saved_progress;

/// The only host this module calls (#1, #2).
const GRAPH_HOST: &str = "graph.facebook.com";
pub const TOKEN_VARIABLE: &str = "META_ACCESS_TOKEN";

/// A last safety stop for one request (1,000,000 ads). A looping cursor is caught earlier, when
/// Meta sends back the cursor it was asked with. A name search can be big: `LULA` passed 1,000
/// answers (50,000 ads) on 2026-12-02, the cap until then.
const MOST_RESPONSES_PER_REQUEST: usize = 20_000;
/// Time between calls, to stay far from the rate limit.
const PAUSE_BETWEEN_CALLS: Duration = Duration::from_secs(2);
/// On a rate-limit error, wait this long and ask again, up to [`MOST_RATE_LIMIT_WAITS`] times in a run.
const RATE_LIMIT_WAIT: Duration = Duration::from_secs(15 * 60);
const MOST_RATE_LIMIT_WAITS: u32 = 8;

/// One call to the API: the URL → its answer. Meta in a real run; a test's answers in tests.
pub(crate) type AskApi<'run> = &'run mut dyn FnMut(&str) -> Result<ApiResponse>;

/// How long a fetch waits: between calls, and on a rate limit (zero in tests).
#[derive(Clone, Copy)]
pub(crate) struct Waits {
    pub between_calls: Duration,
    pub on_rate_limit: Duration,
}

/// The waits of a real run.
const META_WAITS: Waits = Waits {
    between_calls: PAUSE_BETWEEN_CALLS,
    on_rate_limit: RATE_LIMIT_WAIT,
};

/// One sample being fetched: where answers go, how to ask, and the counts of the run.
struct SampleFetch<'run> {
    root: &'run Path,
    sample: &'run Sample,
    part: &'run Path,
    ask: AskApi<'run>,
    waits: Waits,
    ads_saved: usize,
    rate_limit_waits: u32,
}

/// Fetches every ad each search finds in the sample's dates from Meta, with the token of
/// [`TOKEN_VARIABLE`]. Returns the number of ads saved (see [`fetch_sample_with`]).
pub fn fetch_sample(root: &Path, sample: &Sample, searches: &[AdSearch], refresh: bool) -> Result<usize> {
    safe_fs::check_fetch_may_start(&root.join("raw/meta/ads").join(sample.name), refresh)?;
    let token = AccessToken::from_environment(TOKEN_VARIABLE)?;
    let mut ask_meta = |url: &str| api::get_json(GRAPH_HOST, url, &token);
    fetch_sample_with(root, sample, searches, &mut ask_meta, META_WAITS)
}

/// One request per search, asked with `ask`; the answers are saved in `<sample>.part/`, and the
/// sample's folder is replaced only when every answer has been saved. Returns the number of ads
/// saved (with those an earlier, stopped run saved).
pub(crate) fn fetch_sample_with(
    root: &Path,
    sample: &Sample,
    searches: &[AdSearch],
    ask: AskApi,
    waits: Waits,
) -> Result<usize> {
    let folder = root.join("raw/meta/ads").join(sample.name);
    let part = start_or_continue_part(root, &folder)?;
    let mut fetch = SampleFetch {
        root,
        sample,
        part: &part,
        ask,
        waits,
        ads_saved: 0,
        rate_limit_waits: 0,
    };
    for (request_index, search) in searches.iter().enumerate() {
        fetch.fetch_request(request_index + 1, search)?;
    }
    safe_fs::replace_folder(root, &part, &folder)?;
    println!("saved {} ads in {}", fetch.ads_saved, folder.display());
    Ok(fetch.ads_saved)
}

/// Written to `<sample>.part/` and swapped in at the end: a failed run (wrong or expired
/// token, rate limit) keeps the previous fetch, and its own answers for the next run.
fn start_or_continue_part(root: &Path, folder: &Path) -> Result<PathBuf> {
    let (part, continued) = safe_fs::continue_folder_replacement(root, folder)?;
    if continued {
        println!(
            "continuing the unfinished fetch in {} (delete it to start over)",
            part.display()
        );
    }
    Ok(part)
}

impl SampleFetch<'_> {
    /// Asks one request answer after answer, following the cursor, saving each answer.
    fn fetch_request(&mut self, request_number: usize, search: &AdSearch) -> Result<()> {
        let request = search.request_record(self.sample);
        let Some((first_answer, mut cursor)) = self.where_to_start(request_number, &request)? else {
            return Ok(());
        };
        for answer_index in first_answer..MOST_RESPONSES_PER_REQUEST {
            if request_number > 1 || answer_index > 0 {
                thread::sleep(self.waits.between_calls);
            }
            let url = ads_archive_url(search, self.sample, cursor.as_deref());
            let response = self.ask_until_not_rate_limited(&url)?;
            let page = read_answer(response.status, &response.body)?;
            self.save_answer(
                request_number,
                answer_index + 1,
                &request,
                cursor.as_deref(),
                &page,
            )?;
            print_answer_line(request_number, answer_index + 1, page.ads.len(), &response.usage);
            match page.next_cursor {
                Some(next) => {
                    check_not_looping(answer_index, cursor.as_deref(), &next)?;
                    cursor = Some(next);
                }
                None => break,
            }
        }
        Ok(())
    }

    /// `None` when an earlier run finished the request; otherwise the first answer to ask
    /// and its cursor. Ads an earlier run saved are counted.
    fn where_to_start(
        &mut self,
        request_number: usize,
        request: &Value,
    ) -> Result<Option<(usize, Option<String>)>> {
        Ok(match saved_progress(self.part, request_number, request)? {
            SavedProgress::Finished { answers, ads } => {
                println!("  request {request_number}: {answers} answers, {ads} ads saved by an earlier run");
                self.ads_saved += ads;
                None
            }
            SavedProgress::Unfinished { answers, ads, cursor } => {
                check_not_looping(answers - 1, None, &cursor)?;
                println!(
                    "  request {request_number}: continuing after answer {answers} ({ads} ads saved by an earlier run)"
                );
                self.ads_saved += ads;
                Some((answers, Some(cursor)))
            }
            SavedProgress::Nothing => Some((0, None)),
        })
    }

    /// The same call again after a rate-limit wait; what was saved stays in the `.part` folder.
    fn ask_until_not_rate_limited(&mut self, url: &str) -> Result<ApiResponse> {
        loop {
            let response = (self.ask)(url)?;
            match GraphError::in_answer(&response.body) {
                Some(error) if error.is_rate_limit() => self.wait_out_rate_limit(&error)?,
                _ => return Ok(response),
            }
        }
    }

    /// Waits [`Waits::on_rate_limit`] ([`RATE_LIMIT_WAIT`] in a real run); after [`MOST_RATE_LIMIT_WAITS`] in a run, stops instead.
    fn wait_out_rate_limit(&mut self, error: &GraphError) -> Result<()> {
        self.rate_limit_waits += 1;
        ensure!(
            self.rate_limit_waits <= MOST_RATE_LIMIT_WAITS,
            "Ad Library API: still rate-limited after {MOST_RATE_LIMIT_WAITS} waits: {error}\n  \
             hint: run again later: it continues where it stopped (nothing was replaced)"
        );
        println!(
            "  rate limit ({error}): waiting {} minutes ({} of {MOST_RATE_LIMIT_WAITS})",
            self.waits.on_rate_limit.as_secs() / 60,
            self.rate_limit_waits
        );
        thread::sleep(self.waits.on_rate_limit);
        Ok(())
    }

    /// Saves the request (with its cursor), the ads and the next cursor; never `paging`.
    fn save_answer(
        &mut self,
        request_number: usize,
        answer_number: usize,
        request: &Value,
        cursor: Option<&str>,
        page: &AnswerPage,
    ) -> Result<()> {
        let mut saved_request = request.clone();
        saved_request["after"] = json!(cursor);
        let saved = json!({
            "request": saved_request,
            "data": page.ads,
            // A paging cursor, not a token (refused just below); `null` on the last answer.
            "next_after": page.next_cursor,
        });
        let text = serde_json::to_string_pretty(&saved)?;
        api::refuse_tokens(&text)?;
        let path = self.part.join(answer_file_name(request_number, answer_number));
        safe_fs::write_atomic(self.root, &path, text.as_bytes())?;
        self.ads_saved += page.ads.len();
        Ok(())
    }
}

/// Answer `answer_index` (from 0), asked with `asked_cursor`, says there's more from `next_cursor`.
/// Meta sending back the same cursor is a loop; past [`MOST_RESPONSES_PER_REQUEST`] answers, the run
/// stops too (and a rerun stops again, rather than taking the request as finished).
fn check_not_looping(answer_index: usize, asked_cursor: Option<&str>, next_cursor: &str) -> Result<()> {
    ensure!(
        asked_cursor != Some(next_cursor),
        "answer {}: Meta sent back the cursor it was asked with: the cursor is looping",
        answer_index + 1
    );
    ensure!(
        answer_index + 1 < MOST_RESPONSES_PER_REQUEST,
        "stopped after {MOST_RESPONSES_PER_REQUEST} answers for one request: raise MOST_RESPONSES_PER_REQUEST \
         if this search really has more"
    );
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests;
