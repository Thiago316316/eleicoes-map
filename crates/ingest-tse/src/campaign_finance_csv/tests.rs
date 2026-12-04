//! Tests of [`super`]: what reaches the expense table, and what never does (people's data).
//!
//! # What this file does, function by function
//!
//! 1. [`line`]: one CSV line with the supplier and expense columns given, the rest made up.
//! 2. [`expenses`]: CSV lines → what [`ExpenseCsvRow::into_expense`] makes of each.
//! 3. [`person_and_micro_entrepreneur_lines`]: suppliers whose name is a person's.
//!    - [`supplier`]: the five supplier columns of one line.

use super::*;
use crate::tse_csv::read_from;

/// Real header (2026-11-20, `despesas_contratadas_candidatos_2026_BR.csv`); values made up.
pub(crate) const HEADER: &str = "\"DT_GERACAO\";\"HH_GERACAO\";\"AA_ELEICAO\";\"CD_TIPO_ELEICAO\";\"NM_TIPO_ELEICAO\";\"CD_ELEICAO\";\
    \"DS_ELEICAO\";\"DT_ELEICAO\";\"ST_TURNO\";\"TP_PRESTACAO_CONTAS\";\"DT_PRESTACAO_CONTAS\";\"SQ_PRESTADOR_CONTAS\";\
    \"SG_UF\";\"SG_UE\";\"NM_UE\";\"NR_CNPJ_PRESTADOR_CONTA\";\"CD_CARGO\";\"DS_CARGO\";\"SQ_CANDIDATO\";\"NR_CANDIDATO\";\
    \"NM_CANDIDATO\";\"NR_CPF_CANDIDATO\";\"NR_CPF_VICE_CANDIDATO\";\"NR_PARTIDO\";\"SG_PARTIDO\";\"NM_PARTIDO\";\
    \"CD_TIPO_FORNECEDOR\";\"DS_TIPO_FORNECEDOR\";\"CD_CNAE_FORNECEDOR\";\"DS_CNAE_FORNECEDOR\";\"NR_CPF_CNPJ_FORNECEDOR\";\
    \"NM_FORNECEDOR\";\"NM_FORNECEDOR_RFB\";\"CD_ESFERA_PART_FORNECEDOR\";\"DS_ESFERA_PART_FORNECEDOR\";\"SG_UF_FORNECEDOR\";\
    \"CD_MUNICIPIO_FORNECEDOR\";\"NM_MUNICIPIO_FORNECEDOR\";\"SQ_CANDIDATO_FORNECEDOR\";\"NR_CANDIDATO_FORNECEDOR\";\
    \"CD_CARGO_FORNECEDOR\";\"DS_CARGO_FORNECEDOR\";\"NR_PARTIDO_FORNECEDOR\";\"SG_PARTIDO_FORNECEDOR\";\
    \"NM_PARTIDO_FORNECEDOR\";\"DS_TIPO_DOCUMENTO\";\"NR_DOCUMENTO\";\"CD_ORIGEM_DESPESA\";\"DS_ORIGEM_DESPESA\";\
    \"SQ_DESPESA\";\"DT_DESPESA\";\"DS_DESPESA\";\"VR_DESPESA_CONTRATADA\"";

/// One CSV line with the supplier columns (type code, type, document, name, registered name)
/// and the expense columns (id, date, amount) filled in.
pub(crate) fn line(supplier: [&str; 5], expense: [&str; 3]) -> String {
    let [type_code, type_name, document, name, registered_name] = supplier;
    let [expense_id, expense_date, amount] = expense;
    format!(
        "\"20/11/2026\";\"04:05:12\";2026;2;\"Ordinária\";6257;\"Eleição Geral Federal 2026\";\"04/10/2026\";\"1\";\
         \"Final\";\"03/11/2026\";6814470782;\"BR\";\"BR\";\"BRASIL\";\"68236976000100\";1;\"Presidente\";\
         \"280002553884\";99;\"FULANO\";\"-4\";\"-4\";99;\"XX\";\"PARTIDO\";{type_code};\"{type_name}\";\"-1\";\"#NULO\";\
         \"{document}\";\"{name}\";\"{registered_name}\";\"-1\";\"#NULO\";\"#NULO#\";-1;\"#NULO\";-1;-1;-1;\"#NULO\";-1;\
         \"#NULO\";\"#NULO\";\"Nota Fiscal\";\"123\";20420000;\"Despesa com Impulsionamento de Conteúdos\";\
         {expense_id};\"{expense_date}\";\"IMPULSIONAMENTO JOSE 12345678901\";\"{amount}\""
    )
}

