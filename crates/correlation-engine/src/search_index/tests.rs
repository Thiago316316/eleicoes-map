//! Tests of [`super`]: the index of the candidate files' example, and the names and keys.
//!
//! # What this file does, function by function
//!
//! No helpers: the example folder comes from `candidate_files::tests`.
#![allow(clippy::disallowed_methods)] // tests read the file they made in a temporary folder

use serde_json::{Value, json};

use super::*;
use crate::candidate_files::tests::{LULA, example_folder};

#[test]
fn every_candidate_once_from_their_last_round() {
    let temporary_folder = example_folder();
    let root = temporary_folder.path().canonicalize().unwrap();
    let results = candidate_files::read_election_results(&root, 2026).unwrap();
    assert_eq!(write_search_index(&root, &results).unwrap(), 3);
    let text = std::fs::read_to_string(root.join(SEARCH_FILE)).unwrap();
    let index: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(index["version"], 1);
    let lula = &index["candidates"][0];
    assert_eq!(
        (&lula["candidate_id"], &lula["result"], &lula["office"]),
        (&json!(LULA), &json!("elected"), &json!("president"))
    );
    assert_eq!(index["candidates"][2]["result"], Value::Null);
}

#[test]
fn the_name_is_the_social_one_and_the_key_is_folded() {
    let mut row = crate::tests::candidate(1, "DR. JOÃO");
    row.candidate_name = "JOÃO D'ÁVILA".into();
    assert_eq!(shown_name(&row), "JOÃO D'ÁVILA");
    row.social_name = Some("  ".into());
    assert_eq!(shown_name(&row), "JOÃO D'ÁVILA");
    row.social_name = Some("JOANA D'ÁVILA".into());
    assert_eq!(search_entry(&row).search_key, "dr joao joana d avila");
}
