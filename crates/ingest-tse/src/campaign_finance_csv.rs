//! `despesas_contratadas_candidatos_<year>`: contracted campaign expenses, as read from the CSV,
//! and the rules that turn one into a [`CampaignExpense`]; and their payments.
//!
//! # What this file does, function by function
//!
//! 1. [`ExpenseCsvRow::into_expense`]: one CSV row → a table row, or `None` for a placeholder.
//!    1. [`ExpenseCsvRow::expense_id_unless_placeholder`]: the expense id; `None` for the row of a
//!       candidate who declared no expenses.
//!    2. [`ExpenseCsvRow::take_required_fields`]: category, dates: missing ones stop the run.
//!    3. [`ExpenseCsvRow::into_table_row`]: the table row, a person's identity dropped.
//!       - [`ExpenseCsvRow::is_company_supplier`]: a company with a 14-digit CNPJ.
//!         - [`digit_count`]: how many digits a text has.
//!       - [`has_document_number`]: a name with a CPF or CNPJ root in it (a MEI's).
//! 2. [`payment_csv`]: the payments' CSV row → its table row.
//!
//! # Why a separate CSV struct
//!
//! Like `SocialNetworkCsvRow`: the supplier's document column holds a company's CNPJ **or a
//! person's CPF**, and the name column a company's name **or a person's name**. We must read
//! them to know which one they are, but only a company's may reach the table (risk #11).
//! `CampaignExpense` has no field that could hold a CPF: [`ExpenseCsvRow::into_expense`] is the
//! only way in, and it drops people's identities.

use anyhow::{Result, bail, ensure};
use serde::Deserialize;
use tables::tse::{CampaignExpense, TseCsvColumns, null_code, null_id, null_text};

use crate::tse_values::{amount_in_cents, optional_brazilian_date};

pub use payment_csv::PaymentCsvRow;

mod payment_csv;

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

/// The fields a real expense must have (only the placeholder row lacks them).
struct RequiredFields {
    expense_category_code: u32,
    expense_category: String,
    expense_date: String,
    accounts_report_date: String,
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
    pub fn into_expense(mut self) -> Result<Option<CampaignExpense>> {
        let Some(expense_id) = self.expense_id_unless_placeholder()? else {
            return Ok(None);
        };
        let required = self.take_required_fields(expense_id)?;
        Ok(Some(self.into_table_row(expense_id, required)))
    }

    /// `None` for the placeholder (id -1, which must have no amount); a negative id stops the run.
    fn expense_id_unless_placeholder(&self) -> Result<Option<u64>> {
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
        Ok(Some(expense_id))
    }

    /// Takes the category and dates out of the row; any of them missing stops the run.
    fn take_required_fields(&mut self, expense_id: u64) -> Result<RequiredFields> {
        let (
            Some(expense_category_code),
            Some(expense_category),
            Some(expense_date),
            Some(accounts_report_date),
        ) = (
            self.expense_category_code,
            self.expense_category.take(),
            self.expense_date.take(),
            self.accounts_report_date.take(),
        )
        else {
            bail!("expense {expense_id} has no category, date or report date");
        };
        Ok(RequiredFields {
            expense_category_code,
            expense_category,
            expense_date,
            accounts_report_date,
        })
    }

    /// A company supplier: type code [`COMPANY_SUPPLIER`] and a document of exactly 14 digits.
    fn is_company_supplier(&self) -> bool {
        self.supplier_type_code == COMPANY_SUPPLIER
            && self
                .supplier_document
                .as_deref()
                .is_some_and(|document| digit_count(document) == CNPJ_DIGITS && document.len() == CNPJ_DIGITS)
    }

    /// The table row: the supplier's document and names only for a company, and its names
    /// only when they hold no document number.
    fn into_table_row(self, expense_id: u64, required: RequiredFields) -> CampaignExpense {
        let is_company = self.is_company_supplier();
        let company_only =
            |text: Option<String>| text.filter(|value| is_company && !has_document_number(value));
        CampaignExpense {
            election_code: self.election_code,
            round_number: self.round_number,
            accounts_report_id: self.accounts_report_id,
            accounts_report_type: self.accounts_report_type,
            accounts_report_date: required.accounts_report_date,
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
            expense_category_code: required.expense_category_code,
            expense_category: required.expense_category,
            expense_id,
            expense_date: required.expense_date,
            contracted_amount_cents: self.contracted_amount_cents,
        }
    }
}

/// How many ASCII digits `text` has, wherever they are.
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
pub(crate) mod tests;
