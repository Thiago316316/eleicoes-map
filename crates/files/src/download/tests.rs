//! Tests of `download.rs` and its parts, with the server's answers built in memory: only
//! [`fetch`] and [`ask_if_changed`] really go to the internet, and they are not tested here.
#![allow(clippy::disallowed_methods)] // tests build fixtures in temporary folders

use std::fs::{self, File};
use std::io::{self, Write};

use ureq::Body;
use ureq::http::Response;
use zip::write::SimpleFileOptions;

use super::hashing::{HashingWriter, sha256_file};
use super::save_body::{check_announced_length, check_is_zip, check_received_length};
use super::*;

const URL: &str = "https://cdn.tse.jus.br/estatistica/x.zip";

fn temporary_root() -> (tempfile::TempDir, PathBuf) {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    (temporary_folder, root)
}

/// A small ZIP with one CSV in it.
fn zip_bytes() -> Vec<u8> {
    let mut zip_writer = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
    zip_writer
        .start_file("x_BRASIL.csv", SimpleFileOptions::default())
        .unwrap();
    zip_writer.write_all(b"a;b\n1;2\n").unwrap();
    zip_writer.finish().unwrap().into_inner()
}

/// A server answer with this status, headers and body.
fn answer(status: u16, headers: &[(&str, &str)], body: &[u8]) -> Response<Body> {
    let mut builder = Response::builder().status(status);
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    builder.body(Body::builder().data(body.to_vec())).unwrap()
}

#[test]
fn only_https_urls_on_the_allowed_host_pass() {
    const TSE_HOST: &str = "cdn.tse.jus.br";
    assert!(check_url(TSE_HOST, "https://cdn.tse.jus.br/estatistica/x.zip").is_ok());
    assert!(check_url(TSE_HOST, "http://cdn.tse.jus.br/estatistica/x.zip").is_err());
    assert!(check_url(TSE_HOST, "https://cdn.tse.jus.br.evil.com/x.zip").is_err());
    assert!(check_url(TSE_HOST, "https://evil.com/cdn.tse.jus.br/x.zip").is_err());
    assert!(check_url(TSE_HOST, "https://cdn.tse.jus.br@evil.com/x.zip").is_err());
    assert!(check_url(TSE_HOST, "https://cdn.tse.jus.br:8443/x.zip").is_err());
}

/// Saves `x.zip` (with an ETag) as the server's `200` answer; returns its path and record.
fn save_first_version(root: &Path) -> (PathBuf, DownloadRecord) {
    let destination = root.join("tse/x.zip");
    fs::create_dir_all(root.join("tse")).unwrap();
    let body = zip_bytes();
    let length = body.len().to_string();
    let headers = [("etag", "\"v1\""), ("content-length", length.as_str())];
    let response = answer(200, &headers, &body);
    let (outcome, record) = use_the_answer(
        root,
        URL,
        &destination,
        &record_path(&destination),
        response,
        None,
    )
    .unwrap();
    assert_eq!(outcome, Outcome::Downloaded);
    assert_eq!(
        (record.bytes, record.etag.as_deref()),
        (body.len() as u64, Some("\"v1\""))
    );
    (destination, record)
}

#[test]
fn a_new_version_is_saved_with_its_record_then_kept_while_unchanged() {
    let (_temporary_folder, root) = temporary_root();
    let (destination, record) = save_first_version(&root);
    let record_path = record_path(&destination);
    assert!(record_path.ends_with("x.zip.meta.json"));
    assert!(!safe_fs::part_path(&destination).exists());
    // Next run: the local copy still matches its record, and the server says 304.
    let local = load_verified(&root, &destination, &record_path, URL).unwrap();
    assert_eq!(
        local.as_ref().map(|saved| saved.sha256.as_str()),
        Some(record.sha256.as_str())
    );
    let unchanged = answer(304, &[], b"");
    let (outcome, _) = use_the_answer(&root, URL, &destination, &record_path, unchanged, local).unwrap();
    assert_eq!(outcome, Outcome::Unchanged);
}

