# Columns: our names and where they come from

Our tables use descriptive English names. The TSE and IBGE use short Portuguese
codes (`SQ_CANDIDATO`, `NM_MUN`), explained in the `leiame.pdf` inside each TSE
ZIP and in IBGE's mesh documentation. This file maps one to the other.

In the code, the TSE mapping is in each struct's `TseCsvColumns::COLUMNS`
(`crates/tables/src/tse/*.rs`). The IBGE mapping is in `municipality()`
(`crates/ingest-ibge/src/mesh.rs`). If you change a name, change it there and here.

How to read the TSE prefixes: `CD` código (code), `NM` nome (name), `SG` sigla
(abbreviation), `NR` número (number), `DS` descrição (description), `QT`
quantidade (count), `SQ` sequencial (ID), `AA`/`ANO` ano (year).

## TSE tables (`data/processed/tse/`, view name in `tools/sql/views.sql`)

### `candidates_<year>` (view `candidates`), from `consulta_cand_<year>_BRASIL.csv`

| Column | TSE column | Meaning |
|---|---|---|
| `election_year` | `ANO_ELEICAO` | 2026 |
| `round_number` | `NR_TURNO` | 1st or 2nd round |
| `election_code` | `CD_ELEICAO` | 6257 federal, 6259 state elections (2026) |
| `state_abbreviation` | `SG_UF` | `SP`, `RJ`... or `BR` for president |
| `electoral_unit_abbreviation` | `SG_UE` | Electoral unit (UE): the state, or `BR` |
| `electoral_unit_name` | `NM_UE` | |
| `office_code` | `CD_CARGO` | 1 president … 7 state deputy (see `candidates.rs`) |
| `office_name` | `DS_CARGO` | `GOVERNADOR`, `DEPUTADO FEDERAL`... |
| `candidate_id` | `SQ_CANDIDATO` | The ID that joins every table |
| `ballot_number` | `NR_CANDIDATO` | The number typed in the voting machine |
| `candidate_name` | `NM_CANDIDATO` | Full name |
| `ballot_name` | `NM_URNA_CANDIDATO` | Name shown on the voting machine |
| `social_name` | `NM_SOCIAL_CANDIDATO` | "Nome social" (name a transgender candidate uses) |
| `party_number` | `NR_PARTIDO` | |
| `party_abbreviation` | `SG_PARTIDO` | |
| `party_name` | `NM_PARTIDO` | |
| `federation_number` | `NR_FEDERACAO` | Party federation, if any |
| `federation_abbreviation` | `SG_FEDERACAO` | |
| `gender` | `DS_GENERO` | |
| `education_level` | `DS_GRAU_INSTRUCAO` | |
| `occupation` | `DS_OCUPACAO` | |
| `round_result_code` | `CD_SIT_TOT_TURNO` | 1–3 elected, 4 not elected, 5 substitute, 6 2nd round |
| `round_result` | `DS_SIT_TOT_TURNO` | |
| `elected` | (computed) | `round_result_code` is 1, 2 or 3 |

Not read on purpose (risk #11): CPF, voter ID, e-mail, birth date, race, marital status.

### `votes_by_municipality_zone_<year>` (view `votes`), from `votacao_candidato_munzona_<year>_BRASIL.csv`

| Column | TSE column | Meaning |
|---|---|---|
| `round_number` | `NR_TURNO` | |
| `office_code` | `CD_CARGO` | |
| `state_abbreviation` | `SG_UF` | `ZZ` = votes cast abroad |
| `tse_municipality_code` | `CD_MUNICIPIO` | TSE code (5 digits) |
| `municipality_name` | `NM_MUNICIPIO` | |
| `electoral_zone_number` | `NR_ZONA` | |
| `candidate_id` | `SQ_CANDIDATO` | |
| `ballot_number` | `NR_CANDIDATO` | |
| `nominal_votes` | `QT_VOTOS_NOMINAIS` | Including annulled votes |
| `valid_nominal_votes` | `QT_VOTOS_NOMINAIS_VALIDOS` | Use this for results |
| `vote_destination_type` | `NM_TIPO_DESTINACAO_VOTOS` | `Válido`, `Anulado`, `Anulado sub judice`... |

### `municipality_codes_<year>` (view `municipality_codes`), from `municipio_tse_ibge.csv`

| Column | TSE column | Meaning |
|---|---|---|
| `state_abbreviation` | `SG_UF` | |
| `ibge_state_code` | `CD_UF_IBGE` | 2 digits (35 = SP) |
| `tse_municipality_code` | `CD_MUNICIPIO_TSE` | Joins with `votes` |
| `tse_municipality_name` | `NM_MUNICIPIO_TSE` | |
| `ibge_municipality_code` | `CD_MUNICIPIO_IBGE` | Joins with `municipalities` and the map tiles |
| `ibge_municipality_name` | `NM_MUNICIPIO_IBGE` | |

### `declared_social_links_<year>` (view `social_links`), from `rede_social_candidato_<year>_BRASIL.csv`

| Column | TSE column | Meaning |
|---|---|---|
| `election_year` | `AA_ELEICAO` | |
| `state_abbreviation` | `SG_UF` | |
| `election_code` | `CD_ELEICAO` | |
| `candidate_id` | `SQ_CANDIDATO` | |
| `declared_link_order` | `NR_ORDEM_REDE_SOCIAL` | Position in the candidate's list |
| `declared_url` | `DS_URL` | As typed; internal only, never shown as a link (#11) |
| `instagram_outcome` | (computed, step 4) | `found`, `not_instagram`, `post_link`... |

### `instagram_usernames_<year>` (view `instagram_usernames`), built by step 4

`candidate_id`, `state_abbreviation`, `declared_link_order` as above; `username`
(lowercase) and `source` (`link`, `text` or `bare_at`) are computed.

## IBGE table (`data/processed/ibge/`)

### `municipalities_<mesh year>` (view `municipalities`), from `BR_Municipios_<year>.dbf`

| Column | IBGE column | Meaning |
|---|---|---|
| `ibge_municipality_code` | `CD_MUN` | 7 digits (3550308 = São Paulo) |
| `municipality_name` | `NM_MUN` | |
| `state_abbreviation` | `SIGLA_UF` | |
| `immediate_region_code` | `CD_RGI` | Região geográfica imediata (null for the 2 lagoons) |
| `immediate_region_name` | `NM_RGI` | |
| `intermediate_region_code` | `CD_RGINT` | Região geográfica intermediária |
| `intermediate_region_name` | `NM_RGINT` | |
| `major_region_name` | `NM_REGIAO` | Grande região: `Norte`, `Sudeste`... |
| `area_square_kilometres` | `AREA_KM2` | |

## Map tiles (`data/processed/tiles/municipalities_<mesh year>.pmtiles`)

Layer `municipalities`, with the properties `ibge_municipality_code`,
`municipality_name` and `state_abbreviation` (same meaning as above).
