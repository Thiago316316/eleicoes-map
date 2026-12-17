# Project commands. `just` alone lists them; `just check` holds the data checks.

# Loads `.env` (git-ignored) into every recipe's environment, if it exists. It holds settings
# that identify our accounts but aren't secrets (see `.env.example`). Tokens never go there:
# the fetch recipes ask for them (security rule 6).
set dotenv-load

# The sample the fetch recipes ask for: the president's 2nd round (default), the governors' (step 11g),
# or one office in round 1 (step 14): president_2026_round_1 and governor_2026_round_1 (everyone);
# senator_, federal_deputy_, state_deputy_, district_deputy_2026_round_1_elected_and_runners_up
# (those elected plus the 2 most voted who weren't, per state).
# `just sample=governor_2026_round_1 fetch-ads-sample` (also fetch-ads-name-search, fetch-instagram-sample).
# Name search: only president, governor and senator.
sample := "president_2026_round_2"

# A fetch refuses a sample that is already finished (it would ask everything again and spend the
# hourly quota). To really fetch it again: `just refresh=true sample=... fetch-ads-sample`.
refresh := "false"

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

# The engine's steps, offline, from the tables and config/themes.toml -> data/processed/engine/ (run after
# ingest-ads, ingest-instagram and the fetches): 12b, which ads are each candidate's own and which only
# mention them; 12c, what each post and ad has (theme terms, themes, hashtags, @accounts, emojis, format).
engine:
    cargo run --release -p correlation-engine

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
    refresh_argument=()
    if [[ "{{refresh}}" == "true" ]]; then refresh_argument=(--refresh); fi
    cargo run --release -p ingest-ads -- fetch-sample --sample {{sample}} "${refresh_argument[@]}"

# Step 11c: the ads that mention the sample race's candidates by ballot name, from any page
# -> data/raw/meta/ads/<sample>_name_search/, then the tables (ingest-ads). Same token as fetch-ads-sample.
# A stopped run continues where it stopped.
fetch-ads-name-search:
    #!/usr/bin/env bash
    set -euo pipefail
    # Same as fetch-ads-sample: the token exists only while this recipe runs.
    if [[ -z "${META_ACCESS_TOKEN:-}" ]]; then
        read -rsp "Paste the Ad Library token (app eleicoes-map), then Enter: " META_ACCESS_TOKEN
        echo
        export META_ACCESS_TOKEN
    fi
    refresh_argument=()
    if [[ "{{refresh}}" == "true" ]]; then refresh_argument=(--refresh); fi
    cargo run --release -p ingest-ads -- fetch-name-search --sample {{sample}} "${refresh_argument[@]}"
    cargo run --release -p ingest-ads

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
        cargo run --release -p ingest-ig -- fetch-sample --sample {{sample}} --again "$@"
    else
        refresh_argument=()
        if [[ "{{refresh}}" == "true" ]]; then refresh_argument=(--refresh); fi
        cargo run --release -p ingest-ig -- fetch-sample --sample {{sample}} "${refresh_argument[@]}"
    fi
    cargo run --release -p ingest-ig

# Step 13c: the page's WASM module (crates/site-engine) -> target/site-engine/ (site_engine_bg.wasm and its JS
# glue site_engine.js). Needs the wasm32-unknown-unknown target and the wasm-bindgen CLI at the exact version
# Cargo.toml pins (security #12.8): a different CLI stops here.
build-wasm:
    #!/usr/bin/env bash
    set -euo pipefail
    pinned=$(sed -n 's/^wasm-bindgen = "=\(.*\)"$/\1/p' Cargo.toml)
    installed=$(wasm-bindgen --version | awk '{print $2}')
    if [[ "$pinned" != "$installed" ]]; then
        echo "wasm-bindgen CLI is $installed, but Cargo.toml pins $pinned: install that version (security #12.8)." >&2
        exit 1
    fi
    cargo build --release -p site-engine --target wasm32-unknown-unknown
    rm -rf target/site-engine
    wasm-bindgen --target web --no-typescript --out-dir target/site-engine \
        target/wasm32-unknown-unknown/release/site_engine.wasm

