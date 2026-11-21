//! `despesas_contratadas_candidatos_<year>`: contracted campaign expenses, as
//! read from the CSV, and the rules that turn one into a [`CampaignExpense`].
//!
//! Why a separate CSV struct (like `SocialNetworkCsvRow`): the supplier's
//! document column holds a company's CNPJ **or a person's CPF**, and the name
//! column a company's name **or a person's name**. We must read them to know
//! which one they are, but only a company's may reach the table (risk #11).
//! `CampaignExpense` has no field that could hold a CPF: [`ExpenseCsvRow::into_expense`]
//! is the only way in, and it drops people's identities.

use anyhow::{Result, bail, ensure};
use serde::Deserialize;
use tables::tse::{CampaignExpense, CampaignExpensePayment, TseCsvColumns, null_code, null_id, null_text};

use crate::tse_values::{amount_in_cents, brazilian_date, optional_brazilian_date};

/// `CD_TIPO_FORNECEDOR` for a company (`PESSOA JURÍDICA`). 0 is a person, -1 not declared.
const COMPANY_SUPPLIER: i64 = 1;
/// A CNPJ has 14 digits (a CPF 11).
const CNPJ_DIGITS: usize = 14;
/// A company name with this many digits in it is dropped: an individual
/// micro-entrepreneur's (MEI) company is named "<CNPJ root> <person's name>"
/// (`36.899.824 ANDERSON...`, 8 digits) or "<person's name> <CPF>" (11 digits).
const DOCUMENT_NUMBER_DIGITS: usize = 8;

/// One line item of a contracted expense, as read from the CSV.
#[derive(Debug, Clone, Deserialize)]
pub struct ExpenseCsvRow {
    pub election_code: u32,
    pub round_number: u8,
    pub accounts_report_id: u64,
    pub accounts_report_type: String,
    #[serde(deserialize_with = "optional_brazilian_date")]
    pub accounts_report_date: Option<String>,
    pub state_abbreviation: String,
    pub office_code: u8,
    pub candidate_id: u64,
    pub campaign_cnpj: String,
    pub supplier_type_code: i64,
    #[serde(deserialize_with = "null_text")]
    pub supplier_type: Option<String>,
    #[serde(deserialize_with = "null_code")]
    pub supplier_activity_code: Option<u32>,
    #[serde(deserialize_with = "null_text")]
    pub supplier_activity_name: Option<String>,
    /// CNPJ or CPF. Read only to decide; never copied for a person.
    #[serde(deserialize_with = "null_text")]
    pub supplier_document: Option<String>,
    #[serde(deserialize_with = "null_text")]
    pub supplier_name: Option<String>,
    #[serde(deserialize_with = "null_text")]
    pub supplier_registered_name: Option<String>,
    #[serde(deserialize_with = "null_id")]
    pub supplier_candidate_id: Option<u64>,
    #[serde(deserialize_with = "null_text")]
    pub document_type: Option<String>,
    #[serde(deserialize_with = "null_code")]
    pub expense_category_code: Option<u32>,
    #[serde(deserialize_with = "null_text")]
    pub expense_category: Option<String>,
    /// -1 on the placeholder row of a candidate who declared no expenses.
    pub expense_id: i64,
    #[serde(deserialize_with = "optional_brazilian_date")]
    pub expense_date: Option<String>,
    #[serde(deserialize_with = "amount_in_cents")]
    pub contracted_amount_cents: i64,
}

impl TseCsvColumns for ExpenseCsvRow {
    const COLUMNS: &'static [(&'static str, &'static str)] = &[
        ("CD_ELEICAO", "election_code"),
        ("ST_TURNO", "round_number"),
        ("SQ_PRESTADOR_CONTAS", "accounts_report_id"),
        ("TP_PRESTACAO_CONTAS", "accounts_report_type"),
        ("DT_PRESTACAO_CONTAS", "accounts_report_date"),
        ("SG_UF", "state_abbreviation"),
        ("CD_CARGO", "office_code"),
        ("SQ_CANDIDATO", "candidate_id"),
        ("NR_CNPJ_PRESTADOR_CONTA", "campaign_cnpj"),
        ("CD_TIPO_FORNECEDOR", "supplier_type_code"),
        ("DS_TIPO_FORNECEDOR", "supplier_type"),
        ("CD_CNAE_FORNECEDOR", "supplier_activity_code"),
        ("DS_CNAE_FORNECEDOR", "supplier_activity_name"),
        ("NR_CPF_CNPJ_FORNECEDOR", "supplier_document"),
        ("NM_FORNECEDOR", "supplier_name"),
        ("NM_FORNECEDOR_RFB", "supplier_registered_name"),
        ("SQ_CANDIDATO_FORNECEDOR", "supplier_candidate_id"),
        ("DS_TIPO_DOCUMENTO", "document_type"),
        ("CD_ORIGEM_DESPESA", "expense_category_code"),
        ("DS_ORIGEM_DESPESA", "expense_category"),
        ("SQ_DESPESA", "expense_id"),
        ("DT_DESPESA", "expense_date"),
        ("VR_DESPESA_CONTRATADA", "contracted_amount_cents"),
    ];
}

