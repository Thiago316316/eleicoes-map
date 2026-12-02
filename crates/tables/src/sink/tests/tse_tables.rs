//! The TSE tables read back equal: enums stored as text, centavos, ISO dates, `None`s.
//!
//! # What this file does, function by function
//!
//! Example rows, one per table: [`example_expense`], [`example_payment`], [`example_candidate`].
//! The tests write them with `write_and_read_back` (see `sink/tests.rs`).

use crate::tse::{CampaignExpense, CampaignExpensePayment, Candidate, InstagramUsername, UsernameSource};

use super::{temporary_root, write_and_read_back};

/// The other direction: what `read` gives back is what was pushed,
/// including enums stored as text (`UsernameSource`).
#[test]
fn usernames_read_back_equal() {
    let (_temporary_folder, root) = temporary_root();
    let rows = vec![
        InstagramUsername {
            candidate_id: 280002554490,
            state_abbreviation: "SP".into(),
            username: "ana".into(),
            source: UsernameSource::BareAt,
            declared_link_order: 2,
        },
        InstagramUsername {
            candidate_id: 1,
            state_abbreviation: "BR".into(),
            username: "bia".into(),
            source: UsernameSource::Link,
            declared_link_order: 1,
        },
    ];
    assert_eq!(write_and_read_back(&root, &rows), rows);
    assert!(
        root.join("processed/tse/instagram_usernames_2026.parquet")
            .exists()
    );
}

/// The finance tables: centavos as i64, ISO dates as text, `None` suppliers.
/// (A first version deserialized TSE dates inside the table struct, and the
/// schema step failed: tables must hold plain, already-converted values.)
#[test]
fn campaign_finance_reads_back_equal() {
    let (_temporary_folder, root) = temporary_root();
    let expenses = vec![example_expense()];
    let payments = vec![example_payment()];
    assert_eq!(write_and_read_back(&root, &expenses), expenses);
    assert_eq!(write_and_read_back(&root, &payments), payments);
}

/// `Candidate` has `None`s and the `null_code` columns (stored as BIGINT).
#[test]
fn candidate_reads_back_with_nulls() {
    let (_temporary_folder, root) = temporary_root();
    let read_back = write_and_read_back(&root, &[example_candidate()]);
    assert_eq!(read_back.len(), 1);
    let first = &read_back[0];
    assert_eq!(
        (first.federation_number, first.round_result_code),
        (Some(100), None)
    );
    assert_eq!(
        (first.social_name.as_deref(), first.electoral_unit_name.as_str()),
        (None, "SÃO PAULO")
    );
    assert!(first.elected);
}

/// A boosted-content expense paid to Facebook, with some supplier fields empty.
fn example_expense() -> CampaignExpense {
    CampaignExpense {
        election_code: 6257,
        round_number: 2,
        accounts_report_id: 6_814_470_782,
        accounts_report_type: "Final".into(),
        accounts_report_date: "2026-11-03".into(),
        state_abbreviation: "BR".into(),
        office_code: 1,
        candidate_id: 280_002_553_884,
        campaign_cnpj: "68236976000100".into(),
        supplier_type: Some("PESSOA JURÍDICA".into()),
        supplier_activity_code: None,
        supplier_activity_name: None,
        supplier_cnpj: Some("13347016000117".into()),
        supplier_name: Some("FACEBOOK SERVICOS ONLINE DO BRASIL LTDA.".into()),
        supplier_registered_name: None,
        supplier_candidate_id: None,
        document_type: Some("Nota Fiscal".into()),
        expense_category_code: 20_420_000,
        expense_category: "Despesa com Impulsionamento de Conteúdos".into(),
        expense_id: 79_870_418,
        expense_date: "2026-08-25".into(),
        contracted_amount_cents: 7_500_000,
    }
}

/// A payment with a negative amount (a refund) and no document type.
fn example_payment() -> CampaignExpensePayment {
    CampaignExpensePayment {
        election_code: 6257,
        round_number: 2,
        accounts_report_id: 6_814_470_782,
        accounts_report_type: "Final".into(),
        state_abbreviation: "BR".into(),
        document_type: None,
        funding_source_code: Some(2),
        funding_source: Some("Fundo Especial de Financiamento de Campanha".into()),
        payment_nature: Some("Financeiro".into()),
        payment_method: Some("PIX".into()),
        expense_id: 79_870_418,
        payment_id: 61_056_168,
        payment_date: "2026-09-01".into(),
        paid_amount_cents: -2_800,
    }
}

/// A candidate with no social name, a federation number and no round result yet.
fn example_candidate() -> Candidate {
    Candidate {
        election_year: 2026,
        round_number: 1,
        election_code: 6259,
        state_abbreviation: "SP".into(),
        electoral_unit_abbreviation: "SP".into(),
        electoral_unit_name: "SÃO PAULO".into(),
        office_code: 6,
        office_name: "DEPUTADO FEDERAL".into(),
        candidate_id: 250002538911,
        ballot_number: 4510,
        candidate_name: "ANA".into(),
        ballot_name: "ANA".into(),
        social_name: None,
        party_number: 45,
        party_abbreviation: "PSDB".into(),
        party_name: "PSDB".into(),
        federation_number: Some(100),
        federation_abbreviation: None,
        gender: "FEMININO".into(),
        education_level: "SUPERIOR COMPLETO".into(),
        occupation: "ADVOGADO".into(),
        round_result_code: None,
        round_result: None,
        elected: true,
    }
}
