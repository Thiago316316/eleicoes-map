# Security risks to evaluate — downloads and deployment

Scope: how a TSE ZIP is downloaded (`crates/files/src/download.rs`), extracted
(`crates/files/src/extract.rs`) and how files are written (`crates/files/src/safe_fs.rs`).
Since 2026-11-14 these live in the shared `files` crate; the allowed host is passed by
each caller as a `&'static str` constant (`TSE_HOST` in `ingest-tse`).

- Written: 2026-11-10. Checked against `ureq` 3.5.1 and `zip` 9.5.1 (defaults read from their source).
- Fixes: 2026-11-11. Each fix is marked with its risk number (`#N`) in the code comments.
- Deployment rules (#12): 2026-11-15. WASM (#12.8): 14/12/2026.

## ⚠️ HIGH ATTENTION — deployment rules (#12)

**Read this before anything goes on a server.** The local tools are safe only because they never
leave your machine. On a server they would be holes. Breaking one of these rules is a blocker:
don't deploy until it's fixed.

1. **Deploy a build folder, never the repository.** The server gets an explicit list of
   generated files (tiles, JSON, the site's HTML/JS). Not a `git clone`, not a copy of the workspace.
   That folder is `data/site/`, made by `just build-site` from an allowlist of files
   (`crates/build-site/src/site_files.rs`; the engine's files by name pattern in `engine_files.rs`, where any
   other name stops the build); it is rebuilt from scratch on every run.
   `tools/serve.mjs` (`just serve`) is a dev-only viewer for it, bound to 127.0.0.1: not a production server.
2. **Never deploy `tools/`, the `justfile` or the DuckDB CLI.** `just check sql` runs any SQL by design,
   and DuckDB can read any file, write files (`COPY ... TO`) and install extensions. Behind a web
   request, that means reading or changing anything on the server.
3. **Never deploy `data/raw/`.** The TSE CSVs there contain every candidate's full CPF, voter ID,
   e-mail, birth date and race (#11, LGPD). Only the tables we chose to publish leave the machine.
4. **No SQL at request time.** The site serves files built offline (PMTiles, JSON, Parquet).
   Visitors choose *which file* to load, never *what query* runs.
5. **If an API is ever needed** (a decision to document here first):
   - only parameterized queries (`?` placeholders), never SQL built from request text;
   - the database opened read-only, with `SET enable_external_access = false` and
     `SET lock_configuration = true` in DuckDB, so a query can't read files or change settings;
   - a fixed list of endpoints with validated parameters (e.g. a UF from the 27 + `BR`), not free text.
6. **No secrets in the repository or in the build folder.** Meta API tokens (Instagram, Ad Library)
   go in environment variables or a secrets manager, used only by the `ingest-*` jobs, never by the site.
   The token also hides inside API responses: `paging.next` URLs (and `ad_snapshot_url`) contain it.
   How `ingest-ads fetch-sample` handles it (`crates/files/src/api.rs`, `crates/ingest-ads/src/ad_library_api.rs`):
   - read only from `META_ACCESS_TOKEN`; `AccessToken` prints as `AccessToken(<hidden>)`. `just fetch-ads-sample`
     and `just fetch-instagram-sample` ask for it with a hidden prompt (`read -rsp`) inside the recipe, so it
     exists only while the recipe runs: never in a command, the shell history or the terminal afterwards;
   - sent in the `Authorization: Bearer` header, never in the URL, so error messages can show the URL safely;
   - `ad_snapshot_url` is never requested; pages are followed with the `after` cursor (percent-encoded),
     never with `paging.next`; raw answers are saved without the `paging` block;
   - any answer text containing `access_token` is refused before saving (`files::api::refuse_tokens`);
   - a fetch is written to `<sample>.part/` and replaces the previous one only when complete
     (`safe_fs::continue_folder_replacement` / `replace_folder`), so a wrong or expired token never deletes data.
     A stopped fetch continues on the next run from the saved `next_after` paging cursor (a cursor, not a
     token: the saved text still goes through `refuse_tokens`, and the Instagram cursor is checked again
     before it goes into `fields`). Delete the `.part` folder to start over.
   `ingest-ig` follows the same rules with its own token, `META_INSTAGRAM_TOKEN`, from the second app
   (`eleicoes-map-itgran`). Our Instagram account id is not a secret but identifies the project's account, so
   it lives in `.env` (git-ignored, loaded by `just`), not in the repository. **No token goes in `.env`**:
   a file on disk outlives the run; the recipes ask for tokens instead.
7. **The site links and shows only what we rebuilt** (#11): escaped text, and links made from a
   validated handle (`https://www.instagram.com/<handle>/`), never the raw `DS_URL`.
   **Links out of the site (14/12/2026, step 13d):** only two kinds, both opened in a new tab with
   `noopener noreferrer` and no referrer, each with a visible warning that it leaves the site: a post's
   `permalink` (only if it starts with `https://www.instagram.com/`), and an ad's Ad Library page
   `https://www.facebook.com/ads/library/?id=<ad_id>`, built in `web/timeline.js` only from an id of digits.
   Nothing from those sites is loaded by the page (the CSP still allows only our own site).
   **"Fontes e links" (14/12/2026, UI round 7):** a third kind, the public sources, as fixed addresses written in
   `web/sources.js` only (never from the data): `dadosabertos.tse.jus.br`, the TSE's files at `cdn.tse.jus.br`,
   `sidra.ibge.gov.br`, `geoftp.ibge.gov.br`, `www.facebook.com/ads/library/`, `developers.facebook.com` and the
   study's PDF at `www.ida.liu.se`; same new tab, `noopener noreferrer`, no referrer, and one visible warning per
   source, tied to each link by `aria-describedby`.
   **CSV downloads (same day):** made in the browser (`web/downloads.js`) from the site's own files only, so they
   hold nothing the page doesn't show: a mention's advertiser is named only when it is a candidate, and a mention
   has no link and no ad id. A text cell starting with `=`, `+`, `-` or `@` gets a `'` in front, so a spreadsheet
   never runs it as a formula. Saved through a `blob:` link; nothing is sent anywhere.
   **Stored in the browser (14/12/2026):** only two numbers in `localStorage`, the timeline's height and the card
   column's width the visitor dragged (`eleicoes.timelineHeight`, `eleicoes.sideWidth`, `web/resizers.js`); no
   cookie, nothing about the visitor, nothing sent anywhere.
   In `web/map.js`, text from the data is set only with `textContent`, never `innerHTML`.
   `just lint-web` (part of `just ci`) fails if any page script uses a call that turns a string
   into HTML or code (`innerHTML`, `outerHTML`, `insertAdjacentHTML`, `document.write`, `eval`,
   `new Function`, string `setTimeout`/`setInterval`, `srcdoc`). Lookups by a key that comes from
   the data check `Object.hasOwn` first, so a key like `__proto__` can't reach the prototype.
8. **No third-party code or requests at runtime.** Browser libraries are vendored in `web/vendor/`
   (pinned versions, published ≥ 2 weeks before use, SHA-256 checked by `build-site`), and the page's
   Content-Security-Policy allows scripts, data and workers only from the site itself.
   **The WASM module (updated 14/12/2026, step 13b)** is our own Rust code, compiled at build time; it adds:
   - **CSP `'wasm-unsafe-eval'`** in `script-src`, and nothing else. Browsers refuse to compile WebAssembly
     under `script-src 'self'` alone; this keyword allows only that (`WebAssembly.instantiate`), not JS `eval`
     or `new Function` (still refused, and still banned by `just lint-web`). Not `'unsafe-eval'`, which would
     allow both. The module is fetched from the site itself (`connect-src 'self'`), so only our `.wasm` can be
     compiled.
   - **What it can do:** a module has no access to the page, the network or storage of its own. It gets only
     what the JS shell passes (a candidate file's bytes, a day) and returns numbers. Built for
     `wasm32-unknown-unknown` (no WASI: no files, no clock, no system calls).
   - **Toolchain:** the `wasm32-unknown-unknown` target and the `wasm-bindgen` CLI (approved 2026-12-10). The
     `wasm-bindgen` crate is pinned with `=` to the CLI's exact version (they must match; the build refuses a
     different CLI), published ≥ 2 weeks before use, and checked by `cargo audit` like every crate.
   - **The generated files** (`site_engine_bg.wasm` and its JS glue `site_engine.js`) are build output: not in
     the repository, copied into `data/site/wasm/` by name like the other files (`build-site` allowlist), and
     listed in `manifest.sha256`. The glue is JS that runs on the page, so `just lint-web` checks it too.
   - **The server** sends `.wasm` as `application/wasm` (needed by `WebAssembly.instantiateStreaming`;
     `tools/serve.mjs` does). Checklist below.
   **The chart library (added 15/12/2026, step 13e):** ECharts 6.1.0 (`web/vendor/echarts.esm.min.mjs`, vendored
   and hash-checked like MapLibre; published 19/05/2026). It runs under the same CSP: its only `new Function` is a
   fallback for browsers without `JSON.parse`, never reached (checked in Chromium: no CSP error). The page loads it
   only when "Ver gráficos" is opened. No HTML is made from the data through it: tooltips are drawn on the canvas
   (`renderMode: "richText"`), and the numbers under each chart are a table filled with `textContent`. The charts
   only show terms of our own public list (`themes.json`) and counts; no caption, `@mention` or page name.
9. **What the server serves must be exactly what was built** (#13). Before going live,
   compare every file the live site serves with the build's hash manifest (see #13).

Checklist before each deploy:
- [ ] The build folder contains only the files on the list (no `.sql`, `.just`, `.csv`, `data/raw`, `.env`).
- [ ] The server sends the same Content-Security-Policy as a header too, and supports HTTP Range (PMTiles).
- [ ] The server sends `.wasm` files as `application/wasm`, and the CSP has `'wasm-unsafe-eval'`, never
      `'unsafe-eval'`.
- [ ] `just ci` passes (fmt, clippy, tests, `cargo audit`).
- [ ] No published table has a column outside the documented ones (no CPF, e-mail, título, race):
      `just check-site` passes (run by `just build-site`).
- [ ] After upload: every file served by the live site matches `manifest.sha256` from the build (#13).

## Summary

| # | Risk | Status | Fix |
|---|---|---|---|
| 1 | No integrity check on the downloaded file | **Partly fixed** | SHA-256 recorded on download (trust on first use); host allowlist; ZIP validated before use |
| 2 | Redirects followed, including to plain HTTP | **Fixed** | `https_only(true)`, `max_redirects(0)`; a 3xx is reported as an error |
| 3 | No size limit on the download | **Fixed** | 2 GiB limit (header and body); byte count must equal `Content-Length` |
| 4 | No timeouts | **Fixed** | connect 30 s, response 60 s, whole request 1 h |
| 5 | Zip bomb | **Fixed** | ≤200 entries, ≤20 GiB in total, ≤100:1 ratio; checked before writing anything |
| 6 | "Skip if on disk" trusts whatever is there | **Fixed** | ZIP re-checked against its SHA-256; extracted files re-checked by size + CRC32 |
| 7 | Stale data: updates never downloaded | **Fixed** | Conditional GET with `ETag` / `Last-Modified`; new ZIP → folder rebuilt from scratch |
| 8 | Writes follow symlinks in `data/` | **Fixed** | No symlinks allowed below the data root; files opened with `create_new` (O_EXCL) |
| 9 | Paths relative to the current directory | **Fixed** | `<workspace>/data`, or `$ELEICOES_DATA_DIR` |
| 10 | Supply chain: crates not audited | **Checked, process** | `cargo audit` is clean (155 crates, 2026-11-14); `just audit` |
| 11 | File contents are untrusted input | **Handled (site checked 15/12/2026)** | Rules below, applied in steps 4–13; `just check-site` after every build |
| 12 | Local tools or raw data reaching the server | **⚠️ Rules, before launch** | Deployment rules above: build folder only; no `tools/`, DuckDB CLI or `data/raw/` on the server; no SQL at request time |
| 13 | Site files changed between the build and the visitor | **Partly fixed; rest before launch** | Build: vendored libraries hash-checked; `manifest.sha256` written (14/12/2026). Upload: post-deploy check (to do). Browser: HTTPS; Subresource Integrity optional |

## Details

### 1. No integrity check — partly fixed
The TSE doesn't publish checksums: the CKAN `hash` field is empty and the CDN
sends no `Digest` header. So we **cannot prove** a file is the TSE's original.
What we do now:
- download only from allowed hosts (default port, no redirects), over TLS with rustls. Each crate has exactly one,
  a constant in its `main.rs`: `cdn.tse.jus.br` (`ingest-tse`) and `geoftp.ibge.gov.br` (`ingest-ibge`, approved 2026-11-16);
  `graph.facebook.com` (`ingest-ads`, `GRAPH_HOST` in `ad_library_api.rs`, 2026-11-21; `ingest-ig`, in
  `business_discovery.rs`, 2026-11-24) goes through `files::api::get_json`, with the same checks (HTTPS, that host
  only, no redirects, timeouts, 50 MB answer limit). In `ingest-ig` the username, which comes from what candidates
  typed for the TSE, goes inside the `fields` text, so it must match Instagram's rule (1–30 of `a–z 0–9 . _`)
  and the paging cursor `A–Z a–z 0–9 - _ =` before use: no `(){},` can change the request;
  `servicodados.ibge.gov.br` (`ingest-census`, `IBGE_API_HOST` in `census_api.rs`, 2026-11-27): the IBGE's tables
  API (the one behind SIDRA), public, **no token**. Through `files::api::get_public_json`, with the same checks.
  The four request URLs are written in the code (table, variables, categories); nothing from an answer goes into a
  request. Answers are saved raw in `data/raw/ibge/census_2022/` and asked only when missing;
- check that the body is a valid ZIP before it replaces the previous file. The `zip` crate also checks each entry's CRC32;
- record the SHA-256 in `<file>.zip.meta.json`. If someone ever questions our numbers,
  we can say exactly which file they came from, and compare it with a copy downloaded elsewhere.

Still open: comparing against an independent source (e.g. downloading from a
second network or machine and comparing hashes). Worth doing once before launch.

### 2. Redirects — fixed
`https_only(true)` and `max_redirects(0)`. A 3xx answer stops the run with
`server answered 302 redirect to "..."; refusing to follow it`.
URLs are also checked before any request: scheme `https`, host exactly
`cdn.tse.jus.br`, no explicit port. Tests cover `http://`, `cdn.tse.jus.br.evil.com`,
`cdn.tse.jus.br@evil.com` and `:8443`.

### 3. Download size — fixed
`MAX_DOWNLOAD_BYTES` = 2 GiB. We refuse if `Content-Length` is above it, and we
stop reading if the body goes past it anyway. The number of bytes received must
equal `Content-Length`, so a connection cut short can't pass as a complete file.

### 4. Timeouts — fixed
Connect 30 s, waiting for the response headers 60 s, whole request 1 h.

### 5. Zip bomb — fixed
`extract::DEFAULT_LIMITS`: at most 200 entries and 20 GiB once extracted, and a
compression ratio of at most 100:1 for files over 1 MiB (real TSE CSVs are about 7:1).
The whole archive is checked **before** anything is written. When writing,
each entry is cut at its declared size + 1 byte, so a ZIP that lies about a size is caught.
Symlink entries and paths like `../x` are rejected.

### 6. Trusting the local copy — fixed
- ZIP: its SHA-256 and size are checked against the `.meta.json` on every run.
  A mismatch prints a warning and downloads again.
- Extracted files: reused only if their size **and CRC32** match the ZIP's record
  (a same-size edit is caught). Otherwise they are rewritten.
- Remaining limit: someone who can write to `data/` can also rewrite the `.meta.json`.
  This guards against accidents and corruption, not against someone with write access to the machine.

### 7. Stale data — fixed
Each run sends `If-None-Match` / `If-Modified-Since`. `304` → keep the verified
local copy; `200` → download, then delete and rebuild the extracted folder, so no
file from the old version survives.
Note: this means every run needs the network. With no connection the run fails
instead of silently using possibly old data.
(Seen in practice: the 2026 social-networks ZIP changed on 10 and 11 Nov.)

### 8. Symlinks — fixed
`safe_fs` refuses any symlink below the data root, and opens files with
`create_new` (O_EXCL), which never follows a symlink. The data root itself may
be a symlink (e.g. to a bigger disk); it's resolved once at startup.
Enforced: `clippy.toml` bans `std::fs::write`, `File::create`, `rename`, `remove_dir_all`, etc. outside
`safe_fs`, and `[workspace.lints]` makes it an error in `cargo clippy --all-targets`.
Remaining limit: a race between the check and the write is still possible
(TOCTOU). That's only relevant on a shared machine where another user can write to `data/`.

### 9. Relative paths — fixed
The data folder is `$ELEICOES_DATA_DIR`, or `<workspace>/data` (git-ignored)
found from the crate's location at build time. Running from another directory
writes to the same place.

### 10. Supply chain — checked; it's a process, not code
- `cargo audit` on 2026-11-11: no known vulnerabilities in the 84 crates in `Cargo.lock`.
- Rule: run `cargo audit` after any dependency change and before each release.
  When the project gets CI, add it there (and consider `cargo deny` for licences and duplicate crates).
- `Cargo.lock` is committed, so versions only change on purpose.
- 2026-11-16: clean with 167 crates after adding `shapefile` 0.9.0 (+ `dbase` 0.8.0) for the IBGE mesh.
- 2026-11-18: no vulnerabilities; 1 warning: `chrono` 0.4.45 is unmaintained (RUSTSEC-2026-0543). It comes in through
  `arrow-array`/`parquet`, not our code. Nothing to fix now; switch when Arrow moves off it.
- **External tools** are part of the supply chain too, but `cargo audit` doesn't see them:
  - `tippecanoe` v2.49.0 (Ubuntu 24.04 apt package; Felt's fork, BSD-2). Called by `ingest-ibge` with
    arguments as a list (no shell), on a GeoJSON file our own code wrote. Runs only at build time (rule #12).
  - `duckdb` v2.0.0 CLI in `~/.local/bin` (manual install). Local checks only (rule #12).
  - Update them on purpose and note the version here.

### 11. File contents are untrusted input — handled (site checked 15/12/2026)
Even a genuine file contains text typed by candidates (e.g. `DS_URL`). Rules, and where each is applied:
- **Site:** escape all text; only link to URLs we rebuilt ourselves, e.g. `https://www.instagram.com/<handle>/`
  from a validated handle, never the raw `DS_URL` (no `javascript:` links).
- **`ingest-ig` and other fetchers:** never request a URL taken from the data;
  only call known APIs with a validated handle as a parameter.
- **CSV/Excel exports:** neutralise cells starting with `=`, `+`, `-`, `@` (formula injection).
- **Personal data (partly handled, 2026-11-14):** `consulta_cand` has each candidate's full CPF, voter ID,
  e-mail, birth date, race and marital status. The `Candidate` struct (`crates/tables/src/tse/candidates.rs`) doesn't declare those
  columns and its `TseCsvColumns` list doesn't name them, so they are never read and never reach `data/processed/`; a test checks that the CPF doesn't come through.
  The raw CSV stays only in `data/raw/` (git-ignored). Race is "sensitive personal data" (LGPD art. 5 II): add it
  only with a documented decision. Still to decide before launch: what is published (privacy page in the roadmap).
- **Campaign finance (handled, 2026-11-20):** the TSE publishes the **full CPF and name of every person** paid
  by a campaign (`NR_CPF_CNPJ_FORNECEDOR`, `NM_FORNECEDOR`), and free-text descriptions (`DS_DESPESA`) that can
  name people. `ExpenseCsvRow::into_expense` (`crates/ingest-tse/src/campaign_finance_csv.rs`) is the only way
  into `CampaignExpense`, which has no field that can hold a CPF:
  - a supplier's CNPJ and names are kept only for a company with a 14-digit CNPJ;
  - a company name containing a document number (8+ digits, e.g. `36.899.824 <person's name>`) is dropped: it's
    an individual micro-entrepreneur (MEI), and the rest of the name is a person's. 32,039 rows on 2026-11-20;
  - `DS_DESPESA` is never read.
  Tests cover a person, a "company" with a CPF, and both MEI name patterns. `just check report finance`
  (query 4) checks the written table: 0 person rows with an identity, 0 names with a document number.
- **Meta Ad Library Report (handled, 2026-11-21):** the Report lists every political advertiser, and a small one
  can be a private person (page name and "paid for by" text). `ingest-ads` writes **only rows linked to a
  candidate** (`crates/tables/src/meta.rs`); everything else stays in `data/raw/ads_report/` (git-ignored).
  `just check report ads` (query 2) checks that every row has a candidate. A page linked to a candidate can still
  be someone else's (a supporter boosting the campaign): the page name is kept for auditing, and **never shown**
  on the site (decided in step 13: the site files carry no `page_name` or disclaimer at all). The Report is downloaded by hand, so no new host or token is involved.
- **Ad Library name search (step 11c, 2026-12-02):** searching a candidate's ballot name brings ads from **any**
  page that mentions it, so also pages of private people (a supporter or critic boosting a post), with their page
  name and "paid for by" text. Unlike the Report, these are written to `data/processed/meta/ads` (they are what
  11c is for: the pages around a candidate), but `data/` is never deployed (rule 3). **Rule for step 13:** the
  site shows no page name or disclaimer of a page that isn't linked to a candidate; at most counts and spend
  ranges. Same host and token as step 9b; the name goes in the URL percent-encoded, and comes from the TSE's
  `ballot_name`, not from user input.
- **The site (step 13, frozen in 13f on 15/12/2026):** what `data/site/` holds is exactly `docs/site_data.md`
  (every field there; every Parquet column in `docs/columns.md`, both checked against the real files on
  15/12/2026). How each rule above is kept:
  - texts (captions, ad texts) cut to 280 characters, without `@mentions`, e-mails, links and phone numbers
    (step 13a); the page puts every text in with `textContent` (`just lint-web`);
  - a mention by a page not linked to a candidate carries only `by_candidate_id: null`: no page name, no
    disclaimer, no link;
  - links out are rebuilt from checked parts only (an `https://www.instagram.com/` permalink, an ad's numeric
    id, the fixed source addresses of `web/sources.js`), never a URL from the data (#12.7);
  - the CSV downloads escape cells that start with `=`, `+`, `-`, `@`, tab or carriage return
    (`web/downloads.js` `csvCell`);
  - **`just check-site`** (run by `just build-site`) fails if any site file has a field that must never be
    published (`page_name`, `disclaimer`, `bylines`, `cpf`, `email`, `voter_id`, `birth_date`,
    `marital_status`, `declared_url`, `ad_snapshot_url`, `access_token`) or an `@mention` or e-mail in any
    text. Tried on 15/12/2026 with a planted file of each kind: both stopped it.
  - **The privacy page** (15/12/2026): `sobre.html` ("Sobre os dados", linked from the top bar and the footer):
    the sources, who appears, what is left out on purpose, how to read the numbers, that visitors aren't tracked
    (no cookies, no analytics, two layout numbers in `localStorage`), the legal basis (LGPD art. 7 §§ 3–4:
    data made public, used for the same public-interest purpose, non-commercial) and the right to correction
    (art. 18). No script (`script-src 'none'`). No contact channel yet (17/12/2026, the owner's
    choice): the page says it will be published there. The deploy doesn't wait for it.

### 13. Site files changed between the build and the visitor — partly fixed, rest before launch
The path a file takes, and what checks each link:

```
your machine                         server              visitor's browser
web/vendor/ ──[1]──► data/site/ ──[2]──► host ──[3]──► page
```

- **[1] Building `data/site/` — fixed (2026-11-18).** `build-site` compares each vendored library
  (MapLibre, PMTiles) with `web/vendor/SHA256SUMS` and refuses to copy one that differs; a test does
  the same. This protects the third-party code we reviewed. Our own files (page, tiles, results JSON)
  are generated, so there is nothing earlier to compare them with: they are covered by [2].
- **[2] Uploading to the server — to do when there is a server.** A file can be changed or lost on the
  way or on the server: a failed or partial upload, a stale file left from an older deploy, someone
  with access to the host. Plan:
  - `build-site` also writes `data/site/manifest.sha256`: the SHA-256 of every file it put in the folder
    (**done 14/12/2026**, step 13a; `sha256sum` format, so `sha256sum -c manifest.sha256` checks a copy).
  - After each upload, a script (`tools/`, never deployed) downloads every file listed from the live
    site and compares hashes. Any difference, missing or extra file blocks the launch (checklist above).
  - Re-run it from time to time, not only at deploy: it also detects later changes on the host.
- **[3] Server to browser.**
  - **HTTPS (required):** encrypts and authenticates the connection, so nothing between the server and
    the visitor can change the files. Without it, every other check here is pointless.
  - **Subresource Integrity (optional, small gain):** `integrity="sha384-..."` on the `<script>` and
    `<link>` tags; the browser refuses a file whose hash doesn't match. Limits: the hashes live in
    `index.html`, served by the same host, so someone who can change files there can change the HTML
    too; it matters most for scripts from *another* server, and ours are all same-origin. It can't
    cover the `.pmtiles` file (read in Range pieces) or the JSON loaded with `fetch` unless that call
    passes `integrity` too. Decide when deploying; if used, `build-site` writes the hashes into the HTML.
