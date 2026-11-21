-- One candidate's Meta ads, from the Ad Library Report: $candidate_id
-- (get it from `just check candidate "<name>"`). Spend in whole reais, lower–upper.

-- 1. Pages and "paid for by" texts linked to the candidate, and how each was linked.
SELECT page_id, page_name, disclaimer, link_method, page_shared_with_other_candidates AS shared_page,
       spend_lower_reais, spend_upper_reais, ad_count, report_date
FROM candidate_advertisers
WHERE candidate_id = getenv('candidate_id')::UBIGINT
ORDER BY spend_lower_reais DESC;

-- 2. Meta's total against the paid boosting declared to the TSE (Meta + dLocal + EBANX).
--    Meta's figure was about 0.878 of the declared one (see report_ads.sql, query 5).
SELECT
    (SELECT sum(spend_lower_reais) FROM candidate_advertisers
      WHERE candidate_id = getenv('candidate_id')::UBIGINT) AS report_lower_reais,
    (SELECT sum(spend_upper_reais) FROM candidate_advertisers
      WHERE candidate_id = getenv('candidate_id')::UBIGINT) AS report_upper_reais,
    (SELECT sum(contracted_amount_cents) / 100 FROM campaign_expenses
      WHERE candidate_id = getenv('candidate_id')::UBIGINT
        AND expense_category_code = 20420000
        AND (supplier_cnpj LIKE '13347016%' OR supplier_cnpj IN ('25021356000132', '24080493000185')))
        AS declared_to_tse_reais;

-- 3. Where the money reached people: spend per state, all linked pages together.
SELECT coalesce(state_abbreviation, '(unknown)') AS state, sum(spend_lower_reais) AS lower_reais,
       sum(spend_upper_reais) AS upper_reais,
       round(100 * sum(spend_lower_reais) / sum(sum(spend_lower_reais)) OVER (), 1) AS percent
FROM candidate_advertiser_spend_by_state
WHERE candidate_id = getenv('candidate_id')::UBIGINT
GROUP BY ALL ORDER BY lower_reais DESC;
