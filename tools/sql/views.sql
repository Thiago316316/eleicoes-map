-- One view per table, so queries say `candidates` instead of a file path.
-- Loaded first by every `just check` command. The folder and years come from
-- the environment (DATA, YEAR, MESH_YEAR), which tools/check.just sets.
-- Column names and the TSE/IBGE columns they come from: docs/columns.md.

CREATE OR REPLACE VIEW social_links AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/declared_social_links_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW instagram_usernames AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/instagram_usernames_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW candidates AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/candidates_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW votes AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/votes_by_municipality_zone_' || getenv('YEAR') || '.parquet');
-- Registered voters by municipality, zone, gender, age band and schooling (step 11d).
CREATE OR REPLACE VIEW electorate_profile AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/electorate_profile_' || getenv('YEAR') || '.parquet');
-- The 2022 census per municipality (step 11e): religion of the 15+, urban/rural, literacy, income.
-- Joins with municipality_codes and municipalities on ibge_municipality_code.
CREATE OR REPLACE VIEW census_municipalities AS
    FROM read_parquet(getenv('DATA') || '/processed/ibge/census_municipalities_2022.parquet');
CREATE OR REPLACE VIEW municipality_codes AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/municipality_codes_' || getenv('YEAR') || '.parquet');
-- IBGE municipal mesh attributes (the shapes are in processed/tiles/).
-- Joins with municipality_codes on ibge_municipality_code.
CREATE OR REPLACE VIEW municipalities AS
    FROM read_parquet(getenv('DATA') || '/processed/ibge/municipalities_' || getenv('MESH_YEAR') || '.parquet');
-- Campaign finance: contracted expenses (one row per line item) and their payments.
-- Join them on expense_id; expenses join candidates on candidate_id. Amounts in centavos.
CREATE OR REPLACE VIEW campaign_expenses AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/campaign_expenses_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW campaign_expense_payments AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/campaign_expense_payments_' || getenv('YEAR') || '.parquet');
-- Meta Ad Library Report, linked to candidates (ingest-ads). Spend in whole reais, as
-- lower/upper bounds. Join with candidates on candidate_id; the two tables join on
-- (page_id, disclaimer).
CREATE OR REPLACE VIEW candidate_advertisers AS
    FROM read_parquet(getenv('DATA') || '/processed/meta/candidate_advertisers_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW candidate_advertiser_spend_by_state AS
    FROM read_parquet(getenv('DATA') || '/processed/meta/candidate_advertiser_spend_by_state_' || getenv('YEAR') || '.parquet');
-- Ads from the Ad Library API (ingest-ads, step 9c), one row per ad; ranges as lower/upper.
-- ad_delivery_by_region and ad_demographics join on ad_id; ads join candidates on candidate_id.
CREATE OR REPLACE VIEW ads AS
    FROM read_parquet(getenv('DATA') || '/processed/meta/ads_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW ad_delivery_by_region AS
    FROM read_parquet(getenv('DATA') || '/processed/meta/ad_delivery_by_region_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW ad_demographics AS
    FROM read_parquet(getenv('DATA') || '/processed/meta/ad_demographics_' || getenv('YEAR') || '.parquet');
-- Business Discovery (ingest-ig, step 10b): one row per declared username asked, and the posts
-- fetched. Followers are a snapshot of fetched_date. Join instagram_usernames on username.
-- The posts file only exists once something was fetched; the views fail until then.
CREATE OR REPLACE VIEW instagram_accounts AS
    FROM read_parquet(getenv('DATA') || '/processed/instagram/accounts_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW instagram_posts AS
    FROM read_parquet(getenv('DATA') || '/processed/instagram/posts_' || getenv('YEAR') || '.parquet');
-- Ad texts (ingest-ads, step 11b): one row per text of an ad (body, link title...); join ads on ad_id.
-- Empty until an ads fetch made after step 11b.
CREATE OR REPLACE VIEW ad_texts AS
    FROM read_parquet(getenv('DATA') || '/processed/meta/ad_texts_' || getenv('YEAR') || '.parquet');
-- Name search (ingest-ads, step 11c): the ads found by searching a candidate's ballot name; they mention
-- the candidate, for or against (not the candidate's own ads). Join ads on ad_id. Empty until fetched.
CREATE OR REPLACE VIEW ad_name_search_results AS
    FROM read_parquet(getenv('DATA') || '/processed/meta/ad_name_search_results_' || getenv('YEAR') || '.parquet');
-- The engine's links (step 12b, `just engine`): each ad that is a candidate's own, and the name
-- search hits that only mention a candidate. Join ads on ad_id, candidates on candidate_id.
CREATE OR REPLACE VIEW candidate_own_ads AS
    FROM read_parquet(getenv('DATA') || '/processed/engine/candidate_own_ads_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW candidate_mentions AS
    FROM read_parquet(getenv('DATA') || '/processed/engine/candidate_mentions_' || getenv('YEAR') || '.parquet');
-- What each post and ad has (step 12c): theme terms, themes, hashtags, @accounts, emojis, format.
-- item_kind 'post' joins instagram_posts on post_id = item_id; 'ad' joins ads on ad_id = item_id.
CREATE OR REPLACE VIEW item_elements AS
    FROM read_parquet(getenv('DATA') || '/processed/engine/item_elements_' || getenv('YEAR') || '.parquet');
