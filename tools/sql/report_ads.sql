-- Checks for the Meta tables (candidate_advertisers, candidate_advertiser_spend_by_state).
-- Run with:  just check report ads
-- Report spend is in whole reais; TSE amounts are in centavos, divided by 100 here.

-- 1. Size, and how the links were found.
SELECT link_method, count(*) AS row_count, count(DISTINCT candidate_id) AS candidates,
       count(DISTINCT page_id) AS pages, sum(spend_lower_reais) AS lower_reais,
       sum(spend_upper_reais) AS upper_reais
FROM candidate_advertisers GROUP BY ROLLUP (link_method) ORDER BY link_method NULLS LAST;

-- 2. Joins and privacy. Expect 0 in the first two columns: every row is a candidate's
--    (#11), and every state row belongs to a national row. The third was 1 on the
--    2026-11-17 Report: Meta lists one page and disclaimer (Wagner Higa) twice, with
--    different amounts; both rows are kept as published.
SELECT
    (SELECT count(*) FROM candidate_advertisers
        ANTI JOIN (SELECT DISTINCT candidate_id FROM candidates) USING (candidate_id)) AS rows_without_candidate,
    (SELECT count(*) FROM candidate_advertiser_spend_by_state
        ANTI JOIN candidate_advertisers USING (candidate_id, page_id, disclaimer)) AS state_rows_without_national_row,
    (SELECT count(*) FROM (SELECT page_id, disclaimer FROM candidate_advertisers
        GROUP BY ALL HAVING count(*) > 1)) AS repeated_page_and_disclaimer;

-- 3. The states add up to the national figure. Expect 0 (or the repeated row of 2).
--    Each state is rounded to whole reais (the sum came out 1–2 reais short), and small
--    states can be `≤100`, so the ranges are compared with 1 real of slack per state.
SELECT count(*) AS advertisers_with_states,
       count(*) FILTER (WHERE national.spend_lower_reais > states.upper_reais + states.state_count
                           OR states.lower_reais > national.spend_upper_reais + states.state_count)
           AS states_do_not_add_up
FROM candidate_advertisers AS national
JOIN (SELECT page_id, disclaimer, count(*) AS state_count, sum(spend_lower_reais) AS lower_reais,
             sum(spend_upper_reais) AS upper_reais
      FROM candidate_advertiser_spend_by_state GROUP BY ALL) AS states USING (page_id, disclaimer);

-- 4. Pages shared by two or more candidates: their ads are split by disclaimer, never
--    credited to one candidate.
SELECT page_id, any_value(page_name) AS page_name, count(DISTINCT candidate_id) AS candidates,
       string_agg(DISTINCT candidates.ballot_name, ', ') AS ballot_names
FROM candidate_advertisers
JOIN (SELECT DISTINCT candidate_id, ballot_name FROM candidates) AS candidates USING (candidate_id)
WHERE page_shared_with_other_candidates
GROUP BY page_id ORDER BY candidates DESC, page_id;

-- The TSE side for 5–7: paid boosting (20420000) to Meta, directly (CNPJ root 13347016)
-- or through the processors dLocal and EBANX. See report_finance.sql.
CREATE OR REPLACE TEMP VIEW declared_meta_spend AS
    SELECT candidate_id, sum(contracted_amount_cents) / 100 AS declared_reais
    FROM campaign_expenses
    WHERE expense_category_code = 20420000
      AND (supplier_cnpj LIKE '13347016%' OR supplier_cnpj IN ('25021356000132', '24080493000185'))
    GROUP BY candidate_id;
CREATE OR REPLACE TEMP VIEW report_spend AS
    SELECT candidate_id, sum(spend_lower_reais) AS lower_reais, sum(spend_upper_reais) AS upper_reais
    FROM candidate_advertisers GROUP BY candidate_id;

-- 5. Meta's figure against what campaigns declared to the TSE, per office. On the
--    2026-11-17 Report: correlation 0.998, and a median ratio of 0.878 for every office.
--    1 / 0.878 = 1.139, which fits taxes added on top of Meta's invoices (PIS/COFINS
--    9.25% + ISS 2.9% = 12.15% of the total). A guess until checked on a real invoice.
SELECT candidates.office_name, count(*) AS candidates_in_both,
       round(corr(report_spend.lower_reais, declared_reais), 3) AS correlation,
       round(sum(report_spend.lower_reais) / sum(declared_reais), 3) AS report_over_declared,
       round(median(report_spend.lower_reais / declared_reais), 3) AS median_ratio
