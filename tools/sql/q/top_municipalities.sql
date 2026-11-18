-- A candidate's best municipalities (by candidate_id), per round, with the share
-- of the candidate's votes there. Votes abroad (state ZZ) show up as cities too.
-- Careful: don't name a column `votes` here; that's also the view's name, and
-- DuckDB would read `votes` as the view's whole row.
-- Stop with a clear message if $candidate_id isn't a candidate (e.g. a row count typed by mistake).
SELECT CASE WHEN NOT EXISTS (FROM candidates WHERE candidate_id = getenv('candidate_id')::UBIGINT)
            THEN error('no candidate with candidate_id = ' || getenv('candidate_id')
                       || '. Usage: just check top-municipalities <candidate_id> [rows]; '
                       || 'find the id with: just check candidate "<name>"')
       END AS candidate_exists;

WITH votes_per_municipality AS (
    SELECT round_number, state_abbreviation, municipality_name, tse_municipality_code,
           sum(valid_nominal_votes)::BIGINT AS valid_votes
    FROM votes
    WHERE candidate_id = getenv('candidate_id')::UBIGINT
    GROUP BY ALL
)
SELECT *,
       round(100.0 * valid_votes / sum(valid_votes) OVER (PARTITION BY round_number), 2)
           AS percent_of_candidate_votes
FROM votes_per_municipality
QUALIFY row_number() OVER (PARTITION BY round_number ORDER BY valid_votes DESC) <= getenv('rows')::INT
ORDER BY round_number, valid_votes DESC;
