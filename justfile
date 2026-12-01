# Project commands. `just` alone lists them; `just check` holds the data checks.

# Loads `.env` (git-ignored) into every recipe's environment, if it exists. It holds settings
# that identify our accounts but aren't secrets (see `.env.example`). Tokens never go there:
# the fetch recipes ask for them (security rule 6).
set dotenv-load

# DuckDB checks on the Parquet tables (tools/check.just).
mod check 'tools/check.just'

_default:
    @just --list --list-submodules

# Run the TSE pipeline (downloads only what changed on the server).
ingest-tse:
    cargo run --release -p ingest-tse

# Run the IBGE pipeline: boundaries -> table, GeoJSON and PMTiles (needs tippecanoe).
ingest-ibge:
    cargo run --release -p ingest-ibge

# Link the Meta Ad Library Report (saved by hand in data/raw/ads_report/) to candidates (needs ingest-tse first).
ingest-ads:
    cargo run --release -p ingest-ads

# Step 11e: the 2022 census per municipality (religion, urban/rural, literacy, income) from the IBGE's tables API.
# Asks only for the answers not saved yet in data/raw/ibge/census_2022/, then builds the table.
ingest-census:
    cargo run --release -p ingest-census

# Step 10b: the saved Instagram answers (data/raw/meta/instagram/) -> tables. Offline.
ingest-instagram:
    cargo run --release -p ingest-ig

# Step 9b: the sample race's ads from the Ad Library API -> data/raw/meta/ads/ (needs ingest-ads first).
# Asks for the token (app eleicoes-map) and starts: paste it at the prompt, nothing shows.
fetch-ads-sample:
    #!/usr/bin/env bash
    set -euo pipefail
    # The token lives only in this recipe's process: not in the shell history, the screen,
    # a file, or the terminal after it ends. A token already exported is used as is.
    if [[ -z "${META_ACCESS_TOKEN:-}" ]]; then
        read -rsp "Paste the Ad Library token (app eleicoes-map), then Enter: " META_ACCESS_TOKEN
        echo
        export META_ACCESS_TOKEN
    fi
    cargo run --release -p ingest-ads -- fetch-sample

# Step 10a+b: the sample race's Instagram profiles and posts (Business Discovery) -> data/raw/meta/instagram/, then the tables.
# Asks for the token (app eleicoes-map-itgran) and starts: paste it at the prompt, nothing shows.
# A stopped run continues where it stopped. With usernames, only those accounts are asked again
# (from their first post) and the rest is kept: `just fetch-instagram-sample geracaolula tvcelular.com.br`.
[positional-arguments]
fetch-instagram-sample *usernames:
    #!/usr/bin/env bash
    set -euo pipefail
    # Same as fetch-ads-sample: the token exists only while this recipe runs.
    if [[ -z "${META_INSTAGRAM_TOKEN:-}" ]]; then
        read -rsp "Paste the Instagram token (app eleicoes-map-itgran), then Enter: " META_INSTAGRAM_TOKEN
        echo
        export META_INSTAGRAM_TOKEN
    fi
    if [[ $# -gt 0 ]]; then
        cargo run --release -p ingest-ig -- fetch-sample --again "$@"
    else
        cargo run --release -p ingest-ig -- fetch-sample
    fi
    cargo run --release -p ingest-ig

# Build data/site/, the only folder ever deployed (needs both ingests first).
build-site:
    cargo run --release -p build-site

# View the site locally at http://127.0.0.1:8000 (dev-only server, never deployed).
serve:
    node tools/serve.mjs data/site

# Tests of every crate.
test:
    cargo test --workspace

# Formatting and clippy. Clippy also enforces "writes only through safe_fs" (risk #8).
lint:
    cargo fmt --check
    cargo clippy --workspace --all-targets

# Page scripts never turn text into HTML or code (rule #12, risk #11): fails on any banned call in web/*.js.
lint-web:
    #!/usr/bin/env bash
    set -euo pipefail
    # Calls that parse a string as HTML or run it as code. The page only uses
    # textContent / createElement, so none of these should ever appear.
    # Comment lines (starting with //) are skipped so they can name the calls.
    banned='innerHTML|outerHTML|insertAdjacentHTML|document\.write|\beval\(|new Function|setTimeout\("|setInterval\("|srcdoc'
    if grep -nE "$banned" web/*.js | grep -vE '^[^:]+:[0-9]+:\s*//'; then
        echo "web/: banned HTML/code call found above (use textContent / createElement)." >&2
        exit 1
    fi
    echo "web/: no banned HTML/code calls."

# Known vulnerabilities in dependencies (risk #10).
audit:
    cargo audit

# Everything to run before a commit.
ci: lint lint-web test audit
