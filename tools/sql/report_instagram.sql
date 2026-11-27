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

-- Step 10b: Business Discovery tables (instagram_accounts, instagram_posts).

-- 7. Each username asked: outcome, the snapshot counts, and what was fetched.
--    posts_fetched < media_count is expected: only posts since the sample's start (plus one page).
SELECT username, outcome, profile_name, followers_count, media_count, posts_fetched, fetched_date
FROM instagram_accounts ORDER BY followers_count DESC NULLS LAST;

-- 8. Joins and duplicates. Expect 0, 0, 0, 0.
SELECT
    (SELECT count(*) FROM instagram_accounts
      WHERE username NOT IN (SELECT username FROM instagram_usernames)) AS accounts_nobody_declared,
    (SELECT count(*) FROM instagram_posts
      WHERE username NOT IN (SELECT username FROM instagram_accounts WHERE outcome = 'fetched')) AS posts_without_account,
    (SELECT count(*) - count(DISTINCT (post_id, sample)) FROM instagram_posts) AS repeated_posts,
    (SELECT count(*) FROM instagram_accounts a
      WHERE posts_fetched <> (SELECT count(*) FROM instagram_posts p
                              WHERE p.username = a.username AND p.sample = a.sample)) AS posts_fetched_mismatch;

-- 9. Did each account's fetch reach the sample's start (2026-01-01 for president_2026_round_2; 2026-08-16 before step 11)?
--    oldest_post after the start with posts_fetched < media_count would mean a fetch stopped early.
SELECT username, min(published_date) AS oldest_post, max(published_date) AS newest_post,
       count(*) AS posts, any_value(media_count) AS media_count
FROM instagram_posts JOIN instagram_accounts USING (username, sample)
GROUP BY ALL ORDER BY oldest_post DESC;

-- 10. Hidden counts and formats: posts with likes hidden, per media type and product.
SELECT media_type, media_product_type, count(*) AS posts,
       count(*) FILTER (WHERE like_count IS NULL) AS likes_hidden,
       count(*) FILTER (WHERE comments_count IS NULL) AS comments_hidden
FROM instagram_posts GROUP BY ALL ORDER BY posts DESC;

-- 11. Posts, likes and comments per week, from the start of the year to the 2nd round (2026-10-25),
--     all accounts together (likes and comments as of fetched_date, not of that week).
SELECT date_trunc('week', published_date::DATE) AS week, count(*) AS posts,
       sum(like_count) AS likes, sum(comments_count) AS comments
FROM instagram_posts WHERE published_date BETWEEN '2026-01-01' AND '2026-10-25'
GROUP BY ALL ORDER BY week;

-- 12. Which candidate declared each fetched account (an account can be declared by several).
SELECT instagram_accounts.username, candidates.ballot_name, candidates.party_abbreviation,
       instagram_accounts.followers_count,
       count(instagram_posts.post_id) FILTER (WHERE instagram_posts.published_date BETWEEN '2026-08-16' AND '2026-10-25') AS campaign_posts
FROM instagram_accounts
JOIN instagram_usernames USING (username)
JOIN (SELECT DISTINCT candidate_id, ballot_name, party_abbreviation FROM candidates WHERE office_code = 1) candidates
    USING (candidate_id)
LEFT JOIN instagram_posts USING (username, sample)
GROUP BY ALL ORDER BY candidates.ballot_name, campaign_posts DESC;
