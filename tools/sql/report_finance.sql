-- Checks for the campaign finance tables (campaign_expenses, campaign_expense_payments).
-- Run with:  just check report finance
-- Amounts are in centavos; divided by 100 here to read as reais.

-- 1. Size and totals. Equal to the CSVs on 2026-11-20: 1,789,576 expense rows
--    (R$ 6,697,994,227.96) and 2,007,869 payments (R$ 6,494,692,242.22).
SELECT 'contracted expenses' AS table_name, count(*) AS row_count,
       count(DISTINCT candidate_id) AS candidates, sum(contracted_amount_cents) / 100 AS reais
FROM campaign_expenses
UNION ALL
SELECT 'payments', count(*), NULL, sum(paid_amount_cents) / 100
FROM campaign_expense_payments;

-- 2. Joins. Expect 0 in every column.
SELECT
    (SELECT count(*) FROM campaign_expenses ANTI JOIN candidates USING (candidate_id, round_number))
        AS expense_rows_without_candidate,
    (SELECT count(*) FROM campaign_expense_payments
        ANTI JOIN (SELECT DISTINCT expense_id FROM campaign_expenses) USING (expense_id))
        AS payments_without_expense,
    -- Each candidate has one accounts report (Final, Parcial or Relatório Financeiro),
    -- so summing all rows never counts two versions of the same accounts.
    (SELECT count(*) FROM (SELECT candidate_id FROM campaign_expenses
        GROUP BY candidate_id HAVING count(DISTINCT accounts_report_id) > 1))
        AS candidates_with_two_reports;

-- 3. Report versions. Candidates without a Final report are still filing.
SELECT accounts_report_type, round_number, count(*) AS row_count, count(DISTINCT candidate_id) AS candidates
FROM campaign_expenses GROUP BY ALL ORDER BY ALL;

-- 4. Privacy (risk #11). Expect 0 in both columns.
SELECT
    count(*) FILTER (WHERE supplier_type = 'PESSOA FÍSICA'
                     AND (supplier_cnpj IS NOT NULL OR supplier_name IS NOT NULL
                          OR supplier_registered_name IS NOT NULL)) AS person_rows_with_identity,
    count(*) FILTER (WHERE regexp_matches(concat_ws(' ', supplier_name, supplier_registered_name),
                                          '[0-9][0-9./-]{6,}[0-9]')) AS names_with_a_document_number
FROM campaign_expenses;

-- 5. Payment ids that appear more than once. On 2026-11-20: 26 ids, every copy
--    identical (in the TSE CSV too). Kept as published; this shows what they weigh.
SELECT count(*) AS repeated_payment_ids, sum(extra_copies) AS extra_rows,
       sum(extra_copies * paid_amount_cents) / 100 AS reais_in_extra_rows
FROM (SELECT payment_id, count(*) - 1 AS extra_copies, any_value(paid_amount_cents) AS paid_amount_cents
      FROM campaign_expense_payments GROUP BY payment_id HAVING count(*) > 1);

-- 6. The biggest expense categories.
SELECT expense_category_code, expense_category, count(*) AS row_count,
       sum(contracted_amount_cents) / 100 AS reais
FROM campaign_expenses GROUP BY ALL ORDER BY reais DESC LIMIT 10;

-- 7. Paid boosting ("Impulsionamento de Conteúdos", 20420000) by supplier.
--    Meta: CNPJ root 13347016 (two branches). dLocal and EBANX are payment
--    processors; the descriptions that name a platform name only Facebook, Meta or
--    Instagram (checked on the raw CSV, 2026-11-20).
SELECT supplier_cnpj, any_value(supplier_registered_name) AS registered_name,
       count(DISTINCT candidate_id) AS candidates, sum(contracted_amount_cents) / 100 AS reais
FROM campaign_expenses WHERE expense_category_code = 20420000
GROUP BY supplier_cnpj ORDER BY reais DESC LIMIT 10;

-- 8. Paid boosting per presidential candidate, Meta directly and through processors.
SELECT candidates.ballot_name, candidates.party_abbreviation,
       sum(contracted_amount_cents) FILTER (WHERE supplier_cnpj LIKE '13347016%') / 100 AS meta_reais,
       sum(contracted_amount_cents) FILTER (WHERE supplier_cnpj IN ('25021356000132', '24080493000185')) / 100
           AS processors_reais,
       sum(contracted_amount_cents) / 100 AS all_boosting_reais
FROM campaign_expenses
JOIN (SELECT DISTINCT candidate_id, ballot_name, party_abbreviation FROM candidates) AS candidates USING (candidate_id)
WHERE campaign_expenses.office_code = 1 AND expense_category_code = 20420000
GROUP BY ALL ORDER BY all_boosting_reais DESC;
