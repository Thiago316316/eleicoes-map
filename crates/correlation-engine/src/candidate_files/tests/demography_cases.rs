//! Tests of the demography card on a race of 30 municipalities, just at the minimum.
//!
//! # What this file does, function by function
//!
//! 1. [`thirty_municipalities`]: the race's profiles, and the votes in it.

use super::*;
use crate::candidate_files::municipality_profiles::VARIABLES;

/// 30 municipalities of SP (codes 1 to 30), 100 voters each, the catholic share rising with the code
/// and the evangelical share the same everywhere; the candidate gets `code` of 100 votes from code 11
/// on, none in the first 10.
fn thirty_municipalities() -> (HashMap<u32, MunicipalityProfile>, VoteTotals) {
    let mut profiles = HashMap::new();
    let mut vote_totals = VoteTotals::default();
    for code in 1..=30_u32 {
        let mut variables = [None; VARIABLES.len()];
        (variables[0], variables[1]) = (Some(f64::from(code) / 30.0), Some(0.5));
        let state_abbreviation = "SP".to_owned();
        let major_region = "Sudeste".to_owned();
        let profile = MunicipalityProfile {
            ibge_municipality_code: code,
            municipality_name: format!("Município {code}"),
            state_abbreviation,
            major_region,
            voters: 100,
            variables,
        };
        profiles.insert(code, profile);
        let candidate_votes = if code > 10 { code } else { 0 };
        vote_totals.add(&vote(1, ("SP", code), LULA, candidate_votes), Some(code));
        vote_totals.add(&vote(1, ("SP", code), FLAVIO, 100 - candidate_votes), Some(code));
    }
    (profiles, vote_totals)
}

#[test]
fn demography_says_where_the_votes_came_from() {
    let (profiles, vote_totals) = thirty_municipalities();
    let found =
        demography::demography(&[candidate_row(LULA, (1, 1), Some(4))], &vote_totals, &profiles).unwrap();
    assert_eq!(
        found.votes_by_major_region,
        BTreeMap::from([("Sudeste".to_owned(), 410)])
    );
    assert_eq!(found.top_municipalities.len(), 10);
    let first = &found.top_municipalities[0];
    assert_eq!(
        (first.ibge_municipality_code, first.votes, first.share),
        (30, 30, 0.3)
    );
    let place = (
        first.municipality_name.as_deref(),
        first.state_abbreviation.as_deref(),
    );
    assert_eq!(place, (Some("Município 30"), Some("SP")));
    // Only the catholic share varies and is known everywhere.
    assert_eq!(found.census_relations.len(), 1);
    let relation = &found.census_relations[0];
    assert_eq!(
        (relation.variable, relation.municipalities),
        ("catholic_share", 30)
    );
    assert!(
        relation.correlation > 0.5 && relation.correlation <= 1.0,
        "{}",
        relation.correlation
    );
}

#[test]
fn small_races_vices_and_candidates_without_votes_get_less() {
    let (mut profiles, vote_totals) = thirty_municipalities();
    profiles.remove(&30);
    let found =
        demography::demography(&[candidate_row(LULA, (1, 1), Some(4))], &vote_totals, &profiles).unwrap();
    assert!(found.census_relations.is_empty());
    let vice = candidate_row(LULA, (2, 1), None);
    assert!(demography::demography(&[vice], &vote_totals, &profiles).is_none());
    assert!(demography::demography(&[candidate_row(VICE, (1, 1), None)], &vote_totals, &profiles).is_none());
}
