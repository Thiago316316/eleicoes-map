//! Downloading one file safely, and only when it changed on the server.
//!
//! # What this file does, function by function
//!
//! 1. [`fetch`]: makes sure a local ZIP holds the current version of a URL.
//!    1. [`check_url`]: only `https://<allowed host>/...` on the default port (#1, #2). Also used
//!       by `api`.
//!    2. [`record_path`]: `x.zip` → `x.zip.meta.json`, the download record kept next to it.
//!    3. [`load_verified`]: the record of the local copy, only if the copy still matches it (#6).
//!       - [`read_record`]: the saved record, if there is a valid one.
//!       - [`hashing::sha256_file`]: the SHA-256 and size of the local copy.
//!    4. [`ask_if_changed`]: the conditional `GET` ("changed since this ETag?", #7).
//!       - [`agent`]: the HTTP client settings (#2, #4). Also used by `api`.
//!    5. [`use_the_answer`]: 304 keeps the local copy, 200 saves the new one, a redirect stops.
//!       - [`save_new_version`]: saves the body and its record, and says so.
//!         - [`save_body::save_body`]: the body → the ZIP, through a `.part` file (size limits,
//!           hash, ZIP check).
//!           - [`header`]: one response header as text. Also used by `api`.
//!       - [`redirect_error`]: the error for a 3xx, saying where it pointed (#2). Also used by
//!         `api`.
//!
//! # The download record
//!
//! Next to each ZIP we keep `<file>.zip.meta.json` with its URL, SHA-256, size and the server's
//! `ETag` / `Last-Modified`. On every run we check that the local ZIP still has the recorded
//! SHA-256 (#6), then ask the server "changed since this ETag?" (#7): a `304 Not Modified` keeps
//! the local copy, a `200` brings the new version. Each defence is tagged with its risk in
//! docs/security_risc_to_evaluate.md.

mod hashing;
mod save_body;

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail, ensure};
use serde::{Deserialize, Serialize};
use ureq::Body;
use ureq::http::Response;

use crate::safe_fs;
use save_body::save_body;

/// Largest download we accept (#3). The biggest legitimate TSE files
/// (`votacao_secao`) are a few hundred MB.
pub const MAX_DOWNLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024; // 2 GiB

/// What happened to the local copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The server said the file has not changed; the verified local copy is kept.
    Unchanged,
    /// A new or updated file was downloaded.
    Downloaded,
}

/// Saved next to each ZIP as `<file>.zip.meta.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    /// When we downloaded it (seconds since 1970-01-01 UTC).
    pub downloaded_at_unix: u64,
}

/// Makes sure `destination` holds the current version of `url`. `root` is the data
/// folder; nothing is written outside it.
///
/// `allowed_host` is the only host `url` may point to (#1, #2), e.g.
/// `"cdn.tse.jus.br"`. It is `&'static str` on purpose: it has to be a constant
/// written in the code, so it can't come from a downloaded file.
pub fn fetch(
    root: &Path,
    allowed_host: &'static str,
    url: &str,
    destination: &Path,
) -> Result<(Outcome, DownloadRecord)> {
    check_url(allowed_host, url)?;
    let record_path = record_path(destination);
    if let Some(parent) = destination.parent() {
        safe_fs::create_dir_all(root, parent)?;
    }
    let local = load_verified(root, destination, &record_path, url)?;
    let response = ask_if_changed(url, local.as_ref())?;
    use_the_answer(root, url, destination, &record_path, response, local)
}

/// #1/#2: only `https://<allowed_host>/...` on the default port.
pub(crate) fn check_url(allowed_host: &str, url: &str) -> Result<()> {
    let parsed: ureq::http::Uri = url.parse().with_context(|| format!("invalid URL {url:?}"))?;
    ensure!(
        parsed.scheme_str() == Some("https"),
        "refusing non-HTTPS URL {url}"
    );
    ensure!(
        parsed.host() == Some(allowed_host),
        "refusing URL outside {allowed_host}: {url}"
    );
    ensure!(parsed.port().is_none(), "refusing URL with explicit port: {url}");
    Ok(())
}

/// `foo.zip` -> `foo.zip.meta.json` (the file name kept from before the
/// renaming, so existing downloads are still recognised).
fn record_path(destination: &Path) -> PathBuf {
    let mut path = destination.as_os_str().to_owned();
    path.push(".meta.json");
    path.into()
}

