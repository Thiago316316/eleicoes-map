-- A candidate's best municipalities (by sq_candidato), per round, with the share
-- of the candidate's votes there. Votes abroad (UF ZZ) show up as cities too.
-- Careful: don't name a column `votos` here; that's also the view's name, and
-- DuckDB would read `votos` as the view's whole row.
-- Stop with a clear message if $sq isn't a candidate (e.g. a row count typed by mistake).
SELECT CASE WHEN NOT EXISTS (FROM candidatos WHERE sq_candidato = getenv('sq')::UBIGINT)
            THEN error('no candidate with sq_candidato = ' || getenv('sq')
                       || '. Usage: just check municipios <sq_candidato> [rows]; '
                       || 'find the id with: just check candidato "<name>"')
       END AS ok;

WITH por_municipio AS (
    SELECT nr_turno, sg_uf, nm_municipio, cd_municipio AS cd_municipio_tse,
           sum(qt_votos_nominais_validos)::BIGINT AS n_votos
    FROM votos
    WHERE sq_candidato = getenv('sq')::UBIGINT
    GROUP BY ALL
)
SELECT *, round(100.0 * n_votos / sum(n_votos) OVER (PARTITION BY nr_turno), 2) AS pct_do_candidato
FROM por_municipio
QUALIFY row_number() OVER (PARTITION BY nr_turno ORDER BY n_votos DESC) <= getenv('n')::INT
ORDER BY nr_turno, n_votos DESC;
