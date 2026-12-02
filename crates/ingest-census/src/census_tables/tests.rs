//! Tests of [`super`]: the census answers become rows, and the checks catch wrong totals.

use super::*;
use serde_json::json;

fn answer(variable: &str, classification: &str, categories: &[(&str, &[&str])]) -> Value {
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
