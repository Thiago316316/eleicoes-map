//! Tests of [`super`]: the maps of the candidate files' example (Lula and Flávio, president, two rounds;
//! a vice, whose office has no map).
//!
//! # What this file does, function by function
//!
//! 1. [`written_map`]: a map file, read back.
#![allow(clippy::disallowed_methods)] // tests read the files they made in a temporary folder

use serde_json::{Value, json};

use super::*;
use crate::candidate_files::tests::{FLAVIO, LULA, example_folder};

/// The map `name` (`president_round_1`) written under `root`.
fn written_map(root: &Path, name: &str) -> Value {
    let text = std::fs::read_to_string(root.join(MAPS_FOLDER).join(format!("{name}.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn a_map_per_voted_office_and_round_with_the_elected_and_the_most_voted() {
    let temporary_folder = example_folder();
    let root = temporary_folder.path().canonicalize().unwrap();
    let results = candidate_files::read_election_results(&root, 2026).unwrap();
    assert_eq!(write_map_files(&root, &results).unwrap(), 2);
    // Round 1: nobody elected (a second round); abroad and the unknown municipality count in BR's votes.
    let expected_round_1 = json!({
        "version": 1, "office": "president", "round_number": 1,
        "states": { "BR": { "elected": [], "valid_votes": 215 } },
        "municipalities": {
            "3304557": { "most_voted": FLAVIO, "most_voted_votes": 70, "valid_votes": 100 },
            "3550308": { "most_voted": LULA, "most_voted_votes": 60, "valid_votes": 100 }
        }
    });
    assert_eq!(written_map(&root, "president_round_1"), expected_round_1);
    let round_2 = written_map(&root, "president_round_2");
    assert_eq!(
        round_2["states"],
        json!({ "BR": { "elected": [LULA], "valid_votes": 200 } })
    );
    assert_eq!(round_2["municipalities"]["3304557"]["most_voted"], json!(FLAVIO));
}

#[test]
fn more_votes_win_and_a_tie_goes_to_the_lower_id() {
    assert!(more_voted((10, 9), (5, 1)).is_lt());
    assert!(more_voted((5, 1), (5, 2)).is_lt());
    assert!(more_voted((5, 2), (5, 1)).is_gt());
}
