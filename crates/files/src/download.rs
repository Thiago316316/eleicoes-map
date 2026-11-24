//! Downloading files safely. Each defence is tagged with the risk it
//! addresses in docs/security_risc_to_evaluate.md.
//!
//! Next to each ZIP we keep `<file>.zip.meta.json` with its URL, SHA-256, size
//! and the server's `ETag` / `Last-Modified`. On every run we:
//! 1. check that the local ZIP still has the recorded SHA-256 (#6);
//! 2. ask the server "changed since this ETag?" (#7). A `304 Not Modified`
//!    means we keep the local copy; a `200` means we download the new version.

use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::safe_fs;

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

    // #6: only trust the local copy if it still matches what we recorded.
    let local = load_verified(root, destination, &record_path, url)?;

    let agent = agent();
    let mut request = agent.get(url);
    // #7: conditional request, so an updated file is not silently ignored.
    if let Some(record) = &local {
        if let Some(etag) = &record.etag {
            request = request.header("If-None-Match", etag);
        }
        if let Some(last_modified) = &record.last_modified {
            request = request.header("If-Modified-Since", last_modified);
        }
    }

    println!("checking {url}");
    let response = request.call().with_context(|| format!("GET {url}"))?;
    let status = response.status().as_u16();
    match (status, local) {
        (304, Some(record)) => {
            println!(
                "unchanged on server, using verified local copy {}",
                destination.display()
            );
            Ok((Outcome::Unchanged, record))
        }
        (200, _) => {
            let record = save_body(root, url, destination, response)?;
            safe_fs::write_atomic(root, &record_path, &serde_json::to_vec_pretty(&record)?)?;
            println!(
                "saved {} ({:.1} MB, sha256 {})",
                destination.display(),
                record.bytes as f64 / 1e6,
                &record.sha256[..16]
            );
            Ok((Outcome::Downloaded, record))
        }
        // #2: redirects are not followed; we stop and say where it pointed.
        (300..=399, _) => {
            let location = header(&response, "location").unwrap_or_default();
            bail!("GET {url}: server answered {status} redirect to {location:?}; refusing to follow it")
        }
        (other_status, _) => bail!("GET {url}: unexpected HTTP status {other_status}"),
    }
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

/// Streams the body to `<destination>.part` with size limits and hashing, checks
/// that it's a ZIP, then renames it into place.
fn save_body(
    root: &Path,
    url: &str,
    destination: &Path,
    response: ureq::http::Response<ureq::Body>,
) -> Result<DownloadRecord> {
    let etag = header(&response, "etag");
    let last_modified = header(&response, "last-modified");
    let expected_length = header(&response, "content-length")
        .map(|value| value.parse::<u64>())
        .transpose()
        .context("invalid Content-Length header")?;

    // #3: refuse early if the server announces something too big...
    if let Some(length) = expected_length {
        ensure!(
            length <= MAX_DOWNLOAD_BYTES,
            "{url} is {length} bytes, above the {MAX_DOWNLOAD_BYTES} limit"
        );
    }

    let part = safe_fs::part_path(destination);
    let mut part_file = HashingWriter::new(safe_fs::create_fresh(root, &part)?);
    // ...and stop reading if it sends more than the limit anyway.
    let mut body = response
        .into_body()
        .into_with_config()
        .limit(MAX_DOWNLOAD_BYTES)
        .reader();
    io::copy(&mut body, &mut part_file).with_context(|| format!("downloading {url}"))?;
    let (writer, sha256, bytes) = part_file.finish();
    safe_fs::finish(writer, &part)?;

    // #3: a connection cut short must not pass as a complete file.
    if let Some(length) = expected_length {
        ensure!(
            bytes == length,
            "{url}: got {bytes} bytes but Content-Length said {length}"
        );
    }
    // Catch an HTML error page or garbage before it replaces a good file.
    zip::ZipArchive::new(File::open(&part)?).with_context(|| format!("{url} did not return a valid ZIP"))?;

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

/// Returns the recorded metadata only if `destination` exists and still has the
/// recorded size and SHA-256. Anything else means "download again".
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
    let record: DownloadRecord = match std::fs::read(record_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    {
        Some(record) => record,
        None => {
            println!(
                "no valid {} for the local ZIP; downloading again",
                record_path.display()
            );
            return Ok(None);
        }
    };
    if record.url != url {
        println!("local ZIP came from another URL; downloading again");
        return Ok(None);
    }
    let (sha256, bytes) = sha256_file(destination)?;
    if sha256 != record.sha256 || bytes != record.bytes {
        println!(
            "WARNING: {} changed on disk since download; downloading again",
            destination.display()
        );
        return Ok(None);
    }
    Ok(Some(record))
}

/// `foo.zip` -> `foo.zip.meta.json` (the file name kept from before the
/// renaming, so existing downloads are still recognised).
fn record_path(destination: &Path) -> PathBuf {
    let mut path = destination.as_os_str().to_owned();
    path.push(".meta.json");
    path.into()
}

pub(crate) fn header(response: &ureq::http::Response<ureq::Body>, name: &str) -> Option<String> {
    response.headers().get(name)?.to_str().ok().map(str::to_owned)
}

fn sha256_file(path: &Path) -> Result<(String, u64)> {
    let mut file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut hashing = HashingWriter::new(io::sink());
    io::copy(&mut file, &mut hashing).with_context(|| format!("reading {}", path.display()))?;
    let (_, sha256, bytes) = hashing.finish();
    Ok((sha256, bytes))
}

/// A writer that passes bytes through while computing their SHA-256 and count.
struct HashingWriter<Inner> {
    inner: Inner,
    hasher: Sha256,
    bytes: u64,
}

impl<Inner: Write> HashingWriter<Inner> {
    fn new(inner: Inner) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
            bytes: 0,
        }
    }

    /// Returns the inner writer, the hex SHA-256 and the byte count.
    fn finish(self) -> (Inner, String, u64) {
        let hex = self
            .hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        (self.inner, hex, self.bytes)
    }
}

impl<Inner: Write> Write for HashingWriter<Inner> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(bytes)?;
        self.hasher.update(&bytes[..written]);
        self.bytes += written as u64;
        Ok(written)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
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

    #[test]
    fn sha256_matches_known_value() {
        let mut hashing = HashingWriter::new(io::sink());
        hashing.write_all(b"abc").unwrap();
        let (_, hex, bytes) = hashing.finish();
        assert_eq!(bytes, 3);
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
