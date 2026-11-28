//! Step 9b: fetch the ads of known pages from Meta's Ad Library API (`ads_archive`) and
//! keep the raw answers under `data/raw/meta/ads/<sample>/`.
//!
//! The pages come from the Report links (step 9d), so we ask by **page id**
//! (`search_page_ids`, up to 10 per request) and campaign dates, never by search terms
//! (those match ad text). Tables come later (9c), from these saved files.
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

use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use files::api::{self, AccessToken, GraphError};
use files::safe_fs;
use serde_json::{Value, json};

/// The only host this module calls (#1, #2).
const GRAPH_HOST: &str = "graph.facebook.com";
const GRAPH_API_VERSION: &str = "v27.0";
pub const TOKEN_VARIABLE: &str = "META_ACCESS_TOKEN";

/// `search_page_ids` takes at most 10 pages per request.
const PAGES_PER_REQUEST: usize = 10;
/// Ads per answer. Meta answers "reduce the amount of data" (code 1) when a page of
/// answers is too heavy; the demographic fields are big, so stay modest.
const ADS_PER_RESPONSE: u32 = 50;
/// A safety stop, so a cursor that never ends can't loop forever.
const MOST_RESPONSES_PER_REQUEST: usize = 1000;
/// Time between calls, to stay far from the rate limit.
const PAUSE_BETWEEN_CALLS: Duration = Duration::from_secs(2);
/// On a rate-limit error, wait this long and ask again, up to [`MOST_RATE_LIMIT_WAITS`] times in a run.
const RATE_LIMIT_WAIT: Duration = Duration::from_secs(15 * 60);
const MOST_RATE_LIMIT_WAITS: u32 = 8;

/// What we ask for each ad. Not `ad_snapshot_url` (it contains our token). The texts since
/// step 11b (kept in `data/`; the site shows them cut, with `@mentions` removed: step 13).
const FIELDS: &[&str] = &[
    "id",
    "page_id",
    "page_name",
    "bylines",
    "ad_creation_time",
    "ad_delivery_start_time",
    "ad_delivery_stop_time",
    "currency",
    "spend",
    "impressions",
    "estimated_audience_size",
    "publisher_platforms",
    "languages",
    "delivery_by_region",
    "demographic_distribution",
    "ad_creative_bodies",
    "ad_creative_link_titles",
    "ad_creative_link_descriptions",
    "ad_creative_link_captions",
];

/// One race to fetch: its folder name and the dates the ads must have run in.
pub struct Sample {
    /// Folder under `data/raw/meta/ads/`.
    pub name: &'static str,
    /// Ads delivered on or after this day...
    pub delivery_date_min: &'static str,
    /// ...and on or before this one.
    pub delivery_date_max: &'static str,
}

/// The first sample race: president, 2nd round. From the start of the year, so the months
/// before the campaign (2026-08-16) can be compared with it, to a month after the 2nd round
/// (2026-10-25), to catch thank-you and post-election ads.
pub const PRESIDENT_ROUND_2: Sample = Sample {
    name: "president_2026_round_2",
    delivery_date_min: "2026-01-01",
    delivery_date_max: "2026-11-25",
};

/// One answer, once checked: its ads, and the cursor of the next answer, if any.
#[derive(Debug, PartialEq)]
struct AnswerPage {
    ads: Vec<Value>,
    next_cursor: Option<String>,
}

