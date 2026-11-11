# Security risks to evaluate — downloading TSE files

Scope: the current approach in `crates/ingest-tse/src/main.rs`, which builds a URL,
downloads the ZIP with `ureq` and extracts it with `zip`.
This file only **lists** risks. Nothing here has been fixed yet. Each item needs
a decision: fix it, accept it, or rule it out.

Written: 2026-11-10. Checked against `ureq` 3.5.1 and `zip` 9.5.1 (defaults read from their source).

## Summary

| # | Risk | Likelihood | Impact | Where |
|---|---|---|---|---|
| 1 | No integrity check on the downloaded file | Low | High | `download_if_missing` |
| 2 | Redirects are followed, including to plain HTTP | Low | High | `ureq::get(...).call()` |
| 3 | No size limit on the download | Low | Medium | `io::copy` of `as_reader()` |
| 4 | No timeouts | Medium | Low | `ureq` default config |
| 5 | Zip bomb: no limit on decompressed size or file count | Low | Medium | `unzip_if_missing` |
| 6 | "Skip if on disk" trusts whatever is already there | Low | Medium | `dest.exists()` / size check |
| 7 | Stale data: a file the TSE updated is never downloaded again | High | Medium (correctness) | `dest.exists()` |
| 8 | Files are written by following symlinks already in `data/` | Very low | Medium | `File::create` |
| 9 | Paths are relative to the current directory | Medium | Low | `Path::new("data/raw/tse")` |
| 10 | Supply chain: third-party crates are not audited | Low | High | `Cargo.lock` |
| 11 | File contents are untrusted input for later steps | High | High (later) | steps 3–7 and the site |

## Details

### 1. No integrity check on the downloaded file
The only protection is HTTPS (rustls with the bundled `webpki-roots` certificates).
We don't compare a checksum, so if the CDN is compromised, misconfigured or
serves a cached wrong version, we accept the file without noticing.
- To check: does the TSE publish hashes (on the CKAN resource pages or in the ZIP)?
- Note: `zip` checks each entry's CRC32, but that only catches corruption, not tampering.

### 2. Redirects are followed, including to plain HTTP
By default `ureq` follows up to 10 redirects and `https_only` is `false`.
If `cdn.tse.jus.br` (or anything between us and it) answered with a redirect to an
`http://` URL or to another host, we would follow it silently and save the
result as if it came from the TSE.

### 3. No size limit on the download
`Body::as_reader()` has no limit (the `ureq` docs say so explicitly). A wrong or
malicious response could fill the disk. We don't compare the `Content-Length`
header with the bytes we actually received. Legitimate files are up to a few
hundred MB (`votacao_secao`).

### 4. No timeouts
The default `ureq` config sets no global, connect or read timeout. A stalled
connection blocks the run forever, which matters once this runs unattended
(cron or CI). It's more about availability than security.

### 5. Zip bomb
`unzip_if_missing` extracts every entry without limiting the total decompressed
size, the compression ratio or the number of entries. `entry.size()` is the size
the ZIP header *declares*, which can be false.
- Already handled: path traversal ("zip-slip"). `enclosed_name()` rejects `../` and absolute paths.

### 6. "Skip if on disk" trusts the local file
If a ZIP or CSV in `data/` is truncated, replaced or edited, the next run reuses
it. For extracted files we only compare sizes, so a modified CSV of the same
size is never replaced. Nothing records where a file came from or when.

### 7. Stale data (correctness more than security)
The TSE republishes files: `rede_social_candidato_2026.zip` showed
`Last-Modified: 10 Nov 2026`, after the election. Because the file is skipped
when it exists, an updated version is never downloaded, and we don't store the
`Last-Modified` or `ETag` headers to detect a change. The map could show outdated
results while looking authoritative.

### 8. Symlinks in `data/`
`File::create` follows symlinks. If something put a symlink in `data/raw/tse/...`,
running the tool would overwrite the file it points to. On a single-user dev
machine this is very unlikely, but it matters on shared or CI machines.
(The `zip` entries themselves are written as ordinary files, so a ZIP can't
create a symlink here.)

### 9. Relative paths
`data/raw/tse` depends on the directory the command is run from. Running it
elsewhere scatters downloads into other directories, possibly a git-tracked one,
where `/data` isn't ignored.

### 10. Supply chain
`ureq`, `rustls`, `ring`, `zip`, `flate2` and their dependencies run with full
user permissions. `Cargo.lock` pins versions, but nothing checks them against
known vulnerabilities (`cargo audit`) or reviews new versions (`cargo deny` / `cargo vet`).

### 11. File contents are untrusted input (affects later steps)
Even when the download is genuine, the fields were typed by candidates and their
staff. `DS_URL`, for example, has arbitrary text.
- When we show a declared URL on the site: XSS / `javascript:` links, unsafe redirects.
- When `ingest-ig` or any tool follows those URLs: requests to hosts we don't control (SSRF-like behaviour).
- When we export to CSV or Excel: formula injection (`=`, `+`, `-`, `@` at the start of a cell).
- Personal data: `consulta_cand` includes personal data about candidates.
  Publishing it is a matter of LGPD and policy, not just technology (see the privacy page in the roadmap).
