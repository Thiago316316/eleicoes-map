-- Step 12b, tried in DuckDB before the Rust (docs/ROADMAP.md): which ads are a candidate's own,
-- and which only mention them. The rules (docs/site_data.md §5, items):
--   own ad:  the disclaimer names the candidate (ads.candidate_id, from ingest-ads), or else the ad
--            runs on a page linked to that candidate alone (`own_page`). A page linked to more than
--            one candidate is shared: its unlinked ads go to no one.
--   mention: a name search hit (ad_name_search_results) that isn't the candidate's own ad. Dropped
--            when the name shows (text, page name, disclaimer) only inside another candidate's
--            ballot name (CADU DE LULA in LULA).
-- Names are compared with accents and case folded, as whole words.
-- The engine (`just link-ads`, crates/correlation-engine) is the reference. It also reads punctuation as a
-- space: 2026-12-10 it dropped 233 more hits (the page `DR. CELIO LULA DO BEM` is the candidate of that
-- ballot name) and found 9 more names in text (`FLAVIO, BOLSONARO`); own ads were the same, 316,492.

-- 1. The page of each linked advertiser, and how many candidates it has.
CREATE TEMP TABLE page_candidates AS
SELECT page_id, min(candidate_id) AS candidate_id, count(DISTINCT candidate_id) AS candidate_count
FROM candidate_advertisers GROUP BY page_id;

-- 2. Own ads: the disclaimer link first, then the page link.
CREATE TEMP TABLE own_ads AS
SELECT ads.ad_id,
       coalesce(ads.candidate_id, page_candidates.candidate_id) AS candidate_id,
       coalesce(ads.link_method, 'own_page') AS link_method
FROM ads LEFT JOIN page_candidates USING (page_id)
WHERE ads.candidate_id IS NOT NULL OR page_candidates.candidate_count = 1;

-- 3. What can be read of each ad, folded: its texts, page name and disclaimer.
CREATE TEMP TABLE ad_visible_text AS
SELECT ads.ad_id,
       strip_accents(upper(coalesce(string_agg(ad_texts.text, ' '), ''))) AS folded_text,
       strip_accents(upper(concat_ws(' ', any_value(ads.page_name), any_value(ads.disclaimer)))) AS folded_names
FROM ads LEFT JOIN ad_texts USING (ad_id)
WHERE ads.ad_id IN (SELECT ad_id FROM ad_name_search_results)
GROUP BY ads.ad_id;

-- 4. For each search term, the other ballot names that contain it as whole words (CADU DE LULA).
CREATE TEMP TABLE longer_names AS
SELECT search.folded_term,
       list(DISTINCT strip_accents(upper(candidates.ballot_name)))
           FILTER (WHERE candidates.ballot_name IS NOT NULL) AS folded_longer_names
FROM (SELECT DISTINCT strip_accents(upper(search_terms)) AS folded_term FROM ad_name_search_results) AS search
LEFT JOIN candidates
  ON regexp_matches(strip_accents(upper(candidates.ballot_name)),
                    '(^|[^A-Z0-9])' || search.folded_term || '($|[^A-Z0-9])')
 AND strip_accents(upper(candidates.ballot_name)) <> search.folded_term
GROUP BY search.folded_term;

-- 5. Each hit: where the name shows, then where it still shows with the longer names blanked out.
CREATE TEMP TABLE mention_hits AS
WITH hits AS (
    SELECT results.ad_id, results.candidate_id, results.search_terms,
           '(^|[^A-Z0-9])' || longer.folded_term || '($|[^A-Z0-9])' AS term_pattern,
           visible.folded_text, visible.folded_names,
           list_reduce(list_prepend(visible.folded_text, longer.folded_longer_names),
                       lambda text, name: replace(text, name, ' ')) AS text_left,
           list_reduce(list_prepend(visible.folded_names, longer.folded_longer_names),
                       lambda text, name: replace(text, name, ' ')) AS names_left
    FROM ad_name_search_results AS results
    JOIN ad_visible_text AS visible USING (ad_id)
    JOIN longer_names AS longer ON longer.folded_term = strip_accents(upper(results.search_terms))
)
SELECT ad_id, candidate_id, search_terms,
       regexp_matches(text_left, term_pattern) AS name_in_text,
       regexp_matches(names_left, term_pattern) AS name_in_page_names,
       regexp_matches(folded_text, term_pattern) OR regexp_matches(folded_names, term_pattern) AS name_shows
FROM hits;

-- 6. Mentions: hits that aren't the candidate's own ad, minus those inside another name only.
CREATE TEMP TABLE mentions AS
SELECT hits.ad_id, hits.candidate_id, hits.search_terms, own.candidate_id AS by_candidate_id, hits.name_in_text
FROM mention_hits AS hits
LEFT JOIN own_ads AS own USING (ad_id)
WHERE own.candidate_id IS DISTINCT FROM hits.candidate_id
  AND NOT (hits.name_shows AND NOT hits.name_in_text AND NOT hits.name_in_page_names);

-- Results.
SELECT link_method, count(*) AS own_ads, count(DISTINCT candidate_id) AS candidates
FROM own_ads GROUP BY ALL ORDER BY own_ads DESC;

SELECT count(*) AS unlinked_ads,
       count(*) FILTER (WHERE page_candidates.candidate_count > 1) AS on_shared_pages,
       count(*) FILTER (WHERE page_candidates.page_id IS NULL) AS on_pages_of_no_candidate
FROM ads LEFT JOIN page_candidates USING (page_id)
WHERE ads.ad_id NOT IN (SELECT ad_id FROM own_ads)
  AND ads.ad_id NOT IN (SELECT ad_id FROM ad_name_search_results);

SELECT search_terms, count(*) AS hits,
       count(*) FILTER (WHERE ad_id IN (SELECT ad_id FROM own_ads WHERE own_ads.candidate_id = mention_hits.candidate_id))
           AS own_ads_of_the_candidate,
       count(*) FILTER (WHERE name_shows AND NOT name_in_text AND NOT name_in_page_names)
           AS only_inside_another_name
FROM mention_hits GROUP BY ALL ORDER BY hits DESC;

SELECT search_terms, count(*) AS mentions, count(by_candidate_id) AS by_a_candidate,
       round(100 * avg(name_in_text::INT), 1) AS percent_name_in_text
FROM mentions GROUP BY ALL ORDER BY mentions DESC;
