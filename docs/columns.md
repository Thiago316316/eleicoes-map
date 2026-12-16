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

### `electorate_profile_<year>` (view `electorate_profile`), from `perfil_eleitorado_<year>_<state>.csv` (step 11d)

The registered voters, one row per municipality, zone, gender, age band and schooling. The TSE's rows also split
by marital status, race, gender identity, quilombola and sign-language interpreter: those columns are not read
(race and marital status never reach `data/processed/`), and the rows that differ only in them are summed. The
2026 roll was generated on 2026-07-14.

| Column | TSE column | Meaning |
|---|---|---|
| `state_abbreviation` | `SG_UF` | `ZZ` = voters registered abroad |
| `tse_municipality_code` | `CD_MUNICIPIO` | TSE code (5 digits); join `votes` on it and `electoral_zone_number` |
| `municipality_name` | `NM_MUNICIPIO` | |
| `electoral_zone_number` | `NR_ZONA` | |
| `gender_code`, `gender` | `CD_GENERO`, `DS_GENERO` | `MASCULINO`, `FEMININO`, `NÃO INFORMADO` |
| `age_band_code`, `age_band` | `CD_FAIXA_ETARIA`, `DS_FAIXA_ETARIA` | The code sorts the bands: `3034` = `30 a 34 anos` |
| `schooling_code`, `schooling` | `CD_GRAU_ESCOLARIDADE`, `DS_GRAU_ESCOLARIDADE` | The code sorts the levels (`ANALFABETO` .. `SUPERIOR COMPLETO`) |
| `voter_count` | `QT_ELEITORES` (summed) | Registered voters in the group |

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

| Column | TSE column | Meaning |
|---|---|---|
| `candidate_id` | `SQ_CANDIDATO` | as above |
| `state_abbreviation` | `SG_UF` | as above |
| `declared_link_order` | `NR_ORDEM_REDE_SOCIAL` | as above: the declared link the username came from |
| `username` | (computed, step 4) | lowercase, validated Instagram username |
| `source` | (computed, step 4) | how it was found: `link`, `text` or `bare_at` |

### `campaign_expenses_<year>` (view `campaign_expenses`), from `despesas_contratadas_candidatos_<year>_BRASIL.csv`

In `prestacao_de_contas_eleitorais_candidatos_<year>.zip`. One row per **line item**: an `expense_id`
(one document) can have several rows, so sum rows. Dates are converted to ISO text (`2026-08-25`),
and amounts to integer centavos.

| Column | TSE column | Meaning |
|---|---|---|
| `election_code` | `CD_ELEICAO` | 6257 federal, 6259 state elections |
| `round_number` | `ST_TURNO` | Round of the accounts report (2nd-round candidates file under 2) |
| `accounts_report_id` | `SQ_PRESTADOR_CONTAS` | One per candidate per report version |
| `accounts_report_type` | `TP_PRESTACAO_CONTAS` | `Final`, `Parcial`, `Relatório Financeiro` |
| `accounts_report_date` | `DT_PRESTACAO_CONTAS` | When the report was filed |
| `state_abbreviation` | `SG_UF` | `BR` for president |
| `office_code` | `CD_CARGO` | |
| `candidate_id` | `SQ_CANDIDATO` | |
| `campaign_cnpj` | `NR_CNPJ_PRESTADOR_CONTA` | The campaign's own CNPJ |
| `supplier_type` | `DS_TIPO_FORNECEDOR` | `PESSOA JURÍDICA` (company) or `PESSOA FÍSICA` (person) |
| `supplier_activity_code` | `CD_CNAE_FORNECEDOR` | CNAE (main activity) code |
| `supplier_activity_name` | `DS_CNAE_FORNECEDOR` | |
| `supplier_cnpj` | `NR_CPF_CNPJ_FORNECEDOR` | **Companies only**; a person's CPF is dropped |
| `supplier_name` | `NM_FORNECEDOR` | Companies only, and not when the name contains a document number (MEI) |
| `supplier_registered_name` | `NM_FORNECEDOR_RFB` | Name in the Federal Revenue registry; same rule |
| `supplier_candidate_id` | `SQ_CANDIDATO_FORNECEDOR` | When the supplier is a candidate |
| `document_type` | `DS_TIPO_DOCUMENTO` | `Nota Fiscal`, `Recibo`... |
| `expense_category_code` | `CD_ORIGEM_DESPESA` | 20420000 = paid boosting ("Impulsionamento de Conteúdos") |
| `expense_category` | `DS_ORIGEM_DESPESA` | |
| `expense_id` | `SQ_DESPESA` | The document; joins with payments |
| `expense_date` | `DT_DESPESA` | |
| `contracted_amount_cents` | `VR_DESPESA_CONTRATADA` | This line item, in centavos |

