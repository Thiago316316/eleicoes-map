//! The saved answers → one [`CensusMunicipality`] per municipality.
//!
//! An answer is a list of variables; each has `resultados`, one per combination of categories, and
//! each of those a `series` per municipality: `{"localidade": {"id": "1100015", "nome": "Alta
//! Floresta D'Oeste - RO"}, "serie": {"2022": "16867"}}`. The IBGE writes `-` for zero, and `...`
//! or `X` where it gives no value. Every municipality must be in every answer, and the parts must
//! add up to their totals, or the run stops.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use tables::ibge::CensusMunicipality;

use crate::census_api::{Answers, HOUSEHOLD_SITUATION, INCOME, LITERACY, RELIGION};

/// Religion comes from a sample: each estimate is rounded on its own, so the religions may add up to
/// a few people more or less than the total (2022: at most 3, in 1 of 5,570 municipalities).
const MOST_ROUNDING_GAP: u64 = 5;

/// Municipality code → (its name as the IBGE writes it, the value as text).
type Series = BTreeMap<u32, (String, String)>;

pub fn municipalities(answers: &Answers) -> Result<Vec<CensusMunicipality>> {
    let situation = |category| {
        series(
            answers.answer_to(&HOUSEHOLD_SITUATION),
            "93",
            Some(("1", category)),
        )
    };
    let religion = |category| series(answers.answer_to(&RELIGION), "950", Some(("133", category)));
    let population = situation("6795")?;
    let urban = situation("1")?;
    let rural = situation("2")?;
    let religion_total = religion("95278")?;
    let catholic = religion("95263")?;
    let evangelical = religion("95277")?;
    let spiritist = religion("2826")?;
    let umbanda_candomble = religion("2827")?;
    let indigenous_traditions = religion("95274")?;
    let other_religions = religion("95275")?;
    let no_religion = religion("2836")?;
    let religion_unknown = religion("12890")?;
    let religion_undeclared = religion("2837")?;
    let literacy = series(answers.answer_to(&LITERACY), "2513", None)?;
    let income_mean = series(answers.answer_to(&INCOME), "13431", None)?;
    let income_median = series(answers.answer_to(&INCOME), "13534", None)?;

    let mut rows = Vec::with_capacity(population.len());
    for (code, (full_name, population_text)) in &population {
        let count = |series: &Series, what: &str| -> Result<u64> {
            let (_, text) = series
                .get(code)
                .with_context(|| format!("municipality {code} is missing from {what}"))?;
            count_value(text).with_context(|| format!("{what} of {code}"))
        };
        let rate = |series: &Series, what: &str| -> Result<Option<f64>> {
            let (_, text) = series
                .get(code)
                .with_context(|| format!("municipality {code} is missing from {what}"))?;
            decimal_value(text).with_context(|| format!("{what} of {code}"))
        };
        let (municipality_name, state_abbreviation) = full_name
            .rsplit_once(" - ")
            .with_context(|| format!("{code}: no ` - UF` in {full_name:?}"))?;
        let row = CensusMunicipality {
            ibge_municipality_code: *code,
            municipality_name: municipality_name.to_owned(),
            state_abbreviation: state_abbreviation.to_owned(),
            population: count_value(population_text)?,
            urban_population: count(&urban, "urban population")?,
            rural_population: count(&rural, "rural population")?,
            people_15_or_older: count(&religion_total, "people 15+")?,
            catholic: count(&catholic, "catholic")?,
            evangelical: count(&evangelical, "evangelical")?,
            spiritist: count(&spiritist, "spiritist")?,
            umbanda_candomble: count(&umbanda_candomble, "umbanda and candomblé")?,
            indigenous_traditions: count(&indigenous_traditions, "indigenous traditions")?,
            other_religions: count(&other_religions, "other religions")?,
            no_religion: count(&no_religion, "no religion")?,
            religion_unknown: count(&religion_unknown, "religion unknown")?,
            religion_undeclared: count(&religion_undeclared, "religion undeclared")?,
            literacy_rate_percent: rate(&literacy, "literacy rate")?,
            household_income_per_person_mean: rate(&income_mean, "mean income")?,
            household_income_per_person_median: rate(&income_median, "median income")?,
        };
        check_totals(&row)?;
        rows.push(row);
    }
    for (other, what) in [
        (&religion_total, "religion"),
        (&literacy, "literacy"),
        (&income_mean, "income"),
    ] {
        ensure!(
            other.len() == population.len(),
            "{what} has {} municipalities, population {}",
            other.len(),
            population.len()
        );
    }
    Ok(rows)
}

