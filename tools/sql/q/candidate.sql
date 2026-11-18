-- Candidates whose ballot or full name contains $name (accents and case ignored).
-- One row per candidate per round, with their Instagram usernames and valid votes.
SELECT candidates.candidate_id, candidates.ballot_name, candidates.office_name,
       candidates.state_abbreviation, candidates.party_abbreviation, candidates.round_number,
       candidates.round_result,
       (SELECT string_agg(instagram_usernames.username, ', ') FROM instagram_usernames
         WHERE instagram_usernames.candidate_id = candidates.candidate_id) AS instagram,
       (SELECT sum(votes.valid_nominal_votes) FROM votes
         WHERE votes.candidate_id = candidates.candidate_id
           AND votes.round_number = candidates.round_number) AS valid_votes
FROM candidates
WHERE strip_accents(candidates.ballot_name || ' ' || candidates.candidate_name)
      ILIKE '%' || strip_accents(getenv('name')) || '%'
ORDER BY valid_votes DESC NULLS LAST
LIMIT 30;