Read only to decide, never stored: `CD_TIPO_FORNECEDOR` (person or company), and the
supplier columns above for people. Not read (risk #11): `DS_DESPESA` (free text that can
name people), candidate and vice CPFs, document numbers.

### `campaign_expense_payments_<year>` (view `campaign_expense_payments`), from `despesas_pagas_candidatos_<year>_BRASIL.csv`

| Column | TSE column | Meaning |
|---|---|---|
| `election_code`, `round_number`, `accounts_report_id`, `accounts_report_type`, `state_abbreviation` | as above | |
| `document_type` | `DS_TIPO_DOCUMENTO` | |
| `funding_source_code` | `CD_FONTE_DESPESA` | |
| `funding_source` | `DS_FONTE_DESPESA` | Public campaign fund (FEFC), party fund, other resources |
| `payment_nature` | `DS_NATUREZA_DESPESA` | `Financeiro`... |
| `payment_method` | `DS_ESPECIE_RECURSO` | `PIX`, `Boleto de cobrança`... |
| `expense_id` | `SQ_DESPESA` | Joins with `campaign_expenses` |
| `payment_id` | `SQ_PARCELAMENTO_DESPESA` | One payment or instalment (26 ids repeat in the 2026 file, as published) |
| `payment_date` | `DT_PAGTO_DESPESA` | |
| `paid_amount_cents` | `VR_PAGTO_DESPESA` | In centavos |

## Meta tables (`data/processed/meta/`), from the Ad Library Report

