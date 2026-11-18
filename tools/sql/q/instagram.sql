-- Who declared the Instagram username $username, and how it was found.
SELECT instagram_usernames.username, instagram_usernames.source, candidates.candidate_id,
       candidates.ballot_name, candidates.office_name, candidates.state_abbreviation,
       candidates.party_abbreviation, any_value(candidates.elected) AS elected
FROM instagram_usernames JOIN candidates USING (candidate_id)
WHERE instagram_usernames.username = lower(ltrim(getenv('username'), '@'))
GROUP BY ALL
ORDER BY candidates.office_name, candidates.ballot_name;