fn check_totals(row: &CensusMunicipality) -> Result<()> {
    ensure!(
        row.urban_population + row.rural_population == row.population,
        "{}: urban + rural != population",
        row.ibge_municipality_code
    );
    let religions = row.catholic
        + row.evangelical
        + row.spiritist
        + row.umbanda_candomble
        + row.indigenous_traditions
        + row.other_religions
        + row.no_religion
        + row.religion_unknown
        + row.religion_undeclared;
    ensure!(
        religions.abs_diff(row.people_15_or_older) <= MOST_ROUNDING_GAP,
        "{}: the religions add up to {religions}, the total is {} (more than rounding)",
        row.ibge_municipality_code,
        row.people_15_or_older
    );
    Ok(())
}

/// The series of `variable`, for one category of one classification (`None`: the answer must
/// have a single combination, all totals).
fn series(body: &Value, variable: &str, category: Option<(&str, &str)>) -> Result<Series> {
    let variable_body = body
        .as_array()
        .and_then(|variables| {
            variables
                .iter()
                .find(|candidate| candidate.get("id").and_then(Value::as_str) == Some(variable))
        })
        .with_context(|| format!("variable {variable} is not in the answer"))?;
    let results = variable_body
        .get("resultados")
        .and_then(Value::as_array)
        .context("no `resultados`")?;
    let matching: Vec<&Value> = results
        .iter()
        .filter(|result| match category {
            None => true,
            Some((classification, wanted)) => result
                .get("classificacoes")
                .and_then(Value::as_array)
                .is_some_and(|classifications| {
                    classifications.iter().any(|candidate| {
                        candidate.get("id").and_then(Value::as_str) == Some(classification)
                            && candidate.pointer(&format!("/categoria/{wanted}")).is_some()
                    })
                }),
        })
        .collect();
    let [result] = matching.as_slice() else {
        bail!(
            "variable {variable}, category {category:?}: {} results, expected one",
            matching.len()
        );
    };
    let mut values = Series::new();
    for item in result
        .get("series")
        .and_then(Value::as_array)
        .context("no `series`")?
    {
        let code: u32 = item
            .pointer("/localidade/id")
            .and_then(Value::as_str)
            .context("a series has no municipality id")?
            .parse()
            .context("a municipality id is not a number")?;
        let name = item
            .pointer("/localidade/nome")
            .and_then(Value::as_str)
            .context("a series has no municipality name")?;
        let value = item
            .pointer("/serie/2022")
            .and_then(Value::as_str)
            .with_context(|| format!("{code}: no 2022 value"))?;
        ensure!(
            values.insert(code, (name.to_owned(), value.to_owned())).is_none(),
            "municipality {code} appears twice"
        );
    }
    Ok(values)
}

/// A count: digits, or `-` (zero).
fn count_value(text: &str) -> Result<u64> {
    if text == "-" {
        return Ok(0);
    }
    text.parse().with_context(|| format!("not a count: {text:?}"))
}

/// A rate or an amount (`93.47`): `-` is zero; `...`, `..` and `X` (no value given) are `None`.
fn decimal_value(text: &str) -> Result<Option<f64>> {
    match text {
        "-" => Ok(Some(0.0)),
        "..." | ".." | "X" => Ok(None),
        _ => Ok(Some(
            text.parse().with_context(|| format!("not a number: {text:?}"))?,
        )),
    }
}

#[cfg(test)]
mod tests {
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
}
