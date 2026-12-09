//! Tests of `main.rs`: the fetch arguments, and a whole fetch on answers given by the tests (never
//! Meta), then the tables written from what it saved.
#![allow(clippy::disallowed_methods)] // tests build fixtures in temporary folders

use std::time::Duration;

use files::api::ApiResponse;
use serde_json::{Value, json};
use tables::instagram::InstagramAccountOutcome;
use tables::tse::{Candidate, UsernameSource};

use super::*;
use business_discovery::{MOST_RATE_LIMIT_WAITS, PRESIDENT_ROUND_2, Waits};

#[test]
fn fetch_arguments_pick_the_sample_refresh_and_usernames() {
    let default = read_fetch_arguments(&[]).unwrap();
    assert_eq!(
        (default.sample.name, default.refresh, default.again.len()),
        ("president_2026_round_2", false, 0)
    );
    let governors =
        read_fetch_arguments(&["--sample", "governor_2026_round_2", "--again", "AllysonOficial"]).unwrap();
    assert_eq!(
        (governors.sample.office_code, governors.sample.round_number),
        (3, 2)
    );
    assert_eq!(governors.again, ["allysonoficial"]);
    let senators = read_fetch_arguments(&[
        "--sample",
        "senator_2026_round_1_elected_and_runners_up",
        "--refresh",
    ])
    .unwrap();
    assert_eq!((senators.sample.office_code, senators.refresh), (5, true));
    assert!(read_fetch_arguments(&["--sample", "senator_2026_round_1"]).is_err());
    assert!(read_fetch_arguments(&["--again"]).is_err());
}

/// A presidential candidate of round 2 (the president's sample).
fn candidate(candidate_id: u64) -> Candidate {
    Candidate {
        election_year: ELECTION_YEAR,
        round_number: 2,
        election_code: 6257,
        state_abbreviation: "BR".into(),
        electoral_unit_abbreviation: "BR".into(),
        electoral_unit_name: "BRASIL".into(),
        office_code: 1,
        office_name: "PRESIDENTE".into(),
        candidate_id,
        ballot_number: 13,
        candidate_name: String::new(),
        ballot_name: String::new(),
        social_name: None,
        party_number: 13,
        party_abbreviation: "PT".into(),
        party_name: "PARTIDO".into(),
        federation_number: None,
        federation_abbreviation: None,
        gender: String::new(),
        education_level: String::new(),
        occupation: String::new(),
        round_result_code: None,
        round_result: None,
        elected: false,
    }
}

/// A username candidate `candidate_id` declared.
fn declared(candidate_id: u64, username: &str) -> InstagramUsername {
    InstagramUsername {
        candidate_id,
        state_abbreviation: "BR".into(),
        username: username.into(),
        source: UsernameSource::Link,
        declared_link_order: 1,
    }
}

/// Two candidates: one with an account and a username Instagram can't have, one with an account
/// Business Discovery can't see.
fn example_data_folder() -> (tempfile::TempDir, PathBuf) {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    write_table(&root, &[candidate(10), candidate(20)]).unwrap();
    let usernames = [
        declared(10, "anasilva"),
        declared(10, "not-valid"),
        declared(20, "bia.souza"),
    ];
    write_table(&root, &usernames).unwrap();
    (temporary_folder, root)
}

/// A page of `posts` posts (ids from `first_post`) and, if given, the next cursor.
fn page(first_post: u64, posts: u64, cursor: Option<&str>) -> Value {
    let data: Vec<Value> = (first_post..first_post + posts)
        .map(|post_id| json!({"id": post_id.to_string(), "timestamp": "2026-11-24T18:55:36+0000", "media_type": "IMAGE"}))
        .collect();
    let mut media = json!({"data": data});
    if let Some(cursor) = cursor {
        media["paging"] = json!({"cursors": {"after": cursor}});
    }
    json!({"id": "1", "business_discovery": {"id": "2", "username": "anasilva", "followers_count": 900, "media": media}})
}

/// A rate limit, then Ana's two pages, then "not visible" for Bia (in username order).
fn answers() -> Vec<Value> {
    vec![
        json!({"error": {"message": "(#4) Application request limit reached", "code": 4}}),
        page(1, 2, Some("QVFI")),
        page(3, 1, None),
        json!({"error": {"message": "Invalid user id", "code": 100, "error_subcode": 2207013}}),
    ]
}

