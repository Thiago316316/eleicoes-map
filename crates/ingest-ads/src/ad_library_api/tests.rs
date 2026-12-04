//! Tests of [`super`]: the fetch loop on answers given by the tests (never Meta), and when a
//! request's answers stop the run.

use super::*;
use std::path::PathBuf;

#[test]
fn a_repeated_cursor_or_too_many_answers_stop_the_run() {
    assert!(check_not_looping(934, Some("QVFI"), "QVFJ").is_ok());
    assert!(check_not_looping(1_000, Some("QVFI"), "QVFJ").is_ok());
    assert!(check_not_looping(5, Some("QVFI"), "QVFI").is_err());
    assert!(check_not_looping(MOST_RESPONSES_PER_REQUEST - 1, None, "QVFI").is_err());
}

/// A way of asking that hands out `answers` in order, then fails like a dropped connection.
pub(crate) fn answers_in_order(answers: Vec<Value>) -> impl FnMut(&str) -> Result<ApiResponse> {
    let mut answers = answers.into_iter();
    move |url: &str| {
        assert!(!url.contains("access_token"), "{url}");
        let body = answers
            .next()
            .ok_or_else(|| anyhow::anyhow!("connection dropped"))?;
        let usage = vec![("x-app-usage", r#"{"call_count":1}"#.to_owned())];
        Ok(ApiResponse {
            status: 200,
            body,
            usage,
        })
    }
}

/// An answer with `ads` copies of an ad (ids 1, 2...) and, if `next` is given, a next page as
/// Meta sends it: with the token in `paging.next`.
pub(crate) fn page(first_id: u64, ads: u64, next: Option<&str>) -> Value {
    let data: Vec<Value> = (first_id..first_id + ads)
        .map(|ad_id| json!({"id": ad_id.to_string()}))
        .collect();
    match next {
        Some(cursor) => json!({"data": data, "paging": {
            "cursors": {"after": cursor},
            "next": format!("https://graph.facebook.com/ads_archive?access_token=SECRET&after={cursor}")
        }}),
        None => json!({"data": data}),
    }
}

pub(crate) const NO_WAITS: Waits = Waits {
    between_calls: Duration::ZERO,
    on_rate_limit: Duration::ZERO,
};

fn rate_limit() -> Value {
    json!({"error": {"code": 4, "error_subcode": 0, "message": "(#4) Application request limit reached"}})
}

fn name_search(candidate_id: u64, ballot_name: &str) -> AdSearch {
    AdSearch::CandidateName {
        candidate_id,
        ballot_name: ballot_name.to_owned(),
    }
}

fn temporary_root() -> (tempfile::TempDir, PathBuf) {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    (temporary_folder, root)
}

#[test]
fn pages_are_followed_and_saved_without_paging_after_a_rate_limit() {
    let (_temporary_folder, root) = temporary_root();
    let mut ask = answers_in_order(vec![rate_limit(), page(1, 2, Some("QVFI")), page(3, 1, None)]);
    let searches = page_searches(&[111, 222]);
    let saved = fetch_sample_with(&root, &PRESIDENT_ROUND_2, &searches, &mut ask, NO_WAITS).unwrap();
    assert_eq!(saved, 3);
    let folder = root.join("raw/meta/ads").join(PRESIDENT_ROUND_2.name);
    let second = std::fs::read_to_string(folder.join(answer_file_name(1, 2))).unwrap();
    assert!(second.contains(r#""after": "QVFI""#), "{second}");
    let first = std::fs::read_to_string(folder.join(answer_file_name(1, 1))).unwrap();
    assert!(!first.contains("paging") && !first.contains("SECRET"), "{first}");
}

#[test]
fn a_stopped_fetch_continues_where_it_stopped() {
    let (_temporary_folder, root) = temporary_root();
    let searches = [name_search(1, "ANA"), name_search(2, "BIA")];
    let mut first_run = answers_in_order(vec![page(1, 2, None), page(3, 2, Some("QVFI"))]);
    let error =
        fetch_sample_with(&root, &PRESIDENT_ROUND_2, &searches, &mut first_run, NO_WAITS).unwrap_err();
    assert!(error.to_string().contains("connection dropped"), "{error}");
    // Request 1 is finished; request 2 continues after its first answer.
    let mut second_run = answers_in_order(vec![page(5, 1, None)]);
    let saved = fetch_sample_with(&root, &PRESIDENT_ROUND_2, &searches, &mut second_run, NO_WAITS).unwrap();
    assert_eq!(saved, 5);
}

#[test]
fn too_many_rate_limits_stop_the_run() {
    let (_temporary_folder, root) = temporary_root();
    let rate_limits = vec![rate_limit(); MOST_RATE_LIMIT_WAITS as usize + 1];
    let mut ask = answers_in_order(rate_limits);
    let searches = [name_search(1, "ANA")];
    let error = fetch_sample_with(&root, &PRESIDENT_ROUND_2, &searches, &mut ask, NO_WAITS).unwrap_err();
    assert!(error.to_string().contains("still rate-limited"), "{error}");
}

#[test]
fn a_finished_sample_is_refused_before_the_token_is_read() {
    let (_temporary_folder, root) = temporary_root();
    let folder = root.join("raw/meta/ads").join(PRESIDENT_ROUND_2.name);
    safe_fs::create_dir_all(&root, &folder).unwrap();
    let error = fetch_sample(&root, &PRESIDENT_ROUND_2, &[], false).unwrap_err();
    assert!(error.to_string().contains("refresh"), "{error}");
}
