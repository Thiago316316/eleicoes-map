//! One `ads_archive` call: the request URL we build, and what we take from the answer.
//!
//! # What this file does, function by function
//!
//! 1. [`ads_archive_url`]: the request URL for one search (pages or a name), the sample's dates,
//!    and a cursor.
//! 2. [`read_answer`]: one answer → its ads and the next cursor, or an error that stops the run.
//!    - [`hint_for_error`]: what to do about the error.
//! 3. [`print_answer_line`]: the answer's ads and API usage, in the terminal.

use anyhow::{Context, Result, bail};
use files::api::{self, GraphError};
use serde_json::Value;

use super::{AdSearch, GRAPH_HOST, Sample};

/// What we ask for each ad. Not `ad_snapshot_url` (it contains our token). The texts since
/// step 11b (kept in `data/`; the site shows them cut, with `@mentions` removed: step 13).
pub(super) const FIELDS: &[&str] = &[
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

const GRAPH_API_VERSION: &str = "v27.0";
/// Ads per answer. Meta answers "reduce the amount of data" (code 1) when a page of
/// answers is too heavy; the demographic fields are big, so stay modest.
const ADS_PER_RESPONSE: u32 = 50;

/// One answer, once checked: its ads, and the cursor of the next answer, if any.
#[derive(Debug, PartialEq)]
pub(super) struct AnswerPage {
    pub(super) ads: Vec<Value>,
    pub(super) next_cursor: Option<String>,
}

/// The request URL. Every value is percent-encoded, including the cursor that came
/// back from the API. There is no token in it: that goes in the header.
pub(super) fn ads_archive_url(search: &AdSearch, sample: &Sample, after: Option<&str>) -> String {
    let mut parameters: Vec<(&str, String)> = vec![
        ("ad_reached_countries", "['BR']".to_owned()),
        ("ad_type", "POLITICAL_AND_ISSUE_ADS".to_owned()),
        ("ad_active_status", "ALL".to_owned()),
    ];
    parameters.extend(search.search_parameters());
    parameters.extend([
        ("ad_delivery_date_min", sample.delivery_date_min.to_owned()),
        ("ad_delivery_date_max", sample.delivery_date_max.to_owned()),
        ("fields", FIELDS.join(",")),
        ("limit", ADS_PER_RESPONSE.to_string()),
    ]);
    if let Some(cursor) = after {
        parameters.push(("after", cursor.to_owned()));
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
pub(super) fn read_answer(status: u16, body: &Value) -> Result<AnswerPage> {
    if let Some(error) = GraphError::in_answer(body) {
        bail!(
            "Ad Library API (HTTP {status}): {error}\n  hint: {}",
            hint_for_error(&error)
        );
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

/// What to do about an error that stops the run.
fn hint_for_error(error: &GraphError) -> &'static str {
    match error.code {
        190 => "the token expired or is invalid: make a new one in the Graph API Explorer",
        1 => "Meta asked for less data per answer: lower ADS_PER_RESPONSE",
        10 if error.subcode == 2_332_002 => "identity confirmation at facebook.com/ads/library/api",
        _ => "see Meta's error code list",
    }
}

/// `request 1 answer 3: 50 ads   <usage headers>`.
pub(super) fn print_answer_line(
    request_number: usize,
    answer_number: usize,
    ads: usize,
    usage: &[(&str, String)],
) {
    let usage: Vec<String> = usage
        .iter()
        .map(|(name, value)| format!("{name} {value}"))
        .collect();
    println!(
        "  request {request_number} answer {answer_number}: {ads} ads   {}",
        usage.join("  ")
    );
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::PRESIDENT_ROUND_2;
    use super::*;

    #[test]
    fn the_url_has_the_pages_and_dates_but_no_token() {
        let url = ads_archive_url(
            &AdSearch::Pages(vec![267_949_976_607_343, 1_176_267_865_563_271]),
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
    fn a_name_search_asks_for_the_exact_phrase() {
        let search = AdSearch::CandidateName {
            candidate_id: 1,
            ballot_name: "FLAVIO BOLSONARO".to_owned(),
        };
        let url = ads_archive_url(&search, &PRESIDENT_ROUND_2, None);
        assert!(url.contains("&search_terms=FLAVIO%20BOLSONARO&search_type=KEYWORD_EXACT_PHRASE&"));
        assert!(!url.contains("search_page_ids"));
    }

    #[test]
    fn a_cursor_from_the_api_is_encoded() {
        let url = ads_archive_url(
            &AdSearch::Pages(vec![1]),
            &PRESIDENT_ROUND_2,
            Some("QVFI&access_token=x"),
        );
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
    fn api_errors_stop_the_run_with_a_hint() {
        let body = json!({"error": {"message": "Invalid OAuth access token", "type": "OAuthException", "code": 190}});
        let error = read_answer(400, &body).unwrap_err().to_string();
        assert!(error.contains("code 190") && error.contains("expired"), "{error}");
        assert!(read_answer(200, &json!({"something": 1})).is_err());
    }
}
