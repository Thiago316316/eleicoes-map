//! The Report's region names, and the state each one is.
//!
//! # What this file holds
//!
//! [`REGION_STATES`]: every region of the Report, with its state abbreviation or none.

/// The Report's region names (from the file names in `regions/`) and our state
/// abbreviations. `Unknown` is people Meta couldn't place: stored as no state.
/// The API's `delivery_by_region` uses the same names.
pub(crate) const REGION_STATES: &[(&str, Option<&str>)] = &[
    ("Acre (state)", Some("AC")),
    ("Alagoas", Some("AL")),
    ("Amapá", Some("AP")),
    ("Amazonas", Some("AM")),
    ("Bahia", Some("BA")),
    ("Ceará", Some("CE")),
    ("Espírito Santo", Some("ES")),
    ("Federal District", Some("DF")),
    ("Goiás", Some("GO")),
    ("Maranhão", Some("MA")),
    ("Mato Grosso", Some("MT")),
    ("Mato Grosso do Sul", Some("MS")),
    ("Minas Gerais", Some("MG")),
    ("Paraná", Some("PR")),
    ("Paraíba", Some("PB")),
    ("Pará", Some("PA")),
    ("Pernambuco", Some("PE")),
    ("Piauí", Some("PI")),
    ("Rio Grande do Norte", Some("RN")),
    ("Rio Grande do Sul", Some("RS")),
    ("Rio de Janeiro (state)", Some("RJ")),
    ("Rondônia", Some("RO")),
    ("Roraima", Some("RR")),
    ("Santa Catarina", Some("SC")),
    ("Sergipe", Some("SE")),
    ("São Paulo (state)", Some("SP")),
    ("Tocantins", Some("TO")),
    ("Unknown", None),
];