/// Fetches every ad of `page_ids` in the sample's dates and saves the answers.
/// The sample's folder is replaced only when every answer has been saved.
/// Returns the number of ads saved (with those an earlier, stopped run saved).
pub fn fetch_sample(root: &Path, sample: &Sample, page_ids: &[u64]) -> Result<usize> {
    let token = AccessToken::from_environment(TOKEN_VARIABLE)?;
    let folder = root.join("raw/meta/ads").join(sample.name);
    // Written to `<sample>.part/` and swapped in at the end: a failed run (wrong or
    // expired token, rate limit) keeps the previous fetch, and its own answers for the next run.
    let (part, continued) = safe_fs::continue_folder_replacement(root, &folder)?;
    if continued {
        println!(
            "continuing the unfinished fetch in {} (delete it to start over)",
            part.display()
        );
    }

    let mut ads_saved = 0;
    let mut rate_limit_waits = 0;
    for (request_index, request_pages) in page_ids.chunks(PAGES_PER_REQUEST).enumerate() {
        let request = json!({
            "search_page_ids": request_pages,
            "ad_delivery_date_min": sample.delivery_date_min,
            "ad_delivery_date_max": sample.delivery_date_max,
            "fields": FIELDS,
        });
        let (first_answer, mut cursor) = match saved_progress(&part, request_index + 1, &request)? {
            SavedProgress::Finished { answers, ads } => {
                println!(
                    "  request {}: {answers} answers, {ads} ads saved by an earlier run",
                    request_index + 1
                );
                ads_saved += ads;
                continue;
            }
            SavedProgress::Unfinished { answers, ads, cursor } => {
                println!(
                    "  request {}: continuing after answer {answers} ({ads} ads saved by an earlier run)",
                    request_index + 1
                );
                ads_saved += ads;
                (answers, Some(cursor))
            }
            SavedProgress::Nothing => (0, None),
        };
        for answer_index in first_answer..MOST_RESPONSES_PER_REQUEST {
            if request_index + answer_index > 0 {
                thread::sleep(PAUSE_BETWEEN_CALLS);
            }
            let url = ads_archive_url(request_pages, sample, cursor.as_deref());
            // The same call again after a rate-limit wait; what was saved stays in the `.part` folder.
            let response = loop {
                let response = api::get_json(GRAPH_HOST, &url, &token)?;
                if let Some(error) = GraphError::in_answer(&response.body)
                    && error.is_rate_limit()
                {
                    rate_limit_waits += 1;
                    ensure!(
                        rate_limit_waits <= MOST_RATE_LIMIT_WAITS,
                        "Ad Library API: still rate-limited after {MOST_RATE_LIMIT_WAITS} waits: {error}\n  \
                         hint: run again later: it continues where it stopped (nothing was replaced)"
                    );
                    println!(
                        "  rate limit ({error}): waiting {} minutes ({rate_limit_waits} of {MOST_RATE_LIMIT_WAITS})",
                        RATE_LIMIT_WAIT.as_secs() / 60
                    );
                    thread::sleep(RATE_LIMIT_WAIT);
                    continue;
                }
                break response;
            };
            let page: AnswerPage = read_answer(response.status, &response.body)?;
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
            let path = part.join(answer_file_name(request_index + 1, answer_index + 1));
            safe_fs::write_atomic(root, &path, text.as_bytes())?;
            ads_saved += page.ads.len();
            let usage: Vec<String> = response
                .usage
                .iter()
                .map(|(name, value)| format!("{name} {value}"))
                .collect();
            println!(
                "  request {} answer {}: {} ads   {}",
                request_index + 1,
                answer_index + 1,
                page.ads.len(),
                usage.join("  ")
            );
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => break,
            }
            if answer_index + 1 == MOST_RESPONSES_PER_REQUEST {
                bail!(
                    "stopped after {MOST_RESPONSES_PER_REQUEST} answers for one request: is the cursor looping?"
                );
            }
        }
    }
    safe_fs::replace_folder(root, &part, &folder)?;
    println!("saved {ads_saved} ads in {}", folder.display());
    Ok(ads_saved)
}

fn answer_file_name(request_number: usize, answer_number: usize) -> String {
    format!("request_{request_number:02}_answer_{answer_number:03}.json")
}

/// What a stopped run left for one request in the `.part` folder.
#[derive(Debug, PartialEq)]
enum SavedProgress {
    Nothing,
    Finished {
        answers: usize,
        ads: usize,
    },
    /// `answers` saved, holding `ads`; the next one is asked from `cursor`.
    Unfinished {
        answers: usize,
        ads: usize,
        cursor: String,
    },
}

