-- Who declared the Instagram username $username, and how it was found.
SELECT u.username, u.source, c.sq_candidato, c.nm_urna_candidato, c.ds_cargo, c.sg_uf, c.sg_partido,
       any_value(c.eleito) AS eleito
FROM usernames u JOIN candidatos c USING (sq_candidato)
WHERE u.username = lower(ltrim(getenv('username'), '@'))
GROUP BY ALL
ORDER BY c.ds_cargo, c.nm_urna_candidato;
