//! Saving a `200` answer's body as the new ZIP: size-limited, hashed, checked, then renamed.
//!
//! # What this file does, function by function
//!
//! 1. [`save_body`]: the body → the ZIP, through a `.part` file, and its download record.
//!    1. [`check_announced_length`]: refuses a `Content-Length` above the limit (#3).
//!    2. [`stream_to_part_file`]: copies the body while hashing it, never past the limit.
//!    3. [`check_received_length`]: a cut connection doesn't pass as a whole file (#3).
//!    4. [`check_is_zip`]: an HTML error page never replaces a good file.

use std::fs::File;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, ensure};
use ureq::Body;
use ureq::http::Response;

use super::hashing::HashingWriter;
use super::{DownloadRecord, MAX_DOWNLOAD_BYTES, header};
use crate::safe_fs;

/// Streams the body to `<destination>.part` with size limits and hashing, checks
/// that it's a whole ZIP, then renames it into place.
pub(super) fn save_body(
    root: &Path,
    url: &str,
    destination: &Path,
    response: Response<Body>,
) -> Result<DownloadRecord> {
    let etag = header(&response, "etag");
    let last_modified = header(&response, "last-modified");
    let expected_length = check_announced_length(url, &response)?;
    let part = safe_fs::part_path(destination);
    let (sha256, bytes) = stream_to_part_file(root, url, &part, response)?;
    check_received_length(url, bytes, expected_length)?;
    check_is_zip(url, &part)?;
    safe_fs::rename(root, &part, destination)?;
    Ok(DownloadRecord {
        url: url.to_owned(),
        sha256,
        bytes,
        etag,
        last_modified,
        downloaded_at_unix: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
    })
}

/// #3: refuses early if the server announces something too big. Returns the announced size.
pub(super) fn check_announced_length(url: &str, response: &Response<Body>) -> Result<Option<u64>> {
    let expected_length = header(response, "content-length")
        .map(|value| value.parse::<u64>())
        .transpose()
        .context("invalid Content-Length header")?;
    if let Some(length) = expected_length {
        ensure!(
            length <= MAX_DOWNLOAD_BYTES,
            "{url} is {length} bytes, above the {MAX_DOWNLOAD_BYTES} limit"
        );
    }
    Ok(expected_length)
}

/// Copies the body into a fresh `part` file, hashing it, and stops reading past
/// [`MAX_DOWNLOAD_BYTES`] (#3). Returns the SHA-256 and the byte count.
fn stream_to_part_file(
    root: &Path,
    url: &str,
    part: &Path,
    response: Response<Body>,
) -> Result<(String, u64)> {
    let mut part_file = HashingWriter::new(safe_fs::create_fresh(root, part)?);
    let mut body = response
        .into_body()
        .into_with_config()
        .limit(MAX_DOWNLOAD_BYTES)
        .reader();
    io::copy(&mut body, &mut part_file).with_context(|| format!("downloading {url}"))?;
    let (writer, sha256, bytes) = part_file.finish();
    safe_fs::finish(writer, part)?;
    Ok((sha256, bytes))
}

/// #3: a connection cut short must not pass as a complete file.
pub(super) fn check_received_length(url: &str, bytes: u64, expected_length: Option<u64>) -> Result<()> {
    if let Some(length) = expected_length {
        ensure!(
            bytes == length,
            "{url}: got {bytes} bytes but Content-Length said {length}"
        );
    }
    Ok(())
}

/// Catches an HTML error page or garbage before it replaces a good file.
pub(super) fn check_is_zip(url: &str, part: &Path) -> Result<()> {
    zip::ZipArchive::new(File::open(part)?).with_context(|| format!("{url} did not return a valid ZIP"))?;
    Ok(())
}
