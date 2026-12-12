# DuckDB checks on the Parquet tables in data/processed/.
# Run from anywhere in the project:  just check <command>   (list: just --list check)
#
# Values you type (names, usernames) are passed to DuckDB as environment
# variables and read with getenv(), never pasted into the SQL text. So a name
# like D'ÁVILA can't break the query (that would be SQL injection).

# Recipes in a module run from its folder (tools/); run from the workspace root
# instead, so the paths below (tools/sql/...) work wherever you type `just`.
set working-directory := '..'

# `export NAME := value` sets a variable AND passes it to every command as an
# environment variable. views.sql reads them with getenv('DATA') / getenv('YEAR').
# `env('X', default)`: the value of $X if you set it, otherwise the default.
# - DATA: the data folder; same rule as files::data_root() ($ELEICOES_DATA_DIR or <workspace>/data).
#   justfile_directory() is the folder of the main justfile (the workspace root).
# - YEAR: which election year's tables to open, e.g. `YEAR=2022 just check tables` later.
export DATA := env('ELEICOES_DATA_DIR', justfile_directory() / 'data')
export YEAR := env('YEAR', '2026')
# Year of the IBGE municipal mesh (the map shapes): the last one before the election.
export MESH_YEAR := env('MESH_YEAR', '2025')

# A plain variable (not exported): text that `{{ duckdb_with_views }}` pastes into
# the recipes. It starts DuckDB and runs ONE file first, tools/sql/views.sql,
# which only creates the views (candidates, votes...). Each recipe then adds
# its own `-c` with the query to run.
duckdb_with_views := 'duckdb -no-agent -c ".read tools/sql/views.sql"'

# Every table: rows, columns, size.
tables:
    {{ duckdb_with_views }} -c ".read tools/sql/q/tables.sql"

# Views: social_links, instagram_usernames, candidates, votes, electorate_profile, census_municipalities, municipality_codes, municipalities,
# campaign_expenses, campaign_expense_payments, candidate_advertisers, candidate_advertiser_spend_by_state,
# ads, ad_delivery_by_region, ad_demographics, ad_texts, ad_name_search_results, instagram_accounts, instagram_posts,
# candidate_own_ads, candidate_mentions, item_elements.
# Columns and types of a view (list in tools/sql/views.sql).
schema $view:
    {{ duckdb_with_views }} -c "DESCRIBE FROM query_table(getenv('view'))"

# First rows of a view.
head $view $rows='10':
    {{ duckdb_with_views }} -c "FROM query_table(getenv('view')) LIMIT getenv('rows')::INT"

# Find candidates by name, e.g. `just check candidate "tarcisio"`.
candidate $name:
    {{ duckdb_with_views }} -c ".read tools/sql/q/candidate.sql"

# Get the candidate_id (first column) from `just check candidate "<name>"`.
# A candidate's best municipalities: `just check top-municipalities <candidate_id> [rows]`.
top-municipalities $candidate_id $rows='15':
    {{ duckdb_with_views }} -c ".read tools/sql/q/top_municipalities.sql"

# A candidate's Meta ads (Ad Library Report): pages, total vs the TSE, spend per state.
# Get the candidate_id (first column) from `just check candidate "<name>"`, e.g. `just check ads 280002542548` (Lula).
ads $candidate_id:
    {{ duckdb_with_views }} -c ".read tools/sql/q/ads.sql"

# Who declared an Instagram username, e.g. `just check instagram @lulaoficial`.
instagram $username:
    {{ duckdb_with_views }} -c ".read tools/sql/q/instagram.sql"

# Elected candidates of a state (BR = president), e.g. `just check elected sp`.
elected $state:
    {{ duckdb_with_views }} -c ".read tools/sql/q/elected.sql"

# `name` becomes part of a file path, so only the known names are accepted.
# Run one of the checks in tools/sql/report_<name>.sql: instagram, results, finance or ads.
report $name:
    case "$name" in instagram|results|finance|ads) ;; *) echo "unknown report: $name (instagram, results, finance or ads)" >&2; exit 1 ;; esac
    {{ duckdb_with_views }} -c ".read tools/sql/report_$name.sql"

# Any query on the views, e.g. `just check sql "SELECT count(*) FROM votes"`.
sql $query:
    {{ duckdb_with_views }} -c "$query"

# Interactive DuckDB with the views ready (.quit to leave).
shell:
    duckdb -init tools/sql/views.sql

# Step 12b tried in SQL: own ads per link method, unlinked ads, and the name search hits kept as mentions.
# The engine (`just engine`) is the reference; this query checks it from another side.
links:
    {{ duckdb_with_views }} -c ".read tools/sql/q/links.sql"