fn expenses(lines: &[String]) -> Vec<Option<CampaignExpense>> {
    // TSE files are Latin-1, but these test lines are plain UTF-8; the reader decodes
    // as Windows-1252, so only the ASCII columns are compared below.
    let csv = format!("{HEADER}\r\n{}\r\n", lines.join("\r\n"));
    let rows: Vec<ExpenseCsvRow> = read_from(csv.as_bytes()).unwrap();
    rows.into_iter().map(|row| row.into_expense().unwrap()).collect()
}

#[test]
fn a_company_keeps_its_cnpj_and_amount_becomes_centavos() {
    let rows = expenses(&[line(
        [
            "1",
            "PJ",
            "13347016000117",
            "FACEBOOK SERVICOS ONLINE DO BRASIL LTDA.",
            "FACEBOOK SERVICOS",
        ],
        ["79870418", "25/08/2026", "75000,00"],
    )]);
    let expense = rows[0].as_ref().unwrap();
    assert_eq!(expense.supplier_cnpj.as_deref(), Some("13347016000117"));
    assert_eq!(
        expense.supplier_name.as_deref(),
        Some("FACEBOOK SERVICOS ONLINE DO BRASIL LTDA.")
    );
    assert_eq!(expense.contracted_amount_cents, 7_500_000);
    assert_eq!(expense.expense_date, "2026-08-25");
    assert_eq!(expense.accounts_report_date, "2026-11-03");
    assert_eq!(expense.expense_category_code, 20_420_000);
}

#[test]
fn a_persons_cpf_and_name_never_reach_the_table() {
    let rows = expenses(&person_and_micro_entrepreneur_lines());
    for expense in rows.iter().flatten() {
        let written = serde_json::to_string(expense).unwrap();
        assert!(!written.contains("00559409516"), "{written}");
        assert!(!written.contains("JOSE"), "{written}");
        // The free-text description (with a name and CPF-like number) isn't read at all.
        assert!(!written.contains("12345678901"), "{written}");
    }
    assert_eq!(rows[0].as_ref().unwrap().supplier_cnpj, None);
    assert_eq!(
        rows[2].as_ref().unwrap().supplier_cnpj.as_deref(),
        Some("40225615000130")
    );
    assert_eq!(
        rows[3].as_ref().unwrap().supplier_cnpj.as_deref(),
        Some("36899824000192")
    );
}

/// Four suppliers whose name is a person's: a person, a "company" with an 11-digit document,
/// and two micro-entrepreneurs (MEI) whose company name holds a CPF or a CNPJ root.
fn person_and_micro_entrepreneur_lines() -> Vec<String> {
    let expense = |expense_id| [expense_id, "01/09/2026", "10,00"];
    vec![
        line(supplier("0", "00559409516", "JOSE DA SILVA"), expense("1")),
        line(supplier("1", "00559409516", "JOSE DA SILVA"), expense("2")),
        line(
            supplier("1", "40225615000130", "JOSE DA SILVA 00559409516"),
            expense("3"),
        ),
        line(
            supplier("1", "36899824000192", "36.899.824 JOSE DA SILVA"),
            expense("4"),
        ),
    ]
}

/// The supplier columns of [`line`]: type code, its name (`PF` for 0, else `PJ`), document,
/// and the same name as both the declared and the registered name.
fn supplier<'text>(type_code: &'text str, document: &'text str, name: &'text str) -> [&'text str; 5] {
    let type_name = if type_code == "0" { "PF" } else { "PJ" };
    [type_code, type_name, document, name, name]
}

#[test]
fn ordinary_company_names_are_kept() {
    for name in [
        "99 TECNOLOGIA LTDA",
        "3M DO BRASIL LTDA",
        "GRAFICA 2026 E CIA",
        "AGENCIA 24/7 LTDA",
    ] {
        assert!(!has_document_number(name), "{name}");
    }
    for name in ["36.899.824 JOSE", "JOSE 123.456.789-01", "JOSE 12345678"] {
        assert!(has_document_number(name), "{name}");
    }
}

#[test]
fn the_no_expenses_placeholder_is_skipped() {
    let rows = expenses(&[line(["-1", "#NULO", "-1", "#NULO", "#NULO#"], ["-1", "", "0,00"])]);
    assert_eq!(rows, vec![None]);
}