/// `request` is what this run asks (pages, dates, fields): a stopped run that asked something
/// else isn't mixed in.
fn saved_progress(part: &Path, request_number: usize, request: &Value) -> Result<SavedProgress> {
    let prefix = format!("request_{request_number:02}_answer_");
    let mut answers: Vec<PathBuf> = fs::read_dir(part)
        .with_context(|| format!("reading {}", part.display()))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    answers.retain(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(".json"))
    });
    answers.sort();
    let Some(last_path) = answers.last() else {
        return Ok(SavedProgress::Nothing);
    };
    let start_over = format!("delete {} to start over", part.display());
    ensure!(
        *last_path == part.join(answer_file_name(request_number, answers.len())),
        "request {request_number}: the answers are not numbered 1 to {}: {start_over}",
        answers.len()
    );
    let mut ads = 0;
    let mut last = Value::Null;
    for path in &answers {
        let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
        last = serde_json::from_reader(BufReader::new(file))
            .with_context(|| format!("{} is not JSON", path.display()))?;
        ads += last.get("data").and_then(Value::as_array).map_or(0, Vec::len);
    }
    let mut asked = last.get("request").cloned().unwrap_or(Value::Null);
    if let Some(asked) = asked.as_object_mut() {
        asked.remove("after");
    }
    ensure!(
        asked == *request,
        "request {request_number}: the unfinished fetch asked other pages, dates or fields: {start_over}"
    );
    Ok(match last.get("next_after") {
        Some(Value::Null) => SavedProgress::Finished {
            answers: answers.len(),
            ads,
        },
        Some(Value::String(cursor)) => SavedProgress::Unfinished {
            answers: answers.len(),
            ads,
            cursor: cursor.clone(),
        },
        _ => bail!(
            "{}: no `next_after` cursor to continue from: {start_over}",
            last_path.display()
        ),
    })
}

/// The request URL. Every value is percent-encoded, including the cursor that came
/// back from the API. There is no token in it: that goes in the header.
fn ads_archive_url(page_ids: &[u64], sample: &Sample, after: Option<&str>) -> String {
    let page_list = page_ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
    let ads_per_response = ADS_PER_RESPONSE.to_string();
    let fields = FIELDS.join(",");
    let page_list = format!("[{page_list}]");
    let mut parameters: Vec<(&str, &str)> = vec![
        ("ad_reached_countries", "['BR']"),
        ("ad_type", "POLITICAL_AND_ISSUE_ADS"),
        ("ad_active_status", "ALL"),
        ("search_page_ids", &page_list),
        ("ad_delivery_date_min", sample.delivery_date_min),
        ("ad_delivery_date_max", sample.delivery_date_max),
        ("fields", &fields),
        ("limit", &ads_per_response),
    ];
    if let Some(cursor) = after {
        parameters.push(("after", cursor));
    }
    let query = parameters
        .iter()
        .map(|(name, value)| format!("{name}={}", api::encode_query_value(value)))
        .collect::<Vec<_>>()
        .join("&");
    format!("https://{GRAPH_HOST}/{GRAPH_API_VERSION}/ads_archive?{query}")
}

