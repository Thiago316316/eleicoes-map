//! The saved answers → one [`CensusMunicipality`] per municipality.
//!
//! # What this file does, function by function
//!
//! 1. [`municipalities`]: the whole job, in three steps.
//!    1. [`CensusColumns::read_from`]: takes out of the answers each value the table needs, one
//!       [`Series`] (municipality → value) per column.
//!       - [`household_situation_series`], [`religion_series`]: one category of those answers.
//!       - [`series`]: one variable (and category) of any answer.
//!         - [`find_variable`]: the variable inside the answer.
//!         - [`find_the_only_result`]: the one result of that category.
//!           - [`result_has_category`]: whether a result is of that category.
//!         - [`read_series_values`]: its values, one per municipality.
//!           - [`read_municipality_value`]: code, name and value of one municipality.
//!    2. [`build_row`]: one municipality's row, from the columns.
//!       - [`split_name_and_state`]: `"Alta Floresta D'Oeste - RO"` → name and state.
//!       - [`count_of`], [`decimal_of`]: one municipality's value in a column, as a number.
//!         - [`count_value`], [`decimal_value`]: the IBGE's text → a number.
//!       - [`check_urban_plus_rural_is_population`]: the two parts add up exactly.
//!       - [`check_religions_add_up_to_people_15_or_older`]: the parts add up, give or take
//!         rounding.
//!         - [`sum_of_religions`]: every religion group added.
//!    3. [`check_every_answer_has_every_municipality`]: no answer has municipalities missing.
//!
//! # The answers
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

/// A category of one classification: `(classification id, category id)`, e.g. `("133", "95263")`
/// for Catholics.
type Category<'name> = (&'name str, &'name str);

/// Every value the table needs, one [`Series`] per column.
struct CensusColumns {
    population: Series,
    urban: Series,
    rural: Series,
    people_15_or_older: Series,
    catholic: Series,
    evangelical: Series,
    spiritist: Series,
    umbanda_candomble: Series,
    indigenous_traditions: Series,
    other_religions: Series,
    no_religion: Series,
    religion_unknown: Series,
    religion_undeclared: Series,
    literacy: Series,
    income_mean: Series,
    income_median: Series,
}

/// The answers → one row per municipality, every row checked.
pub fn municipalities(answers: &Answers) -> Result<Vec<CensusMunicipality>> {
    let columns = CensusColumns::read_from(answers)?;
    let rows = columns
        .population
        .iter()
        .map(|(code, (full_name, population_text))| build_row(&columns, *code, full_name, population_text))
        .collect::<Result<Vec<_>>>()?;
    check_every_answer_has_every_municipality(&columns)?;
    Ok(rows)
}

impl CensusColumns {
    /// Takes each column out of the answers. The ids are the IBGE's (table pages on SIDRA).
    fn read_from(answers: &Answers) -> Result<Self> {
        Ok(Self {
            population: household_situation_series(answers, "6795")?,
            urban: household_situation_series(answers, "1")?,
            rural: household_situation_series(answers, "2")?,
            people_15_or_older: religion_series(answers, "95278")?,
            catholic: religion_series(answers, "95263")?,
            evangelical: religion_series(answers, "95277")?,
            spiritist: religion_series(answers, "2826")?,
            umbanda_candomble: religion_series(answers, "2827")?,
            indigenous_traditions: religion_series(answers, "95274")?,
            other_religions: religion_series(answers, "95275")?,
            no_religion: religion_series(answers, "2836")?,
            religion_unknown: religion_series(answers, "12890")?,
            religion_undeclared: religion_series(answers, "2837")?,
            literacy: series(answers.answer_to(&LITERACY), "2513", None)?,
            income_mean: series(answers.answer_to(&INCOME), "13431", None)?,
            income_median: series(answers.answer_to(&INCOME), "13534", None)?,
        })
    }
}

