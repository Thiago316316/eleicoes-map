//! Tests of `site_settings.rs`: the HTTP date, and the TSE's day read from a download record. The whole
//! file is checked by `main`'s tests (`step_13c_writes_the_settings`).
#![allow(clippy::disallowed_methods)] // the test writes a download record in a temporary folder

use super::*;

#[test]
fn an_http_date_becomes_its_day() {
    assert_eq!(
        http_date_day("Thu, 10 Dec 2026 11:35:34 GMT").as_deref(),
        Some("2026-12-10")
    );
    assert_eq!(
        http_date_day("Mon, 2 Mar 2026 00:00:00 GMT").as_deref(),
        Some("2026-03-02")
    );
    for not_a_date in [
        "",
        "Thu, 10 Dez 2026 11:35:34 GMT",
        "Thu, dez Dec 2026",
        "10 Dec 2026",
    ] {
        assert_eq!(http_date_day(not_a_date), None, "{not_a_date}");
    }
}

#[test]
fn the_tse_day_comes_from_the_votes_download_record() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    assert_eq!(tse_date(&root), None);
    let record_path = root.join(TSE_VOTES_RECORD);
    std::fs::create_dir_all(record_path.parent().unwrap()).unwrap();
    let record = r#"{"url":"https://cdn.tse.jus.br/x.zip","sha256":"00","bytes":1,"etag":null,
        "last_modified":"Thu, 10 Dec 2026 11:35:34 GMT","downloaded_at_unix":1796914307}"#;
    std::fs::write(&record_path, record).unwrap();
    assert_eq!(tse_date(&root).as_deref(), Some("2026-12-10"));
}
