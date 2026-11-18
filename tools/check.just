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
# - YEAR: which year's tables to open, e.g. `YEAR=2022 just check tables` later.
export DATA := env('ELEICOES_DATA_DIR', justfile_directory() / 'data')
export YEAR := env('YEAR', '2026')
# Year of the IBGE municipal mesh (the map shapes): the last one before the election.
export MESH := env('MESH', '2025')

# A plain variable (not exported): text that `{{ duckdb }}` pastes into the recipes.
# It starts DuckDB and runs ONE file first, tools/sql/views.sql, which only
# creates the views (candidatos, votos...). Each recipe then adds its own
# `-c` with the query to run.
duckdb := 'duckdb -no-agent -c ".read tools/sql/views.sql"'

# Every table: rows, columns, size.
tables:
    {{ duckdb }} -c ".read tools/sql/q/tables.sql"

# Columns and types of a table: links, usernames, candidatos, votos, municipios or malha.
schema $table:
    {{ duckdb }} -c "DESCRIBE FROM query_table(getenv('table'))"

# First rows of a table.
head $table $n='10':
    {{ duckdb }} -c "FROM query_table(getenv('table')) LIMIT getenv('n')::INT"

# Find candidates by name, e.g. `just check candidato "tarcisio"`.
candidato $name:
    {{ duckdb }} -c ".read tools/sql/q/candidato.sql"

# A candidate's best municipalities: `just check municipios <sq_candidato> [rows]`.
# Get the sq_candidato (first column) from `just check candidato "<name>"`.
municipios $sq $n='15':
    {{ duckdb }} -c ".read tools/sql/q/municipios.sql"

# Who declared an Instagram username, e.g. `just check instagram @lulaoficial`.
instagram $username:
    {{ duckdb }} -c ".read tools/sql/q/instagram.sql"

# Elected candidates of a state (BR = president), e.g. `just check eleitos sp`.
eleitos $uf:
    {{ duckdb }} -c ".read tools/sql/q/eleitos.sql"

# Run one of the checks in tools/sql/report_<name>.sql: instagram or results.
# `name` becomes part of a file path, so only the known names are accepted.
report $name:
    case "$name" in instagram|results) ;; *) echo "unknown report: $name (instagram or results)" >&2; exit 1 ;; esac
    {{ duckdb }} -c ".read tools/sql/report_$name.sql"

# Any query on the views, e.g. `just check sql "SELECT count(*) FROM votos"`.
sql $query:
    {{ duckdb }} -c "$query"

# Interactive DuckDB with the views ready (.quit to leave).
shell:
    duckdb -init tools/sql/views.sql