# Build data/site/, the only folder ever deployed (needs the ingests and `just engine` first).
build-site: build-wasm
    cargo run --release -p build-site
    just check-site

# Step 13f: nothing private reached data/site/ (security #11; the deploy checklist). Fails on a field that must
# never be published (page names and disclaimers of ads, personal data of the TSE files, Meta's snapshot links
# and tokens), or on an @mention or e-mail left in any text.
check-site:
    #!/usr/bin/env bash
    set -euo pipefail
    banned_fields='"(page_name|disclaimer|bylines|cpf|email|e_mail|voter_id|birth_date|marital_status|declared_url|ad_snapshot_url|access_token)"'
    if grep -rlE "$banned_fields" data/site --include=*.json; then
        echo "data/site/: a field that must never be published is in the files above (security #11)." >&2
        exit 1
    fi
    if grep -rlE '@[A-Za-z0-9_]' data/site --include=*.json; then
        echo "data/site/: an @mention or e-mail is left in the files above (security #11)." >&2
        exit 1
    fi
    echo "data/site/: no banned field, no @mention or e-mail."
    # The "Sobre os dados" page needs a real contact before it goes live (web/sobre.html). Only a warning here,
    # so local builds keep working; a deploy must refuse it.
    if grep -rlq "CONTATO_A_DEFINIR" data/site; then
        echo "warning: the contact of \"Sobre os dados\" is still a placeholder (web/sobre.html): don't deploy yet." >&2
    fi

# View the site locally at http://127.0.0.1:8000 (dev-only server, never deployed).
serve:
    node tools/serve.mjs data/site

# No fetch, no token: new data comes from the fetch and ingest recipes first. Runs the engine (steps 12–13a,
# ~5 min), builds the WASM module and data/site/ (~2 min), then serves it (Ctrl+C stops the server).
# Everything up from the saved data, offline, at http://127.0.0.1:8000.
up: engine build-site serve

# Tests of every crate.
test:
    cargo test --workspace

# Formatting and clippy. Clippy also enforces "writes only through safe_fs" (risk #8).
lint:
    cargo fmt --check
    cargo clippy --workspace --all-targets
    cargo clippy -p site-engine --target wasm32-unknown-unknown

# Page scripts never turn text into HTML or code (rule #12, risk #11): fails on any banned call in web/*.js
# or in the WASM module's generated glue (built first: security #12.8).
lint-web: build-wasm
    #!/usr/bin/env bash
    set -euo pipefail
    # Calls that parse a string as HTML or run it as code. The page only uses
    # textContent / createElement, so none of these should ever appear.
    # Comment lines (starting with //) are skipped so they can name the calls.
    banned='innerHTML|outerHTML|insertAdjacentHTML|document\.write|\beval\(|new Function|setTimeout\("|setInterval\("|srcdoc'
    if grep -nE "$banned" web/*.js target/site-engine/*.js | grep -vE '^[^:]+:[0-9]+:\s*//'; then
        echo "web/: banned HTML/code call found above (use textContent / createElement)." >&2
        exit 1
    fi
    echo "web/ and the WASM glue: no banned HTML/code calls."