Built by `ingest-ads` from `FacebookAdLibraryReport_<date>_BR_lifelong.zip`, downloaded by hand into
`data/raw/ads_report/`. Only rows linked to a candidate are written (risk #11). Spend is whole reais as a range:
`≤100` becomes 0–100, an exact amount has lower = upper.

### `candidate_advertisers_<year>` (view `candidate_advertisers`), from `..._advertisers.csv`

| Column | Report column | Meaning |
|---|---|---|
| `candidate_id` | (computed) | The candidate the disclaimer names; joins with `candidates` |
| `page_id` | `Page ID` | The Facebook page that ran the ads |
| `page_name` | `Page name` | |
| `disclaimer` | `Disclaimer` | "Paid for by" text, as published (the API's `bylines`) |
| `link_method` | (computed) | `campaign_cnpj`, `candidate_name`, `candidate_name_and_office`, `candidate_name_ignoring_spaces` |
| `page_shared_with_other_candidates` | (computed) | The page also has another candidate's disclaimer |
| `spend_lower_reais`, `spend_upper_reais` | `Amount spent (BRL)` | |
| `ad_count` | `Number of ads in Library` | Meta counts every version of an ad |
| `report_date` | (file name) | Last day the Report covers |

### `candidate_advertiser_spend_by_state_<year>` (view `candidate_advertiser_spend_by_state`), from `regions/*.csv`

| Column | Report column | Meaning |
|---|---|---|
| `candidate_id`, `page_id`, `disclaimer`, `report_date` | as above | Joins with `candidate_advertisers` on (page_id, disclaimer) |
| `state_abbreviation` | (file name) | `São Paulo (state)` → `SP`...; null for `Unknown` |
| `spend_lower_reais`, `spend_upper_reais` | `Amount spent (BRL)` | Among people in that state |

### `ads_<year>` (view `ads`), from the Ad Library API answers in `data/raw/meta/ads/<sample>/`

Built by `ingest-ads` (step 9c) from the answers `just fetch-ads-sample` saved. Every number is a range; an upper
bound is null for Meta's top bucket (1,000,000+), and spend/impressions are null on the few ads published without them.

| Column | API field | Meaning |
|---|---|---|
| `ad_id` | `id` | Meta's ad id ("Library ID") |
| `sample` | (folder name) | Which fetch it came from, e.g. `president_2026_round_2`, or `president_2026_round_2_name_search` (step 11c). An ad found by both is kept once, from the first in name order |
| `page_id`, `page_name` | `page_id`, `page_name` | The page that ran it |
| `disclaimer` | `bylines` | "Paid for by" text; joins with `candidate_advertisers.disclaimer` |
| `candidate_id`, `link_method` | (computed) | Candidate named by the disclaimer, same rules as the Report; null for a party or other payer |
| `creation_date`, `delivery_start_date`, `delivery_stop_date` | `ad_creation_time`, `ad_delivery_start_time`, `ad_delivery_stop_time` | ISO dates |
| `spend_lower_reais`, `spend_upper_reais` | `spend` | Whole reais, as Meta reports them. Empty when the ad reported no spend, or paid in another currency |
| `spend_currency` | `currency` | `BRL`, or another code (`USD`, `EUR`...: a few name-search ads, step 11c). Empty with no spend |
| `spend_lower_reais_estimated`, `spend_upper_reais_estimated` | `spend` × rate | **Estimate**, only for spend in another currency: converted to whole reais at the Banco Central's closing selling rate of 2026-11-25 (one rate for the year; file `crates/ingest-ads/src/ad_tables/spend_currency/`). Empty for reais, and for a currency the BCB file lacks. Total with `coalesce(spend_lower_reais, spend_lower_reais_estimated)` |
| `impressions_lower`, `impressions_upper` | `impressions` | |
| `audience_size_lower`, `audience_size_upper` | `estimated_audience_size` | People the targeting could reach |
| `platforms` | `publisher_platforms` | Comma-separated: `facebook,instagram,threads` |
| `languages` | `languages` | Comma-separated: `pt` |

Not requested: `ad_snapshot_url` (contains the access token, security rule 6). The texts are in `ad_texts` (step 11b).

### `ad_delivery_by_region_<year>` (view `ad_delivery_by_region`), from `delivery_by_region`

| Column | API field | Meaning |
|---|---|---|
| `ad_id` | | Joins with `ads` |
| `region_name` | `region` | As published: `São Paulo (state)`, `Unknown`, `Rivera Department` (Uruguay) |
| `state_abbreviation` | (computed) | `SP`...; null for `Unknown` and regions abroad |
| `impression_share` | `percentage` | 0–1, adds up to 1 per ad |

### `ad_demographics_<year>` (view `ad_demographics`), from `demographic_distribution`

| Column | API field | Meaning |
|---|---|---|
| `ad_id` | | Joins with `ads` |
| `age_range` | `age` | `18-24` … `65+`, `Unknown` |
| `gender` | `gender` | `female`, `male`, `unknown` |
| `impression_share` | `percentage` | 0–1, adds up to 1 per ad |

## Instagram tables (`data/processed/instagram/`), from Business Discovery

Built by `ingest-ig` (step 10b, `just ingest-instagram`) from the answers `just fetch-instagram-sample` saved in
`data/raw/meta/instagram/<sample>/<username>/`. Only usernames candidates declared (`instagram_usernames`) are
asked about. Counts are a **snapshot of `fetched_date`**, not of the campaign. Captions since step 11a (never
deployed as is: the site shows them cut, `@mentions` removed). No media URLs, no media.

### `accounts_<year>` (view `instagram_accounts`), one row per declared username asked

| Column | API field | Meaning |
|---|---|---|
| `username` | (asked) | Lowercase; joins with `instagram_usernames.username` (several candidates can share one) |
| `sample` | (folder name) | Which fetch it came from, e.g. `president_2026_round_2` |
| `outcome` | (computed) | `fetched`, or `not_visible`: no Business/Creator account by that name (missing, personal or age-restricted: Meta doesn't say which) |
| `instagram_user_id` | `id` | Instagram's id for the account; null when not visible |
| `profile_name` | `name` | The name on the profile; null if empty |
| `followers_count`, `follows_count` | `followers_count`, `follows_count` | On `fetched_date` |
| `media_count` | `media_count` | All posts on the account, not only the ones fetched |
| `posts_fetched` | (computed) | Posts in `instagram_posts` for this account and sample |
| `fetched_date` | (saved with the answer) | ISO, UTC day; for fetches before 2026-11-25, the file's date |

### `posts_<year>` (view `instagram_posts`), one row per post fetched

Posts from the newest back to the sample's start (`2026-01-01` for `president_2026_round_2` since step 11; it was
`2026-08-16` before), plus the rest of the
last page (up to 49 older ones): filter on `published_date`.

| Column | API field | Meaning |
|---|---|---|
| `post_id` | `id` | Instagram's id for the post |
| `username`, `sample` | | Join with `instagram_accounts` on both |
| `published_at` | `timestamp` | As sent, always UTC: `2026-11-24T18:55:36+0000` |
| `published_date` | (computed) | The UTC day of `published_at` (ISO). Brasília is UTC−3: a post at 22:00 there is the next UTC day |
| `media_type` | `media_type` | `IMAGE`, `VIDEO`, `CAROUSEL_ALBUM` |
| `media_product_type` | `media_product_type` | `FEED`, `REELS` |
| `like_count` | `like_count` | Null when the account hides likes on that post |
| `comments_count` | `comments_count` | |
| `view_count` | `view_count` | Plays; Meta sends it only for some posts (videos, reels); null otherwise and before step 11a |
| `caption` | `caption` | The text as published (hashtags, mentions, emojis included); null if none, or fetched before step 11a |
| `permalink` | `permalink` | The post on Instagram, checked to start with `https://www.instagram.com/`; null before step 11a |
| `carousel_item_count` | `children` | Carousels only: number of parts |
| `carousel_media_types` | `children{media_type}` | Carousels only: each part's type in order, `IMAGE,VIDEO,IMAGE` |

### `ad_texts_<year>` (view `ad_texts`), from `ad_creative_*` (step 11b)

Kept in `data/` only; the site shows texts cut, with `@mentions` removed (step 13). Empty for ads fetched before 11b.

| Column | API field | Meaning |
|---|---|---|
| `ad_id` | | Joins with `ads` |
| `text_kind` | (which field) | `body` (`ad_creative_bodies`), `link_title`, `link_description`, `link_caption` (`ad_creative_link_*`) |
| `position` | (place in the list) | An ad with several versions of its creative has one row per version, from 0 |
| `text` | | As published |

### `ad_name_search_results_<year>` (view `ad_name_search_results`), from the name search (step 11c)

The ads Meta returned when searched for a candidate's ballot name (`search_terms`, `KEYWORD_EXACT_PHRASE`), from
`just fetch-ads-name-search`. The ad **mentions** the candidate, for or against: it is not the candidate's ad (who
paid is `ads.disclaimer`, and `ads.candidate_id` when that links). Join `ads` on `ad_id` for the page and the spend.
Empty until a name search was fetched.

| Column | API field | Meaning |
|---|---|---|
| `ad_id` | `id` | Joins with `ads` |
| `candidate_id` | (our request) | The candidate whose name was searched; one row per (ad, candidate), so an ad naming both candidates has two |
| `search_terms` | (our request) | The name as searched: the candidate's `ballot_name` (`LULA`, `FLAVIO BOLSONARO`) |

## Engine tables (`data/processed/engine/`), built offline by `just engine` (steps 12b and 12c)

Made from the tables above by `correlation-engine`, never from the network. Ads are chosen by candidate here,
never by `ads.sample`. Only ids: page names and disclaimers stay in `ads` (risk #11).

### `candidate_own_ads_<year>` (view `candidate_own_ads`)

The ads that are a candidate's own. Each ad at most once.

| Column | Meaning |
|---|---|
| `ad_id` | Joins with `ads` |
| `candidate_id` | Whose ad it is; joins with `candidates` |
| `link_method` | How: the disclaimer (`campaign_cnpj`, `candidate_name`, `candidate_name_and_office`, `candidate_name_ignoring_spaces`, as in `ads.link_method`), or `own_page`: the disclaimer links to no one, but the page is linked to this candidate alone in `candidate_advertisers` (mostly pre-campaign ads). A page linked to several candidates gives its unlinked ads to no one |

### `candidate_mentions_<year>` (view `candidate_mentions`)

The name search hits (`ad_name_search_results`) that are not the named candidate's own ad. A hit is dropped when the
name shows (texts, page name, disclaimer; whole words, accents and case folded) only inside another candidate's
ballot name (`CADU DE LULA`, `LULA DA FONTE` for `LULA`). Never counted in the candidate's spending.

| Column | Meaning |
|---|---|
| `ad_id` | Joins with `ads` |
| `candidate_id` | The candidate named; one row per (ad, candidate) |
| `search_terms` | The name that found the ad: the candidate's `ballot_name` |
| `by_candidate_id` | The candidate whose own ad it is (a deputy's ad naming Lula); null when the page is linked to no candidate (its name is never shown) |
| `name_in_text` | The name is in the ad's texts; false when Meta found it elsewhere (the image, the video) |

### `item_elements_<year>` (view `item_elements`)

What each item has (step 12c): every post, and the ads in `candidate_own_ads` or `candidate_mentions` that have
texts. Read from captions and ad texts (each distinct text once, each on its own). Terms and themes come from
`config/themes.toml`: a word matches itself, its plural and its feminine, phrases before their words.

| Column | Meaning |
|---|---|
| `item_kind` | `post` (joins `instagram_posts.post_id`) or `ad` (joins `ads.ad_id`) |
| `item_id` | The post's or the ad's id |
| `element_kind` | `term`, `theme`, `hashtag`, `account_mention`, `emoji` or `format` |
| `element` | The term as written in the file (`salário mínimo`), the theme key (`workers`), the hashtag lowercase and folded (`#brasilacimadetudo`), the account lowercase (`@lulaoficial`; may be a private person: never shown, risk #11), the emoji without variation selector or skin tone (`🙏`), or the post's format (`reel`, `image`, `carousel`, `video`) |
| `occurrences` | Times found in the item's texts; 1 for themes and formats |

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

### `census_municipalities_2022` (view `census_municipalities`), from the IBGE's tables API (step 11e)

One row per municipality of the 2022 census (5,570), built by `ingest-census` from four answers saved in
`data/raw/ibge/census_2022/`. The "Source" column is the SIDRA table, variable and category. The IBGE writes `-`
for zero. Race appears only as its total. Boa Esperança do Norte (MT, created after 2022) has no row.

| Column | Source | Meaning |
|---|---|---|
| `ibge_municipality_code` | localidade `id` | 7 digits; joins `municipality_codes` and `municipalities` |
| `municipality_name`, `state_abbreviation` | localidade `nome` (`Name - UF`) | |
| `population` | 9923, var 93, Total | Resident population |
| `urban_population`, `rural_population` | 9923, var 93, Urbana / Rural | Add up to `population` |
| `people_15_or_older` | 10198, var 950, Total | Religion is only published per municipality for the 15+ |
| `catholic` | 10198, Católica Apostólica Romana | **Preliminary sample estimates** (IBGE, June 2025); the parts may differ from the total by a few people (rounding) |
| `evangelical` | 10198, Evangélicas | All evangelical churches together |
| `spiritist`, `umbanda_candomble`, `indigenous_traditions`, `other_religions` | 10198, Espírita / Umbanda e Candomblé / Tradições indígenas / Outras religiosidades | |
| `no_religion` | 10198, Sem religião | |
| `religion_unknown`, `religion_undeclared` | 10198, Não sabe / Sem declaração | |
| `literacy_rate_percent` | 9543, var 2513, all totals | Literate share of the 15+, % |
| `household_income_per_person_mean`, `household_income_per_person_median` | 10295, var 13431 / 13534, all totals | Monthly household income per person, reais of 2022 |

## Map tiles (`data/processed/tiles/municipalities_<mesh year>.pmtiles`)

Layer `municipalities`, with the properties `ibge_municipality_code`,
`municipality_name` and `state_abbreviation` (same meaning as above).
