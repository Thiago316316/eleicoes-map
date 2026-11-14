-- Inspect the step 5 Parquet files with DuckDB.
-- Run from the workspace root:   duckdb -c ".read sql/inspect_instagram_2026.sql"
-- Or open `duckdb` and paste the queries one by one.

CREATE OR REPLACE VIEW links AS
    SELECT * FROM 'data/processed/tse/rede_social_candidato_2026.parquet';
CREATE OR REPLACE VIEW usernames AS
    SELECT * FROM 'data/processed/tse/instagram_usernames_2026.parquet';

-- 1. Column names and types, as stored in Parquet.
DESCRIBE links;
DESCRIBE usernames;

-- 2. Outcome of step 4 for each declared link.
SELECT ig_outcome, count(*) AS links
FROM links GROUP BY ALL ORDER BY links DESC;

-- 3. Candidates with at least one username, by their most certain source.
--    Alphabetical order would put 'bare_at' first, so the source is ranked
--    explicitly: link (most certain) = 1, text = 2, bare_at = 3.
SELECT best_source, count(*) AS candidates
FROM (
    SELECT sq_candidato,
           arg_min(source, CASE source WHEN 'link' THEN 1 WHEN 'text' THEN 2 ELSE 3 END) AS best_source
    FROM usernames GROUP BY sq_candidato
) GROUP BY ALL ORDER BY candidates DESC;

-- 4. Share of candidates with a username, per state (BR = presidential race).
SELECT l.sg_uf,
       count(DISTINCT l.sq_candidato) AS candidates,
       count(DISTINCT u.sq_candidato) AS with_username,
       round(100.0 * count(DISTINCT u.sq_candidato) / count(DISTINCT l.sq_candidato), 1) AS pct
FROM links l LEFT JOIN usernames u USING (sq_candidato)
GROUP BY ALL ORDER BY pct;

-- 5. Usernames declared by more than one candidate (shared party/campaign accounts?).
SELECT username, count(DISTINCT sq_candidato) AS candidates, list(DISTINCT sg_uf) AS states
FROM usernames GROUP BY username HAVING candidates > 1
ORDER BY candidates DESC LIMIT 20;

-- 6. Values to review by hand: invalid handles and links with no handle.
SELECT ig_outcome, ds_url FROM links
WHERE ig_outcome IN ('invalid', 'no_handle')
ORDER BY ig_outcome, ds_url LIMIT 40;