# Size limits (docs/code_style.md). Functions: clippy warns past 30 lines of code; this fails past 40.
# Files: warns past 300 lines; fails past 400. Older code over a limit could be listed in
# tools/size_exceptions.txt (optional) until it is split; that list can only shrink.
lint-sizes:
    #!/usr/bin/env bash
    set -euo pipefail
    # The limits ("magic numbers"). function_warn must equal too-many-lines-threshold in clippy.toml:
    # clippy only reports functions past that, and this reads clippy's count.
    function_warn=30
    function_block=40
    file_warn=300
    file_block=400
    # Optional: when the file is missing (no exceptions left), an empty list is used.
    exceptions=tools/size_exceptions.txt
    [[ -f "$exceptions" ]] || exceptions=/dev/null
    function_tip="Tip: function too big, split its inner steps into small functions with descriptive names (docs/code_style.md)."
    failed=0
    still_needed=""

    # A listed item is allowed over the block limit (it only warns), and is remembered as still needed.
    is_listed() { grep -qxF "$1" "$exceptions"; }
    over_block_limit() {
        local entry="$1" message="$2" tip="$3"
        if is_listed "$entry"; then
            still_needed+="$entry"$'\n'
            echo "warning: $message (listed in $exceptions until it is split). $tip"
        else
            echo "error: $message. $tip" >&2
            failed=1
        fi
    }

    # Functions: clippy's too_many_lines count, read from its JSON messages (cached: no second check).
    # Each line: <lines of code> <file> <line> <function name>.
    function_sizes=$(cargo clippy --workspace --all-targets --message-format=json 2>/dev/null \
        | jq -r 'select(.reason == "compiler-message" and .message.code.code == "clippy::too_many_lines")
                 | .message as $message | $message.spans[0] as $span
                 | [($message.message | capture("\\((?<lines>[0-9]+)/").lines),
                    $span.file_name, $span.line_start,
                    (($span.text[0].text | capture("fn (?<name>\\w+)")?) // {name: "?"}).name]
                 | @tsv' \
        | sort -u)
    while IFS=$'\t' read -r lines file line name; do
        [ -n "$lines" ] || continue
        message="$file:$line fn $name has $lines lines of code"
        if (( lines > function_block )); then
            over_block_limit "function $file $name" "$message (more than $function_block)" "$function_tip"
        elif (( lines > function_warn )); then
            echo "warning: $message (more than $function_warn). $function_tip"
        fi
    done <<< "$function_sizes"

    # Files: every line counts (code, comments, tests).
    while read -r file; do
        lines=$(wc -l < "$file")
        stem=$(basename "$file" .rs)
        folder=$(dirname "$file")
        # main.rs / lib.rs / mod.rs keep their modules next to them; any other x.rs in x/.
        case "$stem" in
            main|lib|mod) inner_file="$folder/inner_$stem.rs" ;;
            *) inner_file="$folder/$stem/inner_$stem.rs" ;;
        esac
        file_tip="Tip: file too big, move some pieces of the code into $inner_file (with \`mod inner_$stem;\` in $file), or a name that says what those pieces do."
        message="$file has $lines lines"
        if (( lines > file_block )); then
            over_block_limit "file $file" "$message (more than $file_block)" "$file_tip"
        elif (( lines > file_warn )); then
            echo "warning: $message (more than $file_warn). $file_tip"
        fi
    done < <(find crates -name '*.rs' | sort)

    # The list only shrinks: an entry that is no longer over its limit must be removed.
    while read -r entry; do
        case "$entry" in ''|'#'*) continue ;; esac
        if ! grep -qxF "$entry" <<< "$still_needed"; then
            echo "error: '$entry' is no longer over the limit: remove it from $exceptions." >&2
            failed=1
        fi
    done < "$exceptions"

    if (( failed )); then
        echo "sizes: limits broken above." >&2
        exit 1
    fi
    echo "sizes: no function over $function_block lines and no file over $file_block lines (except the list)."

