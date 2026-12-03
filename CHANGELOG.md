# Changelog

## Rules for this file

- **Three sections:** `In progress` (started, not finished), `Implementation` (something new), `Alteration`
  (a change to something that already existed: fixes, renames, refactors, changed decisions).
- **A date on every entry,** as DD/MM/YYYY: the day the work was done.
- **Newest first,** top to bottom, in every section.
- **Names highlighted:** every function, file, folder, table, column and command in `code`.
- **As explicit as possible:** exact names, counts and paths, not "some tables" or "a fix".
- **Not verbose:** only what is needed to say what was done. No reasons or history (those go in
  `docs/ROADMAP.md`).
- **Too big for one line:** split into indented subjects under the entry.
- **When something in progress is done,** remove it from `In progress` and add it to `Implementation` or
  `Alteration`, with the day it was finished.
- Step numbers refer to `docs/ROADMAP.md`.

## In progress

- **03/12/2026** — Ad Library name search, president (step 11c).
  - `data/raw/meta/ads/president_2026_round_2_name_search.part/`: 2,234 answers of `LULA` saved; `FLAVIO BOLSONARO`
    not started. Continue with `just fetch-ads-name-search`.
  - Blocked all of 03/12 by Meta's Ad Library rate limit, probably a daily quota used up by three fetches run
    in parallel on 02/12.
  - To check afterwards: whether the search ignores accents (`CELINA LEÃO`, `VICENTINHO JÚNIOR`), noise from
    `ALLYSON`, and `CADU DE LULA` also matching `LULA`.
  - `data/raw/meta/ads/governor_2026_round_2_name_search.part/` is a duplicate run of a finished sample: to delete.
- **03/12/2026** — Instagram rate limit measured: about 70 calls/hour (bursts of 59–75 calls, then blocked for 60 min).
  All Instagram fetches share it.
- **02/12/2026** — Fetch everything (step 14).
  - Per-office samples ready (see Implementation 02/12/2026).
  - Estimate at 70 calls/hour: the Instagram fetch for every candidate (60–130k calls) is not doable.
  - To decide: cut senator and deputies to those elected plus the two most voted who weren't, per race (1,971
    candidates, 2,233 usernames, ~19k calls, ~11 days).
  - To decide: a `--refresh` guard, so a fetch on a finished sample refuses to start instead of fetching it again.
- **26/11/2026** — Hand-written lists in `config/` (step 11f).
  - `config/themes.toml` version 2: 22 themes, 317 terms, 114 without a bubble label.
  - `config/events.toml` not started.

## Implementation

- **03/12/2026** — Governor sample, Instagram fetched: `data/raw/meta/instagram/governor_2026_round_2/`, 16
  accounts, 14 visible, 14,158 posts.
- **02/12/2026** — Spend in other currencies estimated in reais.
  - New `crates/ingest-ads/src/ad_tables/spend_currency.rs`: `spend_columns`, `check_currency_code`,
    `estimate_in_reais`, `reais_per_unit`, `closing_rates`, `rate_line`.
  - Rates: Banco Central closing selling rate of 25/11/2026 (156 currencies), file
    `crates/ingest-ads/src/ad_tables/spend_currency/bcb_closing_rates_2026-11-25.csv`, built in with `include_str!`.
  - New columns in `meta/ads`: `spend_currency`, `spend_lower_reais_estimated`, `spend_upper_reais_estimated`
    (filled only when the spend is not in BRL).
  - Summary line from `print_other_currencies` in `crates/ingest-ads/src/main.rs`.
- **02/12/2026** — One sample per office for step 14.
  - New `crates/ingest-ads/src/ad_library_api/samples.rs` and `crates/ingest-ig/src/business_discovery/samples.rs`:
    `whole_office`, `sample_named`; samples `president_`, `governor_`, `senator_`, `federal_deputy_`,
    `state_deputy_`, `district_deputy_2026_round_1`.
  - `Sample::name_search` refuses the deputy samples (name search only for president, governor and senator).