impl ExpenseCsvRow {
    /// The table row, or `None` for the placeholder row the TSE writes for a
    /// candidate who declared no expenses (`expense_id` -1, amount 0, no category).
    ///
    /// Supplier rule: the CNPJ and both names are kept only when the supplier is
    /// a company **and** the document has 14 digits. A company name that contains
    /// a document number is dropped too (see [`DOCUMENT_NUMBER_DIGITS`]): it's an
    /// individual micro-entrepreneur (MEI), and the rest of the name is a person's.
    /// Their CNPJ is kept: it identifies a company, and joins with other sources.
    pub fn into_expense(self) -> Result<Option<CampaignExpense>> {
        if self.expense_id == -1 {
            ensure!(
                self.contracted_amount_cents == 0,
                "expense without an id but with an amount (candidate {})",
                self.candidate_id
            );
            return Ok(None);
        }
        let Ok(expense_id) = u64::try_from(self.expense_id) else {
            bail!("negative expense id {}", self.expense_id);
        };
        let (
            Some(expense_category_code),
            Some(expense_category),
            Some(expense_date),
            Some(accounts_report_date),
        ) = (
            self.expense_category_code,
            self.expense_category,
            self.expense_date,
            self.accounts_report_date,
        )
        else {
            bail!("expense {expense_id} has no category, date or report date");
        };

        let is_company = self.supplier_type_code == COMPANY_SUPPLIER
            && self.supplier_document.as_deref().is_some_and(|document| {
                digit_count(document) == CNPJ_DIGITS && document.len() == CNPJ_DIGITS
            });
        let company_only =
            |text: Option<String>| text.filter(|value| is_company && !has_document_number(value));

        Ok(Some(CampaignExpense {
            election_code: self.election_code,
            round_number: self.round_number,
            accounts_report_id: self.accounts_report_id,
            accounts_report_type: self.accounts_report_type,
            accounts_report_date,
            state_abbreviation: self.state_abbreviation,
            office_code: self.office_code,
            candidate_id: self.candidate_id,
            campaign_cnpj: self.campaign_cnpj,
            supplier_type: self.supplier_type,
            supplier_activity_code: self.supplier_activity_code,
            supplier_activity_name: self.supplier_activity_name,
            supplier_cnpj: self.supplier_document.filter(|_| is_company),
            supplier_name: company_only(self.supplier_name),
            supplier_registered_name: company_only(self.supplier_registered_name),
            supplier_candidate_id: self.supplier_candidate_id,
            document_type: self.document_type,
            expense_category_code,
            expense_category,
            expense_id,
            expense_date,
            contracted_amount_cents: self.contracted_amount_cents,
        }))
    }
}

/// One payment of a contracted expense, as read from the CSV. No personal data
/// in these columns (the free-text `DS_DESPESA` is not read); the struct exists
/// to convert the TSE's dates and amounts.
#[derive(Debug, Clone, Deserialize)]
pub struct PaymentCsvRow {
    pub election_code: u32,
    pub round_number: u8,
    pub accounts_report_id: u64,
    pub accounts_report_type: String,
    pub state_abbreviation: String,
    #[serde(deserialize_with = "null_text")]
    pub document_type: Option<String>,
    #[serde(deserialize_with = "null_code")]
    pub funding_source_code: Option<u32>,
    #[serde(deserialize_with = "null_text")]
    pub funding_source: Option<String>,
    #[serde(deserialize_with = "null_text")]
    pub payment_nature: Option<String>,
    #[serde(deserialize_with = "null_text")]
    pub payment_method: Option<String>,
    pub expense_id: u64,
    pub payment_id: u64,
    #[serde(deserialize_with = "brazilian_date")]
    pub payment_date: String,
    #[serde(deserialize_with = "amount_in_cents")]
    pub paid_amount_cents: i64,
}

