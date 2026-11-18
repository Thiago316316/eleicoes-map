-- One view per table, so queries say `candidatos` instead of a file path.
-- Loaded first by every `just check` command. The folder and year come from
-- the environment (DATA, YEAR, MESH), which the justfile sets.

CREATE OR REPLACE VIEW links AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/rede_social_candidato_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW usernames AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/instagram_usernames_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW candidatos AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/candidatos_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW votos AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/votos_munzona_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW municipios AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/municipios_tse_ibge_' || getenv('YEAR') || '.parquet');
-- IBGE municipal mesh attributes (the shapes are in processed/tiles/). Join: malha.cd_mun = municipios.cd_municipio_ibge.
CREATE OR REPLACE VIEW malha AS
    FROM read_parquet(getenv('DATA') || '/processed/ibge/municipios_' || getenv('MESH') || '.parquet');
