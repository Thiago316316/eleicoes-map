//! `prestacao_de_contas_eleitorais_candidatos_<year>`: what each campaign
//! declared it spent ("prestação de contas"). Two tables:
//!
//! # What this file holds, type by type
//!
//! 1. [`CampaignExpense`]: one row of an expense (one line item of one document).
//! 2. [`CampaignExpensePayment`]: one payment of an expense.
//!
//! - [`CampaignExpense`]: expenses **contracted** (`despesas_contratadas`): who
//!   was hired, for what category, when, how much.
//! - [`CampaignExpensePayment`]: **payments** of those expenses (`despesas_pagas`):
//!   when, from which fund, how. One expense can be paid in several instalments.
//!
//! Join them on `expense_id`. Join expenses to `candidates` on `candidate_id`.
//!
//! Found on the 2026 presidential file (2026-11-20):
//! - one `expense_id` is one document (an invoice) and can have **several rows**,
//!   one per line item, each with its own amount. The expense's total is the
//!   sum of its rows. Sum rows; never "take one row per expense_id";
//! - accounts come in versions: `Parcial` (partial, during the campaign) and
//!   `Final`. Candidates in a 2nd round file their final accounts under round 2.
//!
//! Privacy (risk #11 / LGPD): suppliers can be people (`PESSOA FÍSICA`), and the
//! TSE publishes their full CPF and name. Those never reach this table: only a
//! company's CNPJ and name are kept (see `ingest-tse/src/campaign_finance_csv.rs`).
//! The free-text description (`DS_DESPESA`) is not read either: it can name people.

use serde::{Deserialize, Serialize};

/// One line item of one contracted expense. Built by `ingest-tse` from the CSV
/// (the TSE columns are listed in docs/columns.md and in `ExpenseCsvRow`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CampaignExpense {
    /// 6257 = federal (president), 6259 = state elections (2026).
    pub election_code: u32,
    pub round_number: u8,
    /// ID of the accounts report (one per candidate per report version).
    pub accounts_report_id: u64,
    /// `Final` or `Parcial` (partial).
    pub accounts_report_type: String,
    /// When the report was filed, ISO text (`2026-11-03`).
    pub accounts_report_date: String,
    /// State, or `BR` for president.
    pub state_abbreviation: String,
    pub office_code: u8,
    pub candidate_id: u64,
    /// The campaign's own CNPJ (every campaign gets one). Meta's "paid by" line
    /// often names it, which helps link ads to candidates (roadmap 9d).
    pub campaign_cnpj: String,
    /// `PESSOA JURÍDICA` (company) or `PESSOA FÍSICA` (person); `None` if not declared.
    pub supplier_type: Option<String>,
    /// The company's main activity (CNAE code and name, e.g. 7319002 "Promoção de vendas").
    pub supplier_activity_code: Option<u32>,
    pub supplier_activity_name: Option<String>,
    /// Companies only: 14 digits, e.g. `13347016000117` = Facebook Serviços Online do Brasil.
    /// `None` for people (their CPF is dropped).
    pub supplier_cnpj: Option<String>,
    /// Companies only: the name the campaign typed (spelling varies: match on the CNPJ).
    pub supplier_name: Option<String>,
    /// Companies only: the name in the Federal Revenue registry (Receita Federal).
    pub supplier_registered_name: Option<String>,
    /// When the supplier is itself a candidate (e.g. a donation to another campaign).
    pub supplier_candidate_id: Option<u64>,
    /// `Nota Fiscal`, `Recibo`, `Cupom Fiscal`...
    pub document_type: Option<String>,
    /// Expense category (code and name), e.g. 20420000 is "Despesa com
    /// Impulsionamento de Conteúdos" (paid boosting on social networks).
    pub expense_category_code: u32,
    pub expense_category: String,
    /// The expense (document). Not unique here: one row per line item.
    pub expense_id: u64,
    /// When the expense was contracted, ISO text.
    pub expense_date: String,
    /// This line item's amount, in **centavos** (R$ 1,00 = 100).
    pub contracted_amount_cents: i64,
}

/// One payment (or instalment) of a contracted expense. Built by `ingest-tse`
/// from the CSV (TSE columns in docs/columns.md and in `PaymentCsvRow`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CampaignExpensePayment {
    pub election_code: u32,
    pub round_number: u8,
    pub accounts_report_id: u64,
    pub accounts_report_type: String,
    pub state_abbreviation: String,
    pub document_type: Option<String>,
    /// Where the money came from: public campaign fund (FEFC), party fund, other resources.
    pub funding_source_code: Option<u32>,
    pub funding_source: Option<String>,
    /// `Financeiro` (money) or an estimated value (goods and services donated).
    pub payment_nature: Option<String>,
    /// `PIX`, `Boleto de cobrança`, `Débito em conta`...
    pub payment_method: Option<String>,
    /// The expense paid: joins with [`CampaignExpense::expense_id`].
    pub expense_id: u64,
    /// This payment; unique.
    pub payment_id: u64,
    /// ISO text (`2026-09-01`).
    pub payment_date: String,
    /// In **centavos**.
    pub paid_amount_cents: i64,
}