/// #6: returns the recorded metadata only if `destination` exists and still has the
/// recorded URL, size and SHA-256. Anything else means "download again".
fn load_verified(
    root: &Path,
    destination: &Path,
    record_path: &Path,
    url: &str,
) -> Result<Option<DownloadRecord>> {
    safe_fs::ensure_no_symlinks(root, destination)?;
    safe_fs::ensure_no_symlinks(root, record_path)?;
    if !destination.exists() {
        return Ok(None);
    }
    let Some(record) = read_record(record_path) else {
        println!(
            "no valid {} for the local ZIP; downloading again",
            record_path.display()
        );
        return Ok(None);
    };
    if record.url != url {
        println!("local ZIP came from another URL; downloading again");
        return Ok(None);
    }
    let (sha256, bytes) = hashing::sha256_file(destination)?;
    if sha256 != record.sha256 || bytes != record.bytes {
        println!(
            "WARNING: {} changed on disk since download; downloading again",
            destination.display()
        );
        return Ok(None);
    }
    Ok(Some(record))
}

/// The saved download record; `None` if it is missing or not valid JSON.
fn read_record(record_path: &Path) -> Option<DownloadRecord> {
    std::fs::read(record_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
}

/// #7: `GET url`, sending the local copy's `ETag` / `Last-Modified` so an unchanged file
/// comes back as a short `304` and an updated one is never silently ignored.
fn ask_if_changed(url: &str, local: Option<&DownloadRecord>) -> Result<Response<Body>> {
    let mut request = agent().get(url);
    if let Some(record) = local {
        if let Some(etag) = &record.etag {
            request = request.header("If-None-Match", etag);
        }
        if let Some(last_modified) = &record.last_modified {
            request = request.header("If-Modified-Since", last_modified);
        }
    }
    println!("checking {url}");
    request.call().with_context(|| format!("GET {url}"))
}

/// HTTP client settings (#2, #4).
pub(crate) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        // Don't follow redirects at all: the files are served directly, so a
        // redirect is unexpected and gets reported instead of followed.
        .max_redirects(0)
        // Let us see 304/3xx/4xx ourselves instead of turning them into errors.
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        // Upper bound for the whole request, including a large body.
        .timeout_global(Some(Duration::from_secs(60 * 60)))
        .build()
        .new_agent()
}

/// What the server's answer means for the local copy: kept (304), replaced (200), or an error.
fn use_the_answer(
    root: &Path,
    url: &str,
    destination: &Path,
    record_path: &Path,
    response: Response<Body>,
    local: Option<DownloadRecord>,
) -> Result<(Outcome, DownloadRecord)> {
    let status = response.status().as_u16();
    match (status, local) {
        (304, Some(record)) => {
            println!(
                "unchanged on server, using verified local copy {}",
                destination.display()
            );
            Ok((Outcome::Unchanged, record))
        }
        (200, _) => save_new_version(root, url, destination, record_path, response),
        // #2: redirects are not followed; we stop and say where it pointed.
        (300..=399, _) => Err(redirect_error(url, status, &response)),
        (other_status, _) => bail!("GET {url}: unexpected HTTP status {other_status}"),
    }
}

/// Saves the new version and its record, and prints its size and hash.
fn save_new_version(
    root: &Path,
    url: &str,
    destination: &Path,
    record_path: &Path,
    response: Response<Body>,
) -> Result<(Outcome, DownloadRecord)> {
    let record = save_body(root, url, destination, response)?;
    safe_fs::write_atomic(root, record_path, &serde_json::to_vec_pretty(&record)?)?;
    println!(
        "saved {} ({:.1} MB, sha256 {})",
        destination.display(),
        record.bytes as f64 / 1e6,
        &record.sha256[..16]
    );
    Ok((Outcome::Downloaded, record))
}

/// One response header as text (`None` if missing or not text).
pub(crate) fn header(response: &Response<Body>, name: &str) -> Option<String> {
    response.headers().get(name)?.to_str().ok().map(str::to_owned)
}

/// #2: the error for a redirect, which is never followed, saying where it pointed.
pub(crate) fn redirect_error(url: &str, status: u16, response: &Response<Body>) -> anyhow::Error {
    let location = header(response, "location").unwrap_or_default();
    anyhow!("GET {url}: server answered {status} redirect to {location:?}; refusing to follow it")
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
