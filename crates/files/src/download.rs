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
pub struct Meta {
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    /// When we downloaded it (seconds since 1970-01-01 UTC).
    pub downloaded_at_unix: u64,
}

/// Makes sure `dest` holds the current version of `url`. `root` is the data
/// folder; nothing is written outside it.
///
/// `allowed_host` is the only host `url` may point to (#1, #2), e.g.
/// `"cdn.tse.jus.br"`. It is `&'static str` on purpose: it has to be a constant
/// written in the code, so it can't come from a downloaded file.
pub fn fetch(root: &Path, allowed_host: &'static str, url: &str, dest: &Path) -> Result<(Outcome, Meta)> {
    check_url(allowed_host, url)?;
    let meta_path = meta_path(dest);
    if let Some(parent) = dest.parent() {
        safe_fs::create_dir_all(root, parent)?;
    }

    // #6: only trust the local copy if it still matches what we recorded.
    let local = load_verified(root, dest, &meta_path, url)?;

    let agent = agent();
    let mut request = agent.get(url);
    // #7: conditional request, so an updated file is not silently ignored.
    if let Some(m) = &local {
        if let Some(etag) = &m.etag {
            request = request.header("If-None-Match", etag);
        }
        if let Some(lm) = &m.last_modified {
            request = request.header("If-Modified-Since", lm);
        }
    }

    println!("checking {url}");
    let response = request.call().with_context(|| format!("GET {url}"))?;
    let status = response.status().as_u16();
    match (status, local) {
        (304, Some(meta)) => {
            println!(
                "unchanged on server, using verified local copy {}",
                dest.display()
            );
            Ok((Outcome::Unchanged, meta))
        }
        (200, _) => {
            let meta = save_body(root, url, dest, response)?;
            safe_fs::write_atomic(root, &meta_path, &serde_json::to_vec_pretty(&meta)?)?;
            println!(
                "saved {} ({:.1} MB, sha256 {})",
                dest.display(),
                meta.bytes as f64 / 1e6,
                &meta.sha256[..16]
            );
            Ok((Outcome::Downloaded, meta))
        }
        // #2: redirects are not followed; we stop and say where it pointed.
        (300..=399, _) => {
            let to = header(&response, "location").unwrap_or_default();
            bail!("GET {url}: server answered {status} redirect to {to:?}; refusing to follow it")
        }
        (s, _) => bail!("GET {url}: unexpected HTTP status {s}"),
    }
}

/// #1/#2: only `https://<allowed_host>/...` on the default port.
fn check_url(allowed_host: &str, url: &str) -> Result<()> {
    let uri: ureq::http::Uri = url.parse().with_context(|| format!("invalid URL {url:?}"))?;
    ensure!(uri.scheme_str() == Some("https"), "refusing non-HTTPS URL {url}");
    ensure!(
        uri.host() == Some(allowed_host),
        "refusing URL outside {allowed_host}: {url}"
    );
    ensure!(uri.port().is_none(), "refusing URL with explicit port: {url}");
    Ok(())
}

