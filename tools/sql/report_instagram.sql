-- Checks for the step 5 Instagram tables.
-- Run with:  just check report instagram
-- The views (social_links, instagram_usernames, candidates...) come from views.sql.

-- 1. Column names and types, as stored in Parquet.
DESCRIBE social_links;
DESCRIBE instagram_usernames;

-- 2. Outcome of step 4 for each declared link.
SELECT instagram_outcome, count(*) AS links
FROM social_links GROUP BY ALL ORDER BY links DESC;

-- 3. Candidates with at least one username, by their most certain source.
--    Alphabetical order would put 'bare_at' first, so the source is ranked
--    explicitly: link (most certain) = 1, text = 2, bare_at = 3.
SELECT best_source, count(*) AS candidates
FROM (
    SELECT candidate_id,
           arg_min(source, CASE source WHEN 'link' THEN 1 WHEN 'text' THEN 2 ELSE 3 END) AS best_source
    FROM instagram_usernames GROUP BY candidate_id
) GROUP BY ALL ORDER BY candidates DESC;

-- 4. Share of candidates with a username, per state (BR = presidential race).
SELECT social_links.state_abbreviation,
       count(DISTINCT social_links.candidate_id) AS candidates,
       count(DISTINCT instagram_usernames.candidate_id) AS with_username,
       round(100.0 * with_username / candidates, 1) AS percent
FROM social_links LEFT JOIN instagram_usernames USING (candidate_id)
GROUP BY ALL ORDER BY percent;

-- 5. Usernames declared by more than one candidate (shared party/campaign accounts?).
SELECT username, count(DISTINCT candidate_id) AS candidates, list(DISTINCT state_abbreviation) AS states
FROM instagram_usernames GROUP BY username HAVING candidates > 1
ORDER BY candidates DESC LIMIT 20;

-- 6. Values to review by hand: invalid handles and links with no handle.
SELECT instagram_outcome, declared_url FROM social_links
WHERE instagram_outcome IN ('invalid', 'no_handle')
ORDER BY instagram_outcome, declared_url LIMIT 40;
