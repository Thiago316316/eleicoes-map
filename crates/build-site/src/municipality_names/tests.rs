//! Tests of [`super::municipality_names`]: names by IBGE code, places abroad left out.

use super::*;
use crate::race_results::tests::codes;

#[test]
fn names_are_keyed_by_ibge_code_and_abroad_is_left_out() {
    let mut sao_paulo = codes(71072, 3550308);
    sao_paulo.ibge_municipality_name = "São Paulo".into();
    let mut abroad = codes(29_998, 0);
    abroad.state_abbreviation = ABROAD.into();
    let mut lisbon = codes(29_999, 9_999_999);
    lisbon.state_abbreviation = ABROAD.into();

    let names = municipality_names(&[sao_paulo, abroad, lisbon]);
    assert_eq!(names.version, 1);
    assert_eq!(names.municipalities.len(), 1);
    assert_eq!(
        names.municipalities.get("3550308"),
        Some(&("São Paulo".to_string(), "SP".to_string()))
    );
    let text = serde_json::to_string(&names).unwrap();
    assert!(text.contains("\"3550308\":[\"São Paulo\",\"SP\"]"), "{text}");
}