- **02/12/2026** — Governor sample (step 11g).
  - `GOVERNOR_ROUND_2`: the 6 governor races with a 2nd round (AC, AM, DF, ES, RN, TO), 12 candidates.
  - Every fetch takes `--sample <name>` (`read_sample_argument`, `read_fetch_arguments`); `justfile` variable
    `sample` (`just sample=governor_2026_round_2 fetch-ads-sample`).
  - Fetched: page ads, 21,718 ads (`data/raw/meta/ads/governor_2026_round_2/`); name search, 622 answers
    (`data/raw/meta/ads/governor_2026_round_2_name_search/`).
- **02/12/2026** — Ad Library name search (step 11c).
  - New `crates/ingest-ads/src/ad_library_api/ad_search.rs`: `AdSearch::Pages`, `AdSearch::CandidateName`,
    `page_searches`, `request_record`, `search_parameters`; exact phrase (`KEYWORD_EXACT_PHRASE`) of the `ballot_name`.
  - Command `ingest-ads fetch-name-search` (`fetch_name_search`), recipe `just fetch-ads-name-search`.
  - New table `meta/ad_name_search_results` (`AdNameSearchResult`: `ad_id`, `candidate_id`, `search_terms`), view
    `ad_name_search_results` in `tools/sql/views.sql`, filled by `add_name_search_result`.
- **01/12/2026** — Code style and its checks.
  - `docs/code_style.md`: small block-structured functions, descriptive names, a `//!` call-tree doc per file,
    tests in `<file>/tests.rs` past 300 lines.
  - `just lint-sizes`: functions warn at 30 lines, fail at 40; files warn at 300, fail at 400.
  - `just ci`: fmt + clippy + tests + `cargo audit`.
- **28/11/2026** — Ask some Instagram accounts again (step 11h): `just fetch-instagram-sample <username>...`
  (`start_sample_again`); the rest of the sample is kept.
- **27/11/2026** — IBGE Censo 2022 per municipality (step 11e): new crate `crates/ingest-census` (`just
  ingest-census`), table `census_municipalities` (5,570 rows: religion, urban/rural, literacy, income).
- **27/11/2026** — TSE electorate profile (step 11d): table `electorate_profile` (`just ingest-tse`), 1.65 million
  groups (municipality × zone × gender × age band × schooling).
- **27/11/2026** — President sample fetched again for the whole year (steps 11a, 11b): 19,741 ads, 37,492 ad texts;
  13 visible Instagram accounts.
- **26/11/2026** — A stopped fetch continues where it stopped: `<sample>.part/` is kept
  (`safe_fs::continue_folder_replacement`, `saved_progress`); unfinished requests resume from the saved `next_after`
  cursor.
- **26/11/2026** — Rate-limit waits: 15 minutes, up to 8 times, on both fetches.
- **26/11/2026** — Ad texts (step 11b): the four `ad_creative_*` fields, new table `meta/ad_texts`, view `ad_texts`.
- **26/11/2026** — Instagram post fields (step 11a): `caption`, `permalink`, `carousel_item_count`,
  `carousel_media_types`, `view_count` in `instagram/posts`.
- **26/11/2026** — Correlation model: `docs/CORRELATIONS.md`; `config/themes.toml` version 1.
- **25/11/2026** — Instagram (step 10), new crate `crates/ingest-ig`.
  - `ingest-ig fetch-sample` (`just fetch-instagram-sample`): Business Discovery profiles and posts →
    `data/raw/meta/instagram/<sample>/<username>/answer_NNN.json`; `not_visible.json` for accounts Meta can't see.
  - Tables `instagram/accounts`, `instagram/posts` (`just ingest-instagram`).
- **24/11/2026** — Ad tables (step 9c): `meta/ads`, `meta/ad_delivery_by_region`, `meta/ad_demographics`, built by
  `just ingest-ads` from every sample folder; each ad linked to a candidate by its disclaimer.
- **21/11/2026** — Ad Library API fetch (step 9b): `ingest-ads fetch-sample` (`just fetch-ads-sample`), president's
  2nd round → `data/raw/meta/ads/president_2026_round_2/`.
