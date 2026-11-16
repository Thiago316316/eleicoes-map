-- Candidates whose ballot or full name contains $name (accents and case ignored).
-- One row per candidate per round, with their Instagram usernames and valid votes.
SELECT c.sq_candidato, c.nm_urna_candidato, c.ds_cargo, c.sg_uf, c.sg_partido, c.nr_turno,
       c.ds_sit_tot_turno AS resultado,
       (SELECT string_agg(u.username, ', ') FROM usernames u WHERE u.sq_candidato = c.sq_candidato) AS instagram,
       (SELECT sum(v.qt_votos_nominais_validos) FROM votos v
         WHERE v.sq_candidato = c.sq_candidato AND v.nr_turno = c.nr_turno) AS votos
FROM candidatos c
WHERE strip_accents(c.nm_urna_candidato || ' ' || c.nm_candidato) ILIKE '%' || strip_accents(getenv('name')) || '%'
ORDER BY votos DESC NULLS LAST
LIMIT 30;
