//! An ad's spend columns: in reais as Meta reports them, or, for an ad paid in another currency,
//! an estimate in reais at the Banco Central's closing rate.
//!
//! # What this file does, function by function
//!
//! 1. [`spend_columns`]: the raw spend and currency → the five spend columns of `ads`.
//!    1. [`check_currency_code`]: three capital letters (`USD`), or the run stops.
//!    2. [`estimate_in_reais`]: a range in another currency → reais, if the rate is known.
//!       - [`reais_per_unit`]: the rate of one currency.
//!         - [`closing_rates`]: the rates file, read once.
//!           - [`rate_line`]: one line of it → (currency, reais per unit).
//!
//! # The rates
//!
//! A name search (step 11c) finds ads from anyone, and a few are paid in dollars, euros, pesos...
//! (84 of ~110,000 on 2026-12-02). Their spend is converted at **one rate per currency**: the
//! BCB's closing selling rate of [`RATES_DATE`], the samples' last delivery day. It is an
//! estimate (the ads ran over the year, rates moved), so it goes in its own columns
//! (`spend_*_reais_estimated`), never in `spend_*_reais`.
//!
//! The file is the BCB's own daily closing file
//! (`https://www4.bcb.gov.br/Download/fechamento/20261125.csv`, ~150 currencies), saved
//! in the repository and built into the program: the tables can be rebuilt offline, with the same
//! numbers. Its columns: date; currency number; type; code; buying and selling rate in reais;
//! buying and selling parity to the dollar. Decimals use a comma.

use std::collections::HashMap;
use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};

use super::api_values::range;
use super::raw_ad::RawRange;

/// The day of the rates in [`CLOSING_RATES_CSV`] (a test checks the file is of this day).
const RATES_DATE: &str = "2026-11-25";
/// The BCB's closing rates of [`RATES_DATE`], as downloaded.
const CLOSING_RATES_CSV: &str = include_str!("spend_currency/bcb_closing_rates_2026-11-25.csv");
/// The currency the `spend_*_reais` columns are in.
pub const REAIS: &str = "BRL";

/// Currency code → reais per unit (the selling rate).
static CLOSING_RATES: LazyLock<HashMap<&'static str, f64>> = LazyLock::new(|| {
    closing_rates(CLOSING_RATES_CSV).unwrap_or_else(|error| {
        panic!("the BCB rates of {RATES_DATE} built into the program are broken: {error}")
    })
});

/// The spend columns of one ad in `ads`.
#[derive(Debug, Default, PartialEq)]
pub struct SpendColumns {
    pub lower_reais: Option<u64>,
    pub upper_reais: Option<u64>,
    pub currency: Option<String>,
    pub lower_reais_estimated: Option<u64>,
    pub upper_reais_estimated: Option<u64>,
}

/// Reais go to `lower_reais`/`upper_reais`; another currency's range is converted into the
/// `_estimated` ones (empty if the BCB file lacks the currency). No currency: no spend.
pub fn spend_columns(spend: Option<&RawRange>, currency: Option<&str>) -> Result<SpendColumns> {
    let (lower, upper) = range(spend)?;
    let Some(currency) = currency else {
        return Ok(SpendColumns::default());
    };
    check_currency_code(currency)?;
    if currency == REAIS {
        return Ok(SpendColumns {
            lower_reais: lower,
            upper_reais: upper,
            currency: Some(currency.to_owned()),
            ..SpendColumns::default()
        });
    }
    let (lower_reais_estimated, upper_reais_estimated) = estimate_in_reais(lower, upper, currency);
    Ok(SpendColumns {
        currency: Some(currency.to_owned()),
        lower_reais_estimated,
        upper_reais_estimated,
        ..SpendColumns::default()
    })
}

/// A code that isn't three capital letters means Meta changed its format: stop.
fn check_currency_code(currency: &str) -> Result<()> {
    ensure!(
        currency.len() == 3 && currency.bytes().all(|letter| letter.is_ascii_uppercase()),
        "currency {currency:?} is not a three-letter code"
    );
    Ok(())
}

/// The range converted to whole reais (rounded); both `None` for a currency without a rate.
fn estimate_in_reais(lower: Option<u64>, upper: Option<u64>, currency: &str) -> (Option<u64>, Option<u64>) {
    let Some(rate) = reais_per_unit(currency) else {
        return (None, None);
    };
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let convert = |amount: u64| (amount as f64 * rate).round() as u64;
    (lower.map(convert), upper.map(convert))
}

/// Reais per unit of `currency` on [`RATES_DATE`]; `None` if the BCB file lacks it.
pub fn reais_per_unit(currency: &str) -> Option<f64> {
    CLOSING_RATES.get(currency).copied()
}

/// Every line of the rates file → currency code → reais per unit.
fn closing_rates(csv: &'static str) -> Result<HashMap<&'static str, f64>> {
    csv.lines()
        .filter(|line| !line.trim().is_empty())
        .map(rate_line)
        .collect()
}

/// `25/11/2026;220;A;USD;5,88190000;5,88250000;1,00000000;1,00000000` → (`USD`, 5.8825).
fn rate_line(line: &'static str) -> Result<(&'static str, f64)> {
    let columns: Vec<&str> = line.trim_end().split(';').collect();
    ensure!(columns.len() == 8, "rates line {line:?} hasn't 8 columns");
    let selling_rate: f64 = columns[5]
        .replace(',', ".")
        .parse()
        .with_context(|| format!("rates line {line:?}: selling rate is not a number"))?;
    ensure!(selling_rate > 0.0, "rates line {line:?}: rate is not positive");
    Ok((columns[3], selling_rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_range(lower: &str, upper: Option<&str>) -> RawRange {
        RawRange {
            lower_bound: Some(lower.to_owned()),
            upper_bound: upper.map(str::to_owned),
        }
    }

    #[test]
    fn the_rates_file_reads_and_has_the_currencies_seen() {
        assert!(CLOSING_RATES.len() > 100);
        for currency in ["USD", "EUR", "GBP", "ARS", "PYG", "NGN", "AED", "NZD"] {
            assert!(reais_per_unit(currency).is_some(), "{currency}");
        }
        assert_eq!(reais_per_unit("USD"), Some(5.8825));
        let (year, rest) = RATES_DATE.split_once('-').unwrap();
        let (month, day) = rest.split_once('-').unwrap();
        let file_date = format!("{day}/{month}/{year};");
        assert!(CLOSING_RATES_CSV.lines().all(|line| line.starts_with(&file_date)));
    }

    #[test]
    fn reais_stay_and_dollars_are_estimated() {
        let reais = spend_columns(Some(&raw_range("100", Some("199"))), Some("BRL")).unwrap();
        assert_eq!(
            (reais.lower_reais, reais.upper_reais, reais.lower_reais_estimated),
            (Some(100), Some(199), None)
        );
        let dollars = spend_columns(Some(&raw_range("100", Some("199"))), Some("USD")).unwrap();
        assert_eq!(dollars.lower_reais, None);
        assert_eq!(
            (dollars.lower_reais_estimated, dollars.upper_reais_estimated),
            (Some(588), Some(1171))
        );
        assert_eq!(dollars.currency.as_deref(), Some("USD"));
    }

    #[test]
    fn unknown_or_malformed_currencies() {
        let unknown = spend_columns(Some(&raw_range("100", None)), Some("XYZ")).unwrap();
        assert_eq!((unknown.lower_reais, unknown.lower_reais_estimated), (None, None));
        assert!(spend_columns(Some(&raw_range("100", None)), Some("R$")).is_err());
        assert_eq!(spend_columns(None, None).unwrap(), SpendColumns::default());
    }
}