- **21/11/2026** — Ad Library Report → candidate links (step 9d): new crate `crates/ingest-ads`, tables
  `meta/candidate_advertisers` and `meta/candidate_advertiser_spend_by_state` (5,720 candidates, 5,821 pages).
- **20/11/2026** — Meta access (step 9a): app `eleicoes-map`, token only from an environment variable.
- **20/11/2026** — Campaign finance (step 8½): tables `campaign_expenses` and `campaign_expense_payments`.
- **18/11/2026** — First map (step 8).
  - New crate `crates/build-site` (`just build-site`): `data/site/`, with
    `data/site/results/president_2026_round_2.json`.
  - `web/` (`index.html`, `style.css`, `map.js`), MapLibre and PMTiles vendored in `web/vendor/`.
  - `just serve` (`tools/serve.mjs`), dev only.
- **18/11/2026** — Map tiles (step 7c): `data/processed/tiles/municipalities_2025.pmtiles` (tippecanoe).
- **16/11/2026** — Municipal boundaries (steps 7a, 7b): new crate `crates/ingest-ibge` (`just ingest-ibge`), tables
  `municipality_codes` and `municipalities` (IBGE).
- **14/11/2026** — Candidates and results (step 6): tables `candidates` and `votes_by_municipality_zone`.
- **14/11/2026** — Parquet output (step 5): tables `declared_social_links` and `instagram_usernames`; DuckDB checks
  (`just check`).
- **12/11/2026** — Instagram usernames from the declared social links (step 4): `crates/ingest-tse/src/instagram.rs`.
- **11/11/2026** — Security mitigations, `docs/security_risc_to_evaluate.md` #2–#9: redirects, download size,
  timeouts, zip bombs, the local copy, stale data (ETag), symlinks, relative paths.
- **10/11/2026** — Workspace (steps 1–3): Cargo workspace, `ingest-tse`, TSE download and unzip, Latin-1 CSV reading.

## Alteration

- **02/12/2026** — `meta/ads` spend: a currency other than BRL no longer stops `just ingest-ads`
  (`check_currency` removed). `spend_lower_reais`/`spend_upper_reais` stay BRL-only; other currencies go to the
  estimate columns.
- **02/12/2026** — Answer files sorted by number, not by name (`answer_order` in
  `crates/ingest-ads/src/ad_library_api/saved_progress.rs`, used by `saved_answer_paths` and `sorted_answer_files`):
  resuming failed past answer 999.
- **02/12/2026** — Ad Library request cap raised from 1,000 to 20,000 answers (`MOST_RESPONSES_PER_REQUEST`), with
  `check_not_looping` to stop on a repeated cursor.
- **02/12/2026** — `just lint-sizes`: `tools/size_exceptions.txt` is optional (file deleted).
- **02/12/2026** — `Sample` is now its races (`office_code` + `round_number`, every state); `race_candidates`
  replaces the fixed president list.
- **02/12/2026** — Refactor to the new code style: `crates/build-site`, `crates/ingest-ads`, `crates/ingest-census`,
  `crates/ingest-ibge`.
- **01/12/2026** — Refactor to the new code style: `crates/files`.
- **27/11/2026** — Instagram fetch: a page shorter than 50 posts no longer ends the account; the cursor is followed
  until a page without one.
- **26/11/2026** — Fetch dates: from 2026-08-16..2026-10-25 to the whole year (posts since 2026-01-01; ads delivered
  2026-01-01..2026-11-25).
- **18/11/2026** — Descriptive names (step 7½): tables, columns, structs and variables renamed from TSE/IBGE
  abbreviations; clippy refuses 1–2 character names and cut words (`clippy.toml`); sources in `docs/columns.md`.
- **14/11/2026** — Workspace split into crates `files`, `tables`, `ingest-tse` (step 6½).
- **14/11/2026** — Votes per polling section (`votacao_secao`, step 6c) moved to Phase 2.
