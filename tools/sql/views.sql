-- One view per table, so queries say `candidates` instead of a file path.
-- Loaded first by every `just check` command. The folder and years come from
-- the environment (DATA, YEAR, MESH_YEAR), which tools/check.just sets.
-- Column names and the TSE/IBGE columns they come from: docs/columns.md.

CREATE OR REPLACE VIEW social_links AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/declared_social_links_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW instagram_usernames AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/instagram_usernames_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW candidates AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/candidates_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW votes AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/votes_by_municipality_zone_' || getenv('YEAR') || '.parquet');
CREATE OR REPLACE VIEW municipality_codes AS
    FROM read_parquet(getenv('DATA') || '/processed/tse/municipality_codes_' || getenv('YEAR') || '.parquet');
-- IBGE municipal mesh attributes (the shapes are in processed/tiles/).
-- Joins with municipality_codes on ibge_municipality_code.
CREATE OR REPLACE VIEW municipalities AS
    FROM read_parquet(getenv('DATA') || '/processed/ibge/municipalities_' || getenv('MESH_YEAR') || '.parquet');