/// Runs `fetch-sample` with these arguments on `answers`, with no waits.
fn fetch_with_answers(root: &Path, again: &[&str], answers: Vec<Value>) -> Result<()> {
    let mut answers = answers.into_iter();
    let mut ask = |url: &str| -> Result<ApiResponse> {
        assert!(!url.contains("access_token"), "{url}");
        let body = answers
            .next()
            .ok_or_else(|| anyhow::anyhow!("connection dropped"))?;
        Ok(ApiResponse {
            status: 200,
            body,
            usage: Vec::new(),
        })
    };
    let waits = Waits {
        between_calls: Duration::ZERO,
        on_rate_limit: Duration::ZERO,
    };
    let mut asker = DiscoveryAsker {
        account_id: "1".into(),
        ask: &mut ask,
        waits,
    };
    let again = again.iter().map(|username| (*username).to_owned()).collect();
    let arguments = FetchArguments {
        sample: &PRESIDENT_ROUND_2,
        refresh: false,
        again,
    };
    fetch_sample_with(root, &arguments, &mut asker)
}

#[test]
fn a_fetched_sample_becomes_the_account_and_post_tables() {
    let (_temporary_folder, root) = example_data_folder();
    fetch_with_answers(&root, &[], answers()).unwrap();
    write_tables(&root).unwrap();
    let accounts: Vec<InstagramAccount> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    let outcome_of = |username: &str| {
        let account = accounts
            .iter()
            .find(|account| account.username == username)
            .unwrap();
        (account.outcome, account.posts_fetched)
    };
    assert_eq!(outcome_of("anasilva"), (InstagramAccountOutcome::Fetched, 3));
    assert_eq!(outcome_of("bia.souza").0, InstagramAccountOutcome::NotVisible);
    let posts: Vec<InstagramPost> = tables::read_all(&root, ELECTION_YEAR).unwrap();
    assert_eq!(posts.len(), 3);
}

#[test]
fn only_the_accounts_asked_again_are_asked() {
    let (_temporary_folder, root) = example_data_folder();
    fetch_with_answers(&root, &[], answers()).unwrap();
    // One answer: Ana's account again. Bia's would need a second one.
    fetch_with_answers(&root, &["anasilva"], vec![page(1, 1, None)]).unwrap();
    let error = fetch_with_answers(&root, &["nobody"], Vec::new()).unwrap_err();
    assert!(error.to_string().contains("not a username declared"), "{error}");
}

#[test]
fn a_stopped_fetch_keeps_what_it_saved_and_nothing_is_written_before_a_fetch() {
    let (_temporary_folder, root) = example_data_folder();
    write_tables(&root).unwrap();
    let error = fetch_with_answers(&root, &[], answers()[..2].to_vec()).unwrap_err();
    assert!(error.to_string().contains("connection dropped"), "{error}");
    fetch_with_answers(&root, &[], answers()[2..].to_vec()).unwrap();
}

/// `count` rate-limit answers in a row.
fn rate_limits(count: u32) -> Vec<Value> {
    (0..count)
        .map(|_| json!({"error": {"message": "(#4) Application request limit reached", "code": 4}}))
        .collect()
}

#[test]
fn each_rate_limit_block_gets_all_its_waits() {
    let (_temporary_folder, root) = example_data_folder();
    // Two long blocks inside Ana's account, a page between them: the count starts again.
    let mut answers = rate_limits(MOST_RATE_LIMIT_WAITS);
    answers.push(page(1, 2, Some("QVFI")));
    answers.extend(rate_limits(MOST_RATE_LIMIT_WAITS));
    answers.push(page(3, 1, None));
    answers.push(json!({"error": {"message": "Invalid user id", "code": 100, "error_subcode": 2207013}}));
    fetch_with_answers(&root, &[], answers).unwrap();
}

#[test]
fn a_block_longer_than_every_wait_stops_the_run() {
    let (_temporary_folder, root) = example_data_folder();
    let error = fetch_with_answers(&root, &[], rate_limits(MOST_RATE_LIMIT_WAITS + 1)).unwrap_err();
    assert!(error.to_string().contains("still rate-limited"), "{error}");
}