/// HTTP client settings (#2, #4).
fn agent() -> ureq::Agent {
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

/// Streams the body to `<dest>.part` with size limits and hashing, checks
/// that it's a ZIP, then renames it into place.
fn save_body(
    root: &Path,
    url: &str,
    dest: &Path,
    response: ureq::http::Response<ureq::Body>,
) -> Result<Meta> {
    let etag = header(&response, "etag");
    let last_modified = header(&response, "last-modified");
    let expected_len = header(&response, "content-length")
        .map(|v| v.parse::<u64>())
        .transpose()
        .context("invalid Content-Length header")?;

    // #3: refuse early if the server announces something too big...
    if let Some(len) = expected_len {
        ensure!(
            len <= MAX_DOWNLOAD_BYTES,
            "{url} is {len} bytes, above the {MAX_DOWNLOAD_BYTES} limit"
        );
    }

    let part = safe_fs::part_path(dest);
    let mut out = HashingWriter::new(safe_fs::create_fresh(root, &part)?);
    // ...and stop reading if it sends more than the limit anyway.
    let mut body = response
        .into_body()
        .into_with_config()
        .limit(MAX_DOWNLOAD_BYTES)
        .reader();
    io::copy(&mut body, &mut out).with_context(|| format!("downloading {url}"))?;
    let (writer, sha256, bytes) = out.finish();
    safe_fs::finish(writer, &part)?;

    // #3: a connection cut short must not pass as a complete file.
    if let Some(len) = expected_len {
        ensure!(
            bytes == len,
            "{url}: got {bytes} bytes but Content-Length said {len}"
        );
    }
    // Catch an HTML error page or garbage before it replaces a good file.
    zip::ZipArchive::new(File::open(&part)?).with_context(|| format!("{url} did not return a valid ZIP"))?;

    safe_fs::rename(root, &part, dest)?;
    Ok(Meta {
        url: url.to_owned(),
        sha256,
        bytes,
        etag,
        last_modified,
        downloaded_at_unix: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
    })
}

/// Returns the recorded metadata only if `dest` exists and still has the
/// recorded size and SHA-256. Anything else means "download again".
fn load_verified(root: &Path, dest: &Path, meta_path: &Path, url: &str) -> Result<Option<Meta>> {
    safe_fs::ensure_no_symlinks(root, dest)?;
    safe_fs::ensure_no_symlinks(root, meta_path)?;
    if !dest.exists() {
        return Ok(None);
    }
    let meta: Meta = match std::fs::read(meta_path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
    {
        Some(m) => m,
        None => {
            println!(
                "no valid {} for the local ZIP; downloading again",
                meta_path.display()
            );
            return Ok(None);
        }
    };
    if meta.url != url {
        println!("local ZIP came from another URL; downloading again");
        return Ok(None);
    }
    let (sha256, bytes) = sha256_file(dest)?;
    if sha256 != meta.sha256 || bytes != meta.bytes {
        println!(
            "WARNING: {} changed on disk since download; downloading again",
            dest.display()
        );
        return Ok(None);
    }
    Ok(Some(meta))
}

/// `foo.zip` -> `foo.zip.meta.json`
fn meta_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".meta.json");
    s.into()
}

fn header(response: &ureq::http::Response<ureq::Body>, name: &str) -> Option<String> {
    response.headers().get(name)?.to_str().ok().map(str::to_owned)
}

fn sha256_file(path: &Path) -> Result<(String, u64)> {
    let mut file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut hashing = HashingWriter::new(io::sink());
    io::copy(&mut file, &mut hashing).with_context(|| format!("reading {}", path.display()))?;
    let (_, sha, bytes) = hashing.finish();
    Ok((sha, bytes))
}

/// A writer that passes bytes through while computing their SHA-256 and count.
struct HashingWriter<W> {
    inner: W,
    hasher: Sha256,
    bytes: u64,
}

impl<W: Write> HashingWriter<W> {
    fn new(inner: W) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
            bytes: 0,
        }
    }

    /// Returns the inner writer, the hex SHA-256 and the byte count.
    fn finish(self) -> (W, String, u64) {
        let hex = self
            .hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        (self.inner, hex, self.bytes)
    }
}

impl<W: Write> Write for HashingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.hasher.update(&buf[..n]);
        self.bytes += n as u64;
        Ok(n)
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
        const TSE: &str = "cdn.tse.jus.br";
        assert!(check_url(TSE, "https://cdn.tse.jus.br/estatistica/x.zip").is_ok());
        assert!(check_url(TSE, "http://cdn.tse.jus.br/estatistica/x.zip").is_err());
        assert!(check_url(TSE, "https://cdn.tse.jus.br.evil.com/x.zip").is_err());
        assert!(check_url(TSE, "https://evil.com/cdn.tse.jus.br/x.zip").is_err());
        assert!(check_url(TSE, "https://cdn.tse.jus.br@evil.com/x.zip").is_err());
        assert!(check_url(TSE, "https://cdn.tse.jus.br:8443/x.zip").is_err());
    }

    #[test]
    fn sha256_matches_known_value() {
        let mut w = HashingWriter::new(io::sink());
        w.write_all(b"abc").unwrap();
        let (_, hex, n) = w.finish();
        assert_eq!(n, 3);
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