FROM report_spend
JOIN declared_meta_spend USING (candidate_id)
JOIN (SELECT DISTINCT candidate_id, office_name FROM candidates) AS candidates USING (candidate_id)
WHERE declared_reais > 0
GROUP BY ROLLUP (candidates.office_name) ORDER BY candidates_in_both DESC;

-- 6. What's still missing on each side: declared to the TSE with no Report link (the
--    rules missed them, or the ads ran under a page/disclaimer we can't tie to them),
--    and in the Report with nothing declared yet (accounts still being filed?).
SELECT 'declared, not in the Report' AS side, count(*) AS candidates, sum(declared_reais) AS reais,
       median(declared_reais) AS median_reais
FROM declared_meta_spend ANTI JOIN report_spend USING (candidate_id)
UNION ALL
SELECT 'in the Report, not declared', count(*), sum(lower_reais), median(lower_reais)
FROM report_spend ANTI JOIN declared_meta_spend USING (candidate_id);

-- 7. The biggest spenders, both sides.
SELECT candidates.ballot_name, candidates.office_name, candidates.state_abbreviation,
       report_spend.lower_reais AS report_reais, declared_meta_spend.declared_reais
FROM report_spend
LEFT JOIN declared_meta_spend USING (candidate_id)
JOIN (SELECT DISTINCT candidate_id, ballot_name, office_name, state_abbreviation FROM candidates) AS candidates
    USING (candidate_id)
ORDER BY report_reais DESC LIMIT 15;

-- API ads (step 9c). They cover only the sample pages fetched so far.

-- 8. Size, and links by disclaimer. Unlinked ads are other advertisers on a candidate's
--    page (a party) or a disclaimer the rules can't read.
SELECT sample, count(*) AS ads, count(*) FILTER (WHERE candidate_id IS NOT NULL) AS linked_ads,
       count(DISTINCT page_id) AS pages, sum(spend_lower_reais) AS spend_lower_reais,
       sum(spend_upper_reais) AS spend_upper_reais,
       count(*) FILTER (WHERE spend_lower_reais IS NULL) AS ads_without_spend,
       count(*) FILTER (WHERE ad_id NOT IN (SELECT ad_id FROM ad_delivery_by_region)) AS ads_without_regions
FROM ads GROUP BY ALL ORDER BY sample;

-- 9. Shares add up to 1 per ad. Expect 0 in both columns (allowing rounding).
SELECT
    (SELECT count(*) FROM (SELECT ad_id FROM ad_delivery_by_region GROUP BY ad_id
        HAVING abs(sum(impression_share) - 1) > 0.001)) AS region_shares_not_1,
    (SELECT count(*) FROM (SELECT ad_id FROM ad_demographics GROUP BY ad_id
        HAVING abs(sum(impression_share) - 1) > 0.001)) AS demographic_shares_not_1;

-- 10. API against the Report, per page and disclaimer. Expect the same ad count, and the
--     Report's spend within the sum of the API's ranges (true for every row on 2026-11-21).
SELECT ads.page_name, ads.disclaimer, count(*) AS api_ads, any_value(report.ad_count) AS report_ads,
       sum(ads.spend_lower_reais) AS api_lower_reais, any_value(report.spend_lower_reais) AS report_reais,
       sum(ads.spend_upper_reais) AS api_upper_reais,
       any_value(report.spend_lower_reais) BETWEEN sum(ads.spend_lower_reais) AND sum(ads.spend_upper_reais)
           AS report_within_range
FROM ads
LEFT JOIN candidate_advertisers AS report USING (page_id, disclaimer)
GROUP BY ALL ORDER BY api_ads DESC;

-- 11. Spend per state, two ways, for the linked API ads: each ad's spend range times its
--     share of impressions in the state, against the Report's spend in that state. They are
--     different measures (a share of impressions is not a share of spend), so this shows how
--     close they come, not an equality.
SELECT ads.candidate_id, regions.state_abbreviation,
       round(sum(ads.spend_lower_reais * regions.impression_share)) AS api_lower_reais,
       round(sum(ads.spend_upper_reais * regions.impression_share)) AS api_upper_reais,
       any_value(report.report_reais) AS report_reais
FROM ads
JOIN ad_delivery_by_region AS regions USING (ad_id)
LEFT JOIN (SELECT candidate_id, state_abbreviation, sum(spend_lower_reais) AS report_reais
           FROM candidate_advertiser_spend_by_state GROUP BY ALL) AS report
    USING (candidate_id, state_abbreviation)
WHERE ads.candidate_id IS NOT NULL AND regions.state_abbreviation IN ('SP', 'MG', 'RJ', 'BA', 'RR')
GROUP BY ALL ORDER BY ads.candidate_id, report_reais DESC;
