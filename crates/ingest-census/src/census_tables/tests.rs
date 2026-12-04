//! Tests of [`super`]: the census answers become rows, and the checks catch wrong totals.

use super::total_checks::MOST_ROUNDING_GAP;
use super::*;
use crate::census_api::Answers;
use crate::tests::{answer, example_answers};

#[test]
fn values_are_read_per_municipality_and_category() {
    let body = answer(
        "93",
        "1",
        &[("6795", &["100", "-"]), ("1", &["60", "-"]), ("2", &["40", "-"])],
    );
    let urban = series(&body, "93", Some(("1", "1"))).unwrap();
    assert_eq!(urban[&1_100_010], ("Cidade 0 - RO".to_owned(), "60".to_owned()));
    assert_eq!(count_value(&urban[&1_100_011].1).unwrap(), 0);
    assert!(
        series(&body, "93", None).is_err(),
        "three results where one was expected"
    );
    assert!(series(&body, "999", None).is_err());
}

#[test]
fn numbers_and_markers() {
    assert_eq!(count_value("16867").unwrap(), 16867);
    assert!(count_value("1.5").is_err() && count_value("X").is_err());
    assert_eq!(decimal_value("93.47").unwrap(), Some(93.47));
    assert_eq!(decimal_value("...").unwrap(), None);
    assert!(decimal_value("abc").is_err());
}

/// The example answers, in the order of the requests.
fn example() -> Answers {
    Answers {
        bodies: example_answers().into_iter().map(|(_, body)| body).collect(),
    }
}

#[test]
fn one_row_per_municipality_with_every_column() {
    let rows = municipalities(&example()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (
            rows[0].population,
            rows[0].people_15_or_older,
            rows[0].no_religion
        ),
        (100, 80, 5)
    );
    assert_eq!(rows[0].literacy_rate_percent, Some(93.47));
}

#[test]
fn totals_that_dont_add_up_stop_the_run() {
    let mut row = municipalities(&example()).unwrap().remove(0);
    row.urban_population += 1;
    assert!(check_urban_plus_rural_is_population(&row).is_err());
    row.urban_population -= 1;
    row.catholic += MOST_ROUNDING_GAP + 1;
    assert!(check_religions_add_up_to_people_15_or_older(&row).is_err());
}

#[test]
fn an_answer_with_extra_municipalities_stops_the_run() {
    let mut answers = example();
    answers.bodies[2] = answer("2513", "2", &[("6794", &["93.47", "90.1"])]);
    let error = municipalities(&answers).unwrap_err();
    assert!(error.to_string().contains("literacy"), "{error}");
}

#[test]
fn names_and_missing_values() {
    assert!(split_name_and_state(1, "Sem estado").is_err());
    let empty = Series::new();
    assert!(count_of(&empty, 1, "catholic").is_err());
    assert!(decimal_of(&empty, 1, "literacy").is_err());
}
