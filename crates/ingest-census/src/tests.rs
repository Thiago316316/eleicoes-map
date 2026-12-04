//! Tests of `main.rs`: the census table written from saved answers (nothing asked online), and
//! the example answers the other tests use.
#![allow(clippy::disallowed_methods)] // tests build fixtures in temporary folders

use std::fs;

use serde_json::{Value, json};
use tables::ibge::CensusMunicipality;

use super::*;
use crate::census_api::{HOUSEHOLD_SITUATION, INCOME, LITERACY, RELIGION, REQUESTS};

/// An answer with one variable: one result per category of `classification`, each with one
/// value per municipality (`Cidade 0 - RO` is `1100010`, `Cidade 1 - RO` is `1100011`...).
pub(crate) fn answer(variable: &str, classification: &str, categories: &[(&str, &[&str])]) -> Value {
    let results: Vec<Value> = categories
        .iter()
        .map(|(category, values)| {
            json!({
                "classificacoes": [{"id": classification, "categoria": {*category: "x"}}],
                "series": values.iter().enumerate().map(|(index, value)| json!({
                    "localidade": {"id": format!("110001{index}"), "nome": format!("Cidade {index} - RO")},
                    "serie": {"2022": value}
                })).collect::<Vec<_>>()
            })
        })
        .collect();
    json!([{"id": variable, "resultados": results}])
}

/// The religion answer of one municipality: 80 people aged 15+, and the groups adding up to it.
fn religion_answer() -> Value {
    let groups: [(&str, &[&str]); 10] = [
        ("95278", &["80"]),
        ("95263", &["50"]),
        ("95277", &["20"]),
        ("2826", &["-"]),
        ("2827", &["-"]),
        ("95274", &["-"]),
        ("95275", &["5"]),
        ("2836", &["5"]),
        ("12890", &["-"]),
        ("2837", &["-"]),
    ];
    answer("950", "133", &groups)
}

/// The four answers for one municipality, `Cidade 0 - RO`, by request name.
pub(crate) fn example_answers() -> Vec<(&'static str, Value)> {
    let household_situation = answer("93", "1", &[("6795", &["100"]), ("1", &["60"]), ("2", &["40"])]);
    let literacy = answer("2513", "2", &[("6794", &["93.47"])]);
    let mut income = answer("13431", "2", &[("6794", &["1500.5"])]);
    let median = answer("13534", "2", &[("6794", &["..."])]);
    income
        .as_array_mut()
        .unwrap()
        .extend(median.as_array().unwrap().iter().cloned());
    vec![
        (RELIGION.name, religion_answer()),
        (HOUSEHOLD_SITUATION.name, household_situation),
        (LITERACY.name, literacy),
        (INCOME.name, income),
    ]
}

#[test]
fn the_table_is_written_from_the_saved_answers() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let folder = root.join("raw/ibge/census_2022");
    fs::create_dir_all(&folder).unwrap();
    for (name, body) in example_answers() {
        fs::write(folder.join(format!("{name}.json")), body.to_string()).unwrap();
    }
    assert_eq!(REQUESTS.len(), 4);
    assert_eq!(ingest_census(&root).unwrap(), 1);
    let rows: Vec<CensusMunicipality> = tables::read_all(&root, CENSUS_YEAR).unwrap();
    assert_eq!(
        (
            rows[0].municipality_name.as_str(),
            rows[0].state_abbreviation.as_str()
        ),
        ("Cidade 0", "RO")
    );
    assert_eq!((rows[0].urban_population, rows[0].catholic), (60, 50));
    assert_eq!(rows[0].household_income_per_person_median, None);
}

#[test]
fn a_saved_answer_that_is_not_json_stops_the_run() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let folder = root.join("raw/ibge/census_2022");
    fs::create_dir_all(&folder).unwrap();
    for (name, _) in example_answers() {
        fs::write(folder.join(format!("{name}.json")), "<html>").unwrap();
    }
    assert!(ingest_census(&root).is_err());
}