/// Resident population (variable 93) of one household situation (classification 1).
fn household_situation_series(answers: &Answers, category: &str) -> Result<Series> {
    series(
        answers.answer_to(&HOUSEHOLD_SITUATION),
        "93",
        Some(("1", category)),
    )
}

/// People aged 15+ (variable 950) of one religion (classification 133).
fn religion_series(answers: &Answers, category: &str) -> Result<Series> {
    series(answers.answer_to(&RELIGION), "950", Some(("133", category)))
}

/// The series of `variable`, for one category of one classification (`None`: the answer must
/// have a single combination, all totals).
fn series(body: &Value, variable: &str, category: Option<Category>) -> Result<Series> {
    let variable_body = find_variable(body, variable)?;
    let result = find_the_only_result(variable_body, variable, category)?;
    read_series_values(result)
}

/// The variable `variable` in the answer's list of variables.
fn find_variable<'body>(body: &'body Value, variable: &str) -> Result<&'body Value> {
    body.as_array()
        .and_then(|variables| {
            variables
                .iter()
                .find(|candidate| candidate.get("id").and_then(Value::as_str) == Some(variable))
        })
        .with_context(|| format!("variable {variable} is not in the answer"))
}

/// The one result of the variable that is of `category`; more or less than one stops the run.
fn find_the_only_result<'body>(
    variable_body: &'body Value,
    variable: &str,
    category: Option<Category>,
) -> Result<&'body Value> {
    let results = variable_body
        .get("resultados")
        .and_then(Value::as_array)
        .context("no `resultados`")?;
    let matching: Vec<&Value> = results
        .iter()
        .filter(|result| category.is_none_or(|wanted| result_has_category(result, wanted)))
        .collect();
    let [result] = matching.as_slice() else {
        bail!(
            "variable {variable}, category {category:?}: {} results, expected one",
            matching.len()
        );
    };
    Ok(result)
}

/// Whether one of the result's classifications is `classification` with the category `wanted`.
fn result_has_category(result: &Value, (classification, wanted): Category) -> bool {
    result
        .get("classificacoes")
        .and_then(Value::as_array)
        .is_some_and(|classifications| {
            classifications.iter().any(|candidate| {
                candidate.get("id").and_then(Value::as_str) == Some(classification)
                    && candidate.pointer(&format!("/categoria/{wanted}")).is_some()
            })
        })
}

/// The result's values, one per municipality; a municipality twice stops the run.
fn read_series_values(result: &Value) -> Result<Series> {
    let mut values = Series::new();
    for item in result
        .get("series")
        .and_then(Value::as_array)
        .context("no `series`")?
    {
        let (code, name, value) = read_municipality_value(item)?;
        ensure!(
            values.insert(code, (name, value)).is_none(),
            "municipality {code} appears twice"
        );
    }
    Ok(values)
}

/// One item of a series → (municipality code, its name, the 2022 value as text).
fn read_municipality_value(item: &Value) -> Result<(u32, String, String)> {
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
    Ok((code, name.to_owned(), value.to_owned()))
}

/// One municipality's row, from every column, checked.
fn build_row(
    columns: &CensusColumns,
    code: u32,
    full_name: &str,
    population_text: &str,
) -> Result<CensusMunicipality> {
    let (municipality_name, state_abbreviation) = split_name_and_state(code, full_name)?;
    let count = |series: &Series, what: &str| count_of(series, code, what);
    let decimal = |series: &Series, what: &str| decimal_of(series, code, what);
    let row = CensusMunicipality {
        ibge_municipality_code: code,
        municipality_name,
        state_abbreviation,
        population: count_value(population_text)?,
        urban_population: count(&columns.urban, "urban population")?,
        rural_population: count(&columns.rural, "rural population")?,
        people_15_or_older: count(&columns.people_15_or_older, "people 15+")?,
        catholic: count(&columns.catholic, "catholic")?,
        evangelical: count(&columns.evangelical, "evangelical")?,
        spiritist: count(&columns.spiritist, "spiritist")?,
        umbanda_candomble: count(&columns.umbanda_candomble, "umbanda and candomblé")?,
        indigenous_traditions: count(&columns.indigenous_traditions, "indigenous traditions")?,
        other_religions: count(&columns.other_religions, "other religions")?,
        no_religion: count(&columns.no_religion, "no religion")?,
        religion_unknown: count(&columns.religion_unknown, "religion unknown")?,
        religion_undeclared: count(&columns.religion_undeclared, "religion undeclared")?,
        literacy_rate_percent: decimal(&columns.literacy, "literacy rate")?,
        household_income_per_person_mean: decimal(&columns.income_mean, "mean income")?,
        household_income_per_person_median: decimal(&columns.income_median, "median income")?,
    };
    check_urban_plus_rural_is_population(&row)?;
    check_religions_add_up_to_people_15_or_older(&row)?;
    Ok(row)
}

