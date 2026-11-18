-- Checks for the step 6 tables (candidates and votes per municipality/zone).
-- Run with:  just check report results
-- The views (links, usernames, candidatos, votos, municipios, malha) come from views.sql.

-- 1. Every vote row has its candidate (same candidate and round). Expect 0.
SELECT count(*) AS vote_rows_without_candidate
FROM votos ANTI JOIN candidatos USING (sq_candidato, nr_turno);

-- 2. Presidential result per round (only candidates above 3% of valid votes).
SELECT * FROM (
    SELECT v.nr_turno, c.nm_urna_candidato, c.sg_partido,
           sum(v.qt_votos_nominais_validos) AS votos, any_value(c.eleito) AS eleito
    FROM votos v JOIN candidatos c USING (sq_candidato, nr_turno)
    WHERE v.cd_cargo = 1
    GROUP BY v.nr_turno, c.nm_urna_candidato, c.sg_partido
)
QUALIFY 100.0 * votos / sum(votos) OVER (PARTITION BY nr_turno) > 3
ORDER BY nr_turno, votos DESC;

-- 3. Elected per office, and how many of them have an Instagram username.
--    count(DISTINCT ...): a candidate with 2 usernames would otherwise count twice.
SELECT c.ds_cargo,
       count(DISTINCT c.sq_candidato) AS eleitos,
       count(DISTINCT u.sq_candidato) AS com_instagram,
       round(100.0 * com_instagram / eleitos, 1) AS pct
FROM candidatos c LEFT JOIN usernames u USING (sq_candidato)
WHERE c.eleito
GROUP BY ALL ORDER BY eleitos DESC;

-- 4. Elected federal deputies per state (513 seats in total; AP was 0 on 2026-11-14).
SELECT sg_uf, count(*) FILTER (WHERE eleito) AS eleitos
FROM candidatos WHERE cd_cargo = 6
GROUP BY ALL ORDER BY sg_uf;

-- 5. Votes cast abroad (sg_uf = 'ZZ'): not on the Brazil map.
SELECT sg_uf = 'ZZ' AS abroad, count(*) AS rows_, sum(qt_votos_nominais_validos) AS validos
FROM votos GROUP BY ALL;

-- 6. Votes by type: valid vs annulled (incl. "sub judice", pending in court).
SELECT nr_turno, nm_tipo_destinacao_votos, count(*) AS rows_,
       sum(qt_votos_nominais) AS votos, sum(qt_votos_nominais_validos) AS validos
FROM votos GROUP BY ALL ORDER BY nr_turno, votos DESC;

-- 7. Example for the map: a candidate's best municipalities (TSE codes; IBGE codes come in step 7).
SELECT c.nm_urna_candidato, v.sg_uf, v.nm_municipio, sum(v.qt_votos_nominais_validos) AS votos
FROM votos v JOIN candidatos c USING (sq_candidato, nr_turno)
WHERE c.cd_cargo = 3 AND c.eleito AND c.sg_uf = 'SP' AND v.nr_turno = c.nr_turno
GROUP BY ALL ORDER BY votos DESC LIMIT 10;

-- 8. Every municipality with votes has an IBGE code (step 7a). Expect 0; ZZ (abroad) has none by design.
SELECT count(DISTINCT v.cd_municipio) AS municipios_sem_ibge
FROM votos v ANTI JOIN municipios m ON v.cd_municipio = m.cd_municipio_tse
WHERE v.sg_uf <> 'ZZ';

-- 9. Names that differ between the TSE and the IBGE (spelling/accents): same municipality, same codes.
SELECT sg_uf, nm_municipio_tse, nm_municipio_ibge FROM municipios
WHERE nm_municipio_tse <> nm_municipio_ibge ORDER BY sg_uf LIMIT 10;

-- 10. Every TSE municipality has a shape in the IBGE mesh (step 7b). Expect 0.
SELECT count(*) AS municipios_sem_malha
FROM municipios m ANTI JOIN malha g ON g.cd_mun = m.cd_municipio_ibge;
