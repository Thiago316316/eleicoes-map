//! Tests of [`super`]: the CSVs, the amounts, and the names of the Report's files.

use super::*;

#[test]
fn reads_the_advertisers_csv_with_its_bom() {
    let bytes = "\u{FEFF}Page ID,Page name,Disclaimer,Amount spent (BRL),Number of ads in Library\n\
                 156951837773645,Flavio Bolsonaro,\"ELEIÇÃO 2026 FLAVIO NANTES BOLSONARO, PRESIDENTE\",16848581,1275\n\
                 1,Ana,Ana,≤100,2\n";
    let rows: Vec<AdvertiserCsvRow> = rows_from(bytes.as_bytes()).collect::<Result<_>>().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].page_id, 156_951_837_773_645);
    assert_eq!(
        rows[0].disclaimer,
        "ELEIÇÃO 2026 FLAVIO NANTES BOLSONARO, PRESIDENTE"
    );
    assert_eq!(rows[1].amount_spent, "≤100");
    assert_eq!(rows[1].ad_count, 2);
}

#[test]
fn amounts_become_ranges() {
    assert_eq!(
        spend_range("16848581").unwrap(),
        SpendRange {
            lower_reais: 16_848_581,
            upper_reais: 16_848_581
        }
    );
    assert_eq!(
        spend_range("≤100").unwrap(),
        SpendRange {
            lower_reais: 0,
            upper_reais: 100
        }
    );
    for unexpected in ["", "1.000", "R$ 5", "≤", "-3", "100+"] {
        assert!(spend_range(unexpected).is_err(), "{unexpected:?}");
    }
}

#[test]
fn report_names_give_the_date() {
    assert_eq!(
        report_date_in("FacebookAdLibraryReport_2026-11-17_BR_lifelong.zip"),
        Some("2026-11-17")
    );
    for other in [
        "FacebookAdLibraryReport_2026-11-17_BR_last_90_days.zip",
        "FacebookAdLibraryReport_2026-11-17_US_lifelong.zip",
        "FacebookAdLibraryReport_17-11-2026_BR_lifelong.zip",
        "notes.txt",
    ] {
        assert_eq!(report_date_in(other), None, "{other}");
    }
}

#[test]
fn region_files_give_the_state() {
    assert_eq!(
        state_of_region_file("FacebookAdLibraryReport_2026-11-17_BR_lifelong_São Paulo (state).csv").unwrap(),
        Some("SP")
    );
    assert_eq!(
        state_of_region_file("FacebookAdLibraryReport_2026-11-17_BR_lifelong_Unknown.csv").unwrap(),
        None
    );
    assert!(state_of_region_file("FacebookAdLibraryReport_2026-11-17_BR_lifelong_Atlantis.csv").is_err());
}