/// Checks an answer and takes out the ads and the next cursor. The `paging` block
/// (whose `next` URL holds the token) is read for the cursor and then dropped.
fn read_answer(status: u16, body: &Value) -> Result<AnswerPage> {
    if let Some(error) = GraphError::in_answer(body) {
        let hint = match error.code {
            190 => "the token expired or is invalid: make a new one in the Graph API Explorer",
            1 => "Meta asked for less data per answer: lower ADS_PER_RESPONSE",
            10 if error.subcode == 2_332_002 => "identity confirmation at facebook.com/ads/library/api",
            _ => "see Meta's error code list",
        };
        bail!("Ad Library API (HTTP {status}): {error}\n  hint: {hint}");
    }
    let ads = body
        .get("data")
        .and_then(Value::as_array)
        .with_context(|| format!("HTTP {status}: the answer has no `data` list"))?
        .clone();
    // Only follow a cursor when Meta says there's a next page, and never an empty one.
    let next_cursor = body
        .pointer("/paging/next")
        .and(body.pointer("/paging/cursors/after"))
        .and_then(Value::as_str)
        .filter(|cursor| !cursor.is_empty() && !ads.is_empty())
        .map(str::to_owned);
    Ok(AnswerPage { ads, next_cursor })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_url_has_the_pages_and_dates_but_no_token() {
        let url = ads_archive_url(
            &[267_949_976_607_343, 1_176_267_865_563_271],
            &PRESIDENT_ROUND_2,
            None,
        );
        assert!(url.starts_with("https://graph.facebook.com/v27.0/ads_archive?"));
        assert!(url.contains("search_page_ids=%5B267949976607343%2C1176267865563271%5D"));
        assert!(url.contains("ad_delivery_date_min=2026-01-01&ad_delivery_date_max=2026-11-25"));
        assert!(url.contains("ad_reached_countries=%5B%27BR%27%5D"));
        assert!(!url.contains("access_token"));
        assert!(!url.contains("ad_snapshot_url"));
        assert!(!url.contains("after="));
    }

    #[test]
    fn a_cursor_from_the_api_is_encoded() {
        let url = ads_archive_url(&[1], &PRESIDENT_ROUND_2, Some("QVFI&access_token=x"));
        assert!(url.ends_with("&after=QVFI%26access_token%3Dx"));
    }

    #[test]
    fn the_paging_block_gives_the_cursor_and_is_dropped() {
        let body = json!({
            "data": [{"id": "1"}, {"id": "2"}],
            "paging": {
                "cursors": {"before": "B", "after": "QVFIUmx"},
                "next": "https://graph.facebook.com/v27.0/ads_archive?access_token=SECRET&after=QVFIUmx"
            }
        });
        let page = read_answer(200, &body).unwrap();
        assert_eq!(page.next_cursor.as_deref(), Some("QVFIUmx"));
        assert_eq!(page.ads.len(), 2);
        assert!(!serde_json::to_string(&page.ads).unwrap().contains("SECRET"));
    }

    #[test]
    fn the_last_page_has_no_cursor_to_follow() {
        // Meta still sends `cursors` on the last page, but no `next`.
        let body = json!({"data": [{"id": "1"}], "paging": {"cursors": {"after": "END"}}});
        assert_eq!(read_answer(200, &body).unwrap().next_cursor, None);
        let empty = json!({"data": [], "paging": {"cursors": {"after": "X"}, "next": "https://..."}});
        assert_eq!(read_answer(200, &empty).unwrap().next_cursor, None);
    }

    #[test]
    fn a_stopped_fetch_continues_from_the_saved_cursor() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let request = json!({"search_page_ids": [1, 2], "ad_delivery_date_min": "2026-01-01",
            "ad_delivery_date_max": "2026-11-25", "fields": FIELDS});
        let write = |number: usize, after: Value, next: Value| {
            let mut asked = request.clone();
            asked["after"] = after;
            let body = json!({"request": asked, "data": [{"id": "1"}, {"id": "2"}], "next_after": next});
            safe_fs::write_atomic(
                &root,
                &root.join(answer_file_name(1, number)),
                body.to_string().as_bytes(),
            )
            .unwrap();
        };
        assert_eq!(
            saved_progress(&root, 1, &request).unwrap(),
            SavedProgress::Nothing
        );
        write(1, Value::Null, json!("QVFI"));
        assert_eq!(
            saved_progress(&root, 1, &request).unwrap(),
            SavedProgress::Unfinished {
                answers: 1,
                ads: 2,
                cursor: "QVFI".to_owned()
            }
        );
        write(2, json!("QVFI"), Value::Null);
        assert_eq!(
            saved_progress(&root, 1, &request).unwrap(),
            SavedProgress::Finished { answers: 2, ads: 4 }
        );
        // Request 2 has nothing yet; other dates are not mixed in.
        assert_eq!(
            saved_progress(&root, 2, &request).unwrap(),
            SavedProgress::Nothing
        );
        let mut other_dates = request.clone();
        other_dates["ad_delivery_date_min"] = json!("2026-08-16");
        assert!(saved_progress(&root, 1, &other_dates).is_err());
    }

    #[test]
    fn api_errors_stop_the_run_with_a_hint() {
        let body = json!({"error": {"message": "Invalid OAuth access token", "type": "OAuthException", "code": 190}});
        let error = read_answer(400, &body).unwrap_err().to_string();
        assert!(error.contains("code 190") && error.contains("expired"), "{error}");
        assert!(read_answer(200, &json!({"something": 1})).is_err());
    }
}
