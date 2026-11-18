-- Elected candidates in state $uf (BR = president), with their Instagram usernames.
SELECT c.ds_cargo, c.nm_urna_candidato, c.sg_partido, c.ds_sit_tot_turno AS resultado,
       string_agg(u.username, ', ' ORDER BY u.username) AS instagram
FROM candidatos c LEFT JOIN usernames u USING (sq_candidato)
WHERE c.eleito AND c.sg_uf = upper(getenv('uf'))
GROUP BY c.cd_cargo, c.ds_cargo, c.nm_urna_candidato, c.sg_partido, c.ds_sit_tot_turno
ORDER BY c.cd_cargo, c.nm_urna_candidato;
