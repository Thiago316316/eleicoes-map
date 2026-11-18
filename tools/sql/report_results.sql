-- Checks for the step 6–7 tables (candidates, votes per municipality/zone, codes, mesh).
-- Run with:  just check report results
-- The views (candidates, votes, municipality_codes, municipalities...) come from views.sql.

-- 1. Every vote row has its candidate (same candidate and round). Expect 0.
SELECT count(*) AS vote_rows_without_candidate
FROM votes ANTI JOIN candidates USING (candidate_id, round_number);

-- 2. Presidential result per round (only candidates above 3% of valid votes).
SELECT * FROM (
    SELECT votes.round_number, candidates.ballot_name, candidates.party_abbreviation,
           sum(votes.valid_nominal_votes) AS valid_votes, any_value(candidates.elected) AS elected
    FROM votes JOIN candidates USING (candidate_id, round_number)
    WHERE votes.office_code = 1
    GROUP BY votes.round_number, candidates.ballot_name, candidates.party_abbreviation
)
QUALIFY 100.0 * valid_votes / sum(valid_votes) OVER (PARTITION BY round_number) > 3
ORDER BY round_number, valid_votes DESC;

-- 3. Elected per office, and how many of them have an Instagram username.
--    count(DISTINCT ...): a candidate with 2 usernames would otherwise count twice.
SELECT candidates.office_name,
       count(DISTINCT candidates.candidate_id) AS elected_candidates,
       count(DISTINCT instagram_usernames.candidate_id) AS with_instagram,
       round(100.0 * with_instagram / elected_candidates, 1) AS percent
FROM candidates LEFT JOIN instagram_usernames USING (candidate_id)
WHERE candidates.elected
GROUP BY ALL ORDER BY elected_candidates DESC;

-- 4. Elected federal deputies per state (513 seats in total; AP was 0 on 2026-11-14).
SELECT state_abbreviation, count(*) FILTER (WHERE elected) AS elected_candidates
FROM candidates WHERE office_code = 6
GROUP BY ALL ORDER BY state_abbreviation;

-- 5. Votes cast abroad (state_abbreviation = 'ZZ'): not on the Brazil map.
SELECT state_abbreviation = 'ZZ' AS abroad, count(*) AS row_count, sum(valid_nominal_votes) AS valid_votes
FROM votes GROUP BY ALL;

-- 6. Votes by type: valid vs annulled (incl. "sub judice", pending in court).
SELECT round_number, vote_destination_type, count(*) AS row_count,
       sum(nominal_votes) AS all_votes, sum(valid_nominal_votes) AS valid_votes
FROM votes GROUP BY ALL ORDER BY round_number, all_votes DESC;

-- 7. Example for the map: the elected SP governor's best municipalities (TSE codes).
SELECT candidates.ballot_name, votes.state_abbreviation, votes.municipality_name,
       sum(votes.valid_nominal_votes) AS valid_votes
FROM votes JOIN candidates USING (candidate_id, round_number)
WHERE candidates.office_code = 3 AND candidates.elected AND candidates.state_abbreviation = 'SP'
GROUP BY ALL ORDER BY valid_votes DESC LIMIT 10;

-- 8. Every municipality with votes has an IBGE code (step 7a). Expect 0; ZZ (abroad) has none by design.
SELECT count(DISTINCT votes.tse_municipality_code) AS municipalities_without_ibge_code
FROM votes ANTI JOIN municipality_codes USING (tse_municipality_code)
WHERE votes.state_abbreviation <> 'ZZ';

-- 9. Names that differ between the TSE and the IBGE (spelling/accents): same municipality, same codes.
SELECT state_abbreviation, tse_municipality_name, ibge_municipality_name FROM municipality_codes
WHERE tse_municipality_name <> ibge_municipality_name ORDER BY state_abbreviation LIMIT 10;

-- 10. Every TSE municipality has a shape in the IBGE mesh (step 7b). Expect 0.
SELECT count(*) AS municipalities_without_shape
FROM municipality_codes ANTI JOIN municipalities USING (ibge_municipality_code);
