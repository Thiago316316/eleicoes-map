# Project commands. `just` alone lists them; `just check` holds the data checks.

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

# Step 9b: the sample race's ads from the Ad Library API -> data/raw/meta/ads/ (needs ingest-ads first).
# The token is read only from the environment, never typed in a command:
#   read -rs META_ACCESS_TOKEN && export META_ACCESS_TOKEN
fetch-ads-sample:
    cargo run --release -p ingest-ads -- fetch-sample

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