/// `"Alta Floresta D'Oeste - RO"` → (`"Alta Floresta D'Oeste"`, `"RO"`).
fn split_name_and_state(code: u32, full_name: &str) -> Result<(String, String)> {
    let (municipality_name, state_abbreviation) = full_name
        .rsplit_once(" - ")
        .with_context(|| format!("{code}: no ` - UF` in {full_name:?}"))?;
    Ok((municipality_name.to_owned(), state_abbreviation.to_owned()))
}

/// The value of municipality `code` in a column of counts; `what` names the column in errors.
fn count_of(series: &Series, code: u32, what: &str) -> Result<u64> {
    let (_, text) = series
        .get(&code)
        .with_context(|| format!("municipality {code} is missing from {what}"))?;
    count_value(text).with_context(|| format!("{what} of {code}"))
}

/// The value of municipality `code` in a column of rates or amounts (`None`: not given).
fn decimal_of(series: &Series, code: u32, what: &str) -> Result<Option<f64>> {
    let (_, text) = series
        .get(&code)
        .with_context(|| format!("municipality {code} is missing from {what}"))?;
    decimal_value(text).with_context(|| format!("{what} of {code}"))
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

/// Urban and rural are counted in full (not a sample), so they add up to the population exactly.
fn check_urban_plus_rural_is_population(row: &CensusMunicipality) -> Result<()> {
    ensure!(
        row.urban_population + row.rural_population == row.population,
        "{}: urban + rural != population",
        row.ibge_municipality_code
    );
    Ok(())
}

/// The religions add up to the people aged 15+, give or take [`MOST_ROUNDING_GAP`].
fn check_religions_add_up_to_people_15_or_older(row: &CensusMunicipality) -> Result<()> {
    let religions = sum_of_religions(row);
    ensure!(
        religions.abs_diff(row.people_15_or_older) <= MOST_ROUNDING_GAP,
        "{}: the religions add up to {religions}, the total is {} (more than rounding)",
        row.ibge_municipality_code,
        row.people_15_or_older
    );
    Ok(())
}

/// Every religion group of the row, added.
fn sum_of_religions(row: &CensusMunicipality) -> u64 {
    row.catholic
        + row.evangelical
        + row.spiritist
        + row.umbanda_candomble
        + row.indigenous_traditions
        + row.other_religions
        + row.no_religion
        + row.religion_unknown
        + row.religion_undeclared
}

/// The population answer sets the list of municipalities; the other answers must have as many.
/// (A missing one would already have stopped [`build_row`]; this catches extra ones.)
fn check_every_answer_has_every_municipality(columns: &CensusColumns) -> Result<()> {
    let expected = columns.population.len();
    for (column, what) in [
        (&columns.people_15_or_older, "religion"),
        (&columns.literacy, "literacy"),
        (&columns.income_mean, "income"),
    ] {
        ensure!(
            column.len() == expected,
            "{what} has {} municipalities, population {expected}",
            column.len()
        );
    }
    Ok(())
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