# Test coverage (docs/code_style.md): runs every test with Rust's coverage instrumentation, then checks that
# the tests run at least `minimum_percent` of the functions. Functions that only talk to the internet (or run
# an outside program) can't run in a test: they are listed, with the reason, in tools/coverage_exceptions.txt.
# That list can only shrink: a listed function that a test now runs must be removed from it.
# Uses llvm-profdata and llvm-cov from the toolchain's llvm-tools (`rustup component add llvm-tools`).
coverage:
    #!/usr/bin/env bash
    set -euo pipefail
    minimum_percent=90
    exceptions=tools/coverage_exceptions.txt
    [[ -f "$exceptions" ]] || exceptions=/dev/null
    coverage_folder="$PWD/target/coverage"
    llvm_tools="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin"
    rm -rf "$coverage_folder/profiles"
    mkdir -p "$coverage_folder/profiles"
    # A separate build folder, so the normal (and release) builds are left alone. Every instrumented
    # program, build scripts included, writes its profile there, never in the working folder.
    export RUSTFLAGS="-C instrument-coverage" CARGO_TARGET_DIR="$coverage_folder/build"
    export LLVM_PROFILE_FILE="$coverage_folder/profiles/%p-%m.profraw"
    cargo test --workspace --quiet 2>&1 | grep -E "^test result|FAILED|panicked|^error" || true
    test_binaries=$(cargo test --workspace --no-run --message-format=json 2>/dev/null \
        | jq -r 'select(.reason == "compiler-artifact" and .profile.test and .executable != null) | "-object=" + .executable')
    "$llvm_tools/llvm-profdata" merge -sparse "$coverage_folder"/profiles/*.profraw -o "$coverage_folder/merged.profdata"

    # Every function a test ran, as <file>:<line of its `fn`> (relative to the workspace).
    # shellcheck disable=SC2086
    "$llvm_tools/llvm-cov" export --format=text --skip-expansions $test_binaries \
        -instr-profile="$coverage_folder/merged.profdata" 2>/dev/null \
        | jq -r --arg workspace "$PWD/" '.data[].functions[] | select(.count > 0)
                 | "\(.filenames[0] | ltrimstr($workspace)):\(.regions[0][0])"' \
        | sort -u > "$coverage_folder/functions_run.txt"

    # Every function of the code (not of the tests): each `fn` line before `#[cfg(test)]`, outside
    # tests.rs files and tests/ folders. Each line: <file>:<line> <name>.
    find crates -path '*/src/*' -name '*.rs' ! -name tests.rs ! -path '*/tests/*' | sort | while read -r file; do
        awk -v file="$file" '
            /^#\[cfg\(test\)\]/ { exit }
            match($0, /^[ \t]*(pub(\([^)]*\))?[ \t]+)?(const[ \t]+)?fn[ \t]+[A-Za-z0-9_]+/) {
                name = substr($0, RSTART, RLENGTH); sub(/.*fn[ \t]+/, "", name)
                print file ":" NR " " name
            }' "$file"
    done > "$coverage_folder/functions_declared.txt"

    failed=0
    total=0
    run=0
    excepted=0
    not_run=""
    while read -r location name; do
        file="${location%%:*}"
        listed=0
        grep -qxF "$file $name" "$exceptions" && listed=1
        if grep -qxF "$location" "$coverage_folder/functions_run.txt"; then
            if (( listed )); then
                echo "error: $location fn $name is run by a test now: remove '$file $name' from $exceptions." >&2
                failed=1
            fi
            total=$((total + 1)); run=$((run + 1))
        elif (( listed )); then
            excepted=$((excepted + 1))
        else
            total=$((total + 1))
            not_run+="  $location fn $name"$'\n'
        fi
    done < "$coverage_folder/functions_declared.txt"

    # A listed function that no longer exists (renamed, removed) must leave the list too.
    while read -r entry; do
        case "$entry" in ''|'#'*) continue ;; esac
        read -r file name <<< "$entry"
        if ! grep -qE "^$file:[0-9]+ $name\$" "$coverage_folder/functions_declared.txt"; then
            echo "error: '$entry' in $exceptions is not a function anymore: remove it." >&2
            failed=1
        fi
    done < "$exceptions"

    percent=$(( run * 100 / total ))
    if [[ -n "$not_run" ]]; then
        echo "functions no test runs (write a test, or list it in $exceptions if it only goes online or is a main function):"
        printf '%s' "$not_run"
    fi
    echo "coverage: tests run $run of $total functions ($percent%; minimum $minimum_percent%), $excepted listed in $exceptions."
    if (( percent < minimum_percent )); then
        echo "error: coverage below $minimum_percent%." >&2
        failed=1
    fi
    exit $failed

# Known vulnerabilities in dependencies (risk #10).
audit:
    cargo audit

# Everything to run before a commit (`coverage` runs the tests, instrumented).
ci: lint lint-web lint-sizes coverage audit