impl TseCsvColumns for PaymentCsvRow {
    const COLUMNS: &'static [(&'static str, &'static str)] = &[
        ("CD_ELEICAO", "election_code"),
        ("ST_TURNO", "round_number"),
        ("SQ_PRESTADOR_CONTAS", "accounts_report_id"),
        ("TP_PRESTACAO_CONTAS", "accounts_report_type"),
        ("SG_UF", "state_abbreviation"),
        ("DS_TIPO_DOCUMENTO", "document_type"),
        ("CD_FONTE_DESPESA", "funding_source_code"),
        ("DS_FONTE_DESPESA", "funding_source"),
        ("DS_NATUREZA_DESPESA", "payment_nature"),
        ("DS_ESPECIE_RECURSO", "payment_method"),
        ("SQ_DESPESA", "expense_id"),
        ("SQ_PARCELAMENTO_DESPESA", "payment_id"),
        ("DT_PAGTO_DESPESA", "payment_date"),
        ("VR_PAGTO_DESPESA", "paid_amount_cents"),
    ];
}

impl From<PaymentCsvRow> for CampaignExpensePayment {
    fn from(row: PaymentCsvRow) -> Self {
        Self {
            election_code: row.election_code,
            round_number: row.round_number,
            accounts_report_id: row.accounts_report_id,
            accounts_report_type: row.accounts_report_type,
            state_abbreviation: row.state_abbreviation,
            document_type: row.document_type,
            funding_source_code: row.funding_source_code,
            funding_source: row.funding_source,
            payment_nature: row.payment_nature,
            payment_method: row.payment_method,
            expense_id: row.expense_id,
            payment_id: row.payment_id,
            payment_date: row.payment_date,
            paid_amount_cents: row.paid_amount_cents,
        }
    }
}

fn digit_count(text: &str) -> usize {
    text.bytes().filter(u8::is_ascii_digit).count()
}

/// True if the text has [`DOCUMENT_NUMBER_DIGITS`] or more digits in a row,
/// counting through the separators of a formatted number (`36.899.824`, `123.456.789-01`).
fn has_document_number(text: &str) -> bool {
    let mut digits = 0;
    for byte in text.bytes() {
        if byte.is_ascii_digit() {
            digits += 1;
            if digits >= DOCUMENT_NUMBER_DIGITS {
                return true;
            }
        } else if !matches!(byte, b'.' | b'/' | b'-') {
            digits = 0;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tse_csv::read_from;

    /// Real header (2026-11-20, `despesas_contratadas_candidatos_2026_BR.csv`); values made up.
    const HEADER: &str = "\"DT_GERACAO\";\"HH_GERACAO\";\"AA_ELEICAO\";\"CD_TIPO_ELEICAO\";\"NM_TIPO_ELEICAO\";\"CD_ELEICAO\";\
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
    fn line(supplier: [&str; 5], expense: [&str; 3]) -> String {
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
        let rows = expenses(&[
            // A person.
            line(
                ["0", "PF", "00559409516", "JOSE DA SILVA", "JOSE DA SILVA"],
                ["1", "01/09/2026", "10,00"],
            ),
            // "Company" with an 11-digit document: treated as a person.
            line(
                ["1", "PJ", "00559409516", "JOSE DA SILVA", "JOSE DA SILVA"],
                ["2", "01/09/2026", "10,00"],
            ),
            // Micro-entrepreneurs (MEI): CNPJ kept, a name with a CPF or a CNPJ root dropped.
            line(
                [
                    "1",
                    "PJ",
                    "40225615000130",
                    "JOSE DA SILVA 00559409516",
                    "JOSE DA SILVA 00559409516",
                ],
                ["3", "01/09/2026", "10,00"],
            ),
            line(
                [
                    "1",
                    "PJ",
                    "36899824000192",
                    "36.899.824 JOSE DA SILVA",
                    "36.899.824 JOSE DA SILVA",
                ],
                ["4", "01/09/2026", "10,00"],
            ),
        ]);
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
}
