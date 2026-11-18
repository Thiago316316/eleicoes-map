-- Elected candidates in state $state (BR = president), with their Instagram usernames.
SELECT candidates.office_name, candidates.ballot_name, candidates.party_abbreviation, candidates.round_result,
       string_agg(instagram_usernames.username, ', ' ORDER BY instagram_usernames.username) AS instagram
FROM candidates LEFT JOIN instagram_usernames USING (candidate_id)
WHERE candidates.elected AND candidates.state_abbreviation = upper(getenv('state'))
GROUP BY candidates.office_code, candidates.office_name, candidates.ballot_name,
         candidates.party_abbreviation, candidates.round_result
ORDER BY candidates.office_code, candidates.ballot_name;
