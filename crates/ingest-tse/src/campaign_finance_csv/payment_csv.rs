//! `pagamentos_despesas_contratadas_candidatos_<year>`: the payments of contracted expenses.
//!
//! # What this file does, function by function
//!
//! 1. `From<PaymentCsvRow> for CampaignExpensePayment`: one payment row → its table row.
//!
//! [`PaymentCsvRow`] has no personal data (the free-text `DS_DESPESA` is not read); it exists to
//! convert the TSE's dates and amounts.

use serde::Deserialize;
use tables::tse::{CampaignExpensePayment, TseCsvColumns, null_code, null_text};

use crate::tse_values::{amount_in_cents, brazilian_date};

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