#[test]
fn a_missing_file_or_record_means_downloading_again() {
    let (_temporary_folder, root) = temporary_root();
    let destination = root.join("x.zip");
    let record_path = record_path(&destination);
    assert!(
        load_verified(&root, &destination, &record_path, URL)
            .unwrap()
            .is_none()
    );
    fs::write(&destination, zip_bytes()).unwrap();
    fs::write(&record_path, "not json").unwrap();
    assert!(read_record(&record_path).is_none());
    assert!(
        load_verified(&root, &destination, &record_path, URL)
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_record_of_another_url_or_another_file_means_downloading_again() {
    let (_temporary_folder, root) = temporary_root();
    let (destination, mut record) = save_first_version(&root);
    let record_path = record_path(&destination);
    record.url = "https://cdn.tse.jus.br/other.zip".into();
    fs::write(&record_path, serde_json::to_vec(&record).unwrap()).unwrap();
    assert!(
        load_verified(&root, &destination, &record_path, URL)
            .unwrap()
            .is_none()
    );
    record.url = URL.into();
    record.sha256 = "0".repeat(64);
    fs::write(&record_path, serde_json::to_vec(&record).unwrap()).unwrap();
    assert!(
        load_verified(&root, &destination, &record_path, URL)
            .unwrap()
            .is_none()
    );
}

#[test]
fn redirects_and_unexpected_statuses_are_refused() {
    let (_temporary_folder, root) = temporary_root();
    let destination = root.join("x.zip");
    let record_path = record_path(&destination);
    let redirect = answer(302, &[("location", "https://evil.example/x.zip")], b"");
    let error = use_the_answer(&root, URL, &destination, &record_path, redirect, None).unwrap_err();
    assert!(error.to_string().contains("evil.example"), "{error}");
    let server_error = answer(500, &[], b"");
    assert!(use_the_answer(&root, URL, &destination, &record_path, server_error, None).is_err());
    // 304 without a local copy to keep is not an answer we expect either.
    let unchanged = answer(304, &[], b"");
    assert!(use_the_answer(&root, URL, &destination, &record_path, unchanged, None).is_err());
}

#[test]
fn an_html_error_page_never_becomes_the_zip() {
    let (_temporary_folder, root) = temporary_root();
    let destination = root.join("x.zip");
    let html = answer(200, &[], b"<html>error</html>");
    assert!(use_the_answer(&root, URL, &destination, &record_path(&destination), html, None).is_err());
    assert!(!destination.exists());
}

#[test]
fn sizes_are_checked_before_and_after_reading() {
    let too_big = (MAX_DOWNLOAD_BYTES + 1).to_string();
    assert!(check_announced_length(URL, &answer(200, &[("content-length", too_big.as_str())], b"")).is_err());
    assert!(check_announced_length(URL, &answer(200, &[("content-length", "ten")], b"")).is_err());
    assert_eq!(check_announced_length(URL, &answer(200, &[], b"")).unwrap(), None);
    assert!(check_received_length(URL, 9, Some(10)).is_err());
    assert!(check_received_length(URL, 10, Some(10)).is_ok());
    assert!(check_received_length(URL, 10, None).is_ok());
}

#[test]
fn headers_files_and_the_client_settings() {
    let response = answer(200, &[("etag", "\"v2\"")], b"");
    assert_eq!(header(&response, "etag").as_deref(), Some("\"v2\""));
    assert_eq!(header(&response, "last-modified"), None);
    let (_temporary_folder, root) = temporary_root();
    let not_a_zip = root.join("x.zip.part");
    fs::write(&not_a_zip, b"plain text").unwrap();
    assert!(check_is_zip(URL, &not_a_zip).is_err());
    assert!(sha256_file(&root.join("missing.zip")).is_err());
    // The client is built with our settings (no request is made).
    let _client = agent();
    let mut hashing = HashingWriter::new(File::create(root.join("hashed")).unwrap());
    hashing.write_all(b"abc").unwrap();
    hashing.flush().unwrap();
}
