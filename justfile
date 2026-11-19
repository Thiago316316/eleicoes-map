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

# Build data/site/, the only folder ever deployed (needs both ingests first).
build-site:
    cargo run --release -p build-site

# Tests of every crate.
test:
    cargo test --workspace

# Formatting and clippy. Clippy also enforces "writes only through safe_fs" (risk #8).
lint:
    cargo fmt --check
    cargo clippy --workspace --all-targets

# Known vulnerabilities in dependencies (risk #10).
audit:
    cargo audit

# Everything to run before a commit.
ci: lint test audit
