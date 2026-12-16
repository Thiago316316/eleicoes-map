# Roadmap — Brazil 2026 Elections × Instagram Map

Source plan: [Feasibility & Architecture doc](https://claude.ai/artifact/F3y1VLKLCYsWXPhcSApR7z)
Last updated: 2026-11-20

Nothing here is time-critical: the election is over and the public data will
still be there next month. We go slowly and understand each step before the next.

## Phases

| When | Phase | Work | Gate |
|---|---|---|---|
| Weeks 0–3 | Access and election data | Create Meta app + Instagram business account; Meta identity confirmation for the Ad Library; `ingest-tse` and `ingest-ibge` for 2026 | 2026 results on a map |
| Weeks 3–8 | Social data | `ingest-ig` and `ingest-ads` for every candidate with a declared Instagram handle; Google Trends exports for the main races | Post timelines and ad reach maps for presidential and governor races |
| Months 2–4 | Public site | Candidate pages, ads-vs-votes map, spending check, methodology and privacy pages, WASM filters with API fallback | Legal review done; launch |
| Months 4–8 | Phase 2 | WebGPU heatmap, swing sliders, "what if Y hadn't run"; dataset licensing offer | First paying user or grant |

## Current focus: the social data model, on one race first (steps 9–13)

**Goal:** take one race all the way through (ads and Instagram → tables → correlation → map) before fetching data
for every candidate. Tables, links and correlation rules get fixed on a small sample, where a change is cheap.
After step 13 the schema is frozen, and step 14 only adds rows.

**What the sources give.** This comes from Meta's documentation and must be confirmed against the first real responses (9b, 10a):

| Source | One row per | Numbers | Geography |
|---|---|---|---|
| Ad Library API (`ads_archive`, political ads, BR) | ad | spend and impressions as **ranges** (lower–upper), not exact values | **state only**: % of impressions per state (`delivery_by_region`); also % by age × gender |
| Instagram Business Discovery | account, post | followers and post count **today**; per post: date, type, likes, comments | **none** |

Consequences for the model:
- **No municipality data.** Neither source goes below the state, so ads are compared with votes **per state**.
  The municipality map stays the vote layer, and ads add a state layer plus candidate panels.
- **Followers are a snapshot.** We fetch after the election, so the follower count is today's, not the count
  during the campaign. Only the posts have dates.
- **Ranges stay ranges.** Tables keep `lower` and `upper` and never a guessed midpoint. Sums are sums of lower
  bounds and sums of upper bounds.
- **Ads are tied to a Facebook page, not an Instagram username.** We need a link table from candidate to
  advertiser that records how each link was found (like `UsernameSource`). Shared accounts (see "Shared accounts"
  below) are flagged, never credited to a single candidate.

**Steps:**
- [x] **8½. Campaign finance (TSE)** (2026-11-20), done while waiting for Meta's identity check (9a).
  `prestacao_de_contas_eleitorais_candidatos_2026.zip` (394 MB, republished daily) → `campaign_expenses_2026.parquet`
  (1,789,576 line items, R$ 6.70 billion contracted, 16,509 candidates) and `campaign_expense_payments_2026.parquet`
  (2,007,869 payments, R$ 6.49 billion). Rows and centavos equal the CSVs. People paid by campaigns never reach the
  tables (security #11). Checks: `just check report finance`.
  - Paid boosting (category 20420000) is R$ 702M. **About R$ 684M of it goes to Meta**: Facebook Serviços Online
    (CNPJ root `13347016`, R$ 526M), plus the payment processors dLocal (R$ 140M) and EBANX (R$ 17M), whose
    descriptions name only Facebook, Meta or Instagram. Kwai (Joyo Tecnologia, R$ 5.8M) is a distant second.
    No Google at all.
  - President: Flávio Bolsonaro R$ 20.9M of boosting (R$ 18.45M to Meta directly), Lula R$ 20.0M (R$ 17.6M).
  - This is the **money** side of step 12: exact R$, per candidate, by date. Meta's API will add where, when and to whom.
- [ ] **9. Ads model** (`ingest-ads`)
  - [x] 9a. Meta access (2026-11-20): app `eleicoes-map` (no use case + Facebook Login), identity confirmed,
    `ads_archive` answers with a Graph API Explorer token (v27.0, `public_profile` only; no `ads_read` needed).
    First real response: spend and impressions are text ranges (`"0"`–`"99"`); `delivery_by_region` and
    `demographic_distribution` are fractions 0–1 and **can be missing** (small ads); regions are names, with
    `"São Paulo (state)"` for SP (needs a name → state lookup); platforms include `threads`; no stop time while running.
    `search_terms` matches ad text: fetch by `search_page_ids` and campaign dates instead.
    **`paging.next` URLs contain the access token: never log, store or paste them.**
    The token is read only from an environment variable (security rule 6).
  - [x] 9b. Fetch one sample race and keep the raw JSON responses under `data/raw/meta/ads/` (2026-11-21).
    Race: the president's 2nd round. `just fetch-ads-sample` (`ingest-ads fetch-sample`) asked `ads_archive` for the
    6 pages linked to Lula and Flávio in `candidate_advertisers`, ads delivered 2026-08-16 to 2026-10-25, 50 per answer,
    2 s between calls → `data/raw/meta/ads/president_2026_round_2/` (375 answers, 42 MB, ~17 min). The token in the
    `Authorization: Bearer` header works. No saved file contains `access_token`. Ad texts not requested yet.
    - **18,653 ads, all distinct.** Per page and disclaimer, the **ad counts equal the Report's** (Lula 16,615,
      Flávio 1,275, Lula Pelo Brasil 710...), and the Report's exact spend falls inside the API's range
      (Lula page: Report R$ 13.98M, API R$ 12.32M–16.47M; Flávio: R$ 16.85M, API R$ 15.51M–18.50M).
    - Spend ranges: 12,437 ads (67%) are `0–99`, so the sum of ranges is wide (about ±15% here). 2 ads have no
      `spend` at all. Currency always BRL.
    - **The disclaimer matters on a candidate's own page:** Lula's pages also ran 15 ads paid by the
      `Partido dos Trabalhadores`, and Geraldo Alckmin's page 3 ads in Sept 2026 with `ELEICAO 2022 LUIZ INACIO
      LULA DA SILVA PRESIDENTE` (a typo by the campaign; R$ 10.5k–12k). Count by `bylines`, not by page.
    - `delivery_by_region` and `demographic_distribution` are missing on 1,231 ads (6.6%); where present the
      shares add up to 1. Regions: the 27 states, `Unknown`, and **two Uruguayan departments** (`Cerro Largo`,
      `Rivera`: border towns), to map as "abroad".
    - Platforms: facebook, instagram, threads. 15 ads started before 2026-08-16 and ran into the window.
  - [x] 9c. Tables (2026-11-24), built by `just ingest-ads` from every sample folder in `data/raw/meta/ads/`, offline:
    `processed/meta/ads_2026.parquet` (18,653 ads), `ad_delivery_by_region_2026.parquet` (59,310 rows) and
    `ad_demographics_2026.parquet` (195,846 rows). Each ad is linked to a candidate by its **disclaimer** with the
    Report's rules: 18,635 linked, 18 not (15 paid by the PT, 3 with the `ELEICAO 2022` typo). Never stored:
    `ad_snapshot_url`. Checks: `just check report ads` (queries 8–11).
    - Per page and disclaimer: same ad count as the Report, and the Report's spend inside the API's range.
    - Per state, the Report's spend falls inside "each ad's spend range × its share of impressions in the state"
      for both candidates in SP, MG, RJ, BA and RR. So impression shares are a fair stand-in for spend by state.
    - Regions without a state: `Unknown` (1,097 ads) and two Uruguayan departments (6 ads), kept by name.
  - [x] 9d. The link table from candidate to advertiser (2026-11-21), from the Ad Library Report (no API needed):
    `ingest-ads` (`just ingest-ads`) → `processed/meta/candidate_advertisers_2026.parquet` (5,917 page × disclaimer
    rows, 5,720 candidates, 5,821 pages, R$ 488M) and `candidate_advertiser_spend_by_state_2026.parquet` (58,371 rows).
    Links by campaign CNPJ in the disclaimer (1,007 rows), by full name after `2026` (4,881), by name + office for
    homonyms (16), and by name ignoring spaces with an office right after (13). 14 pages are shared by two candidates
    (flagged, split by disclaimer). Checks: `just check report ads`.
    - Against the TSE: correlation 0.998 over 5,439 candidates; median Meta/declared ratio **0.878 for every office**,
      which fits taxes on top of Meta's invoices (PIS/COFINS 9.25% + ISS 2.9%; to confirm on an invoice).
    - Not linked yet: 206 disclaimers mention 2026 (R$ ~9.8M): spelling differences (`SOUZA` for `SOUSA`, a missing
      middle name, `Bruno Engler 2026`). They need a **manual link list**, not looser matching. 9 homonym rows (same
      name and office; some are one person with two registrations, others are in two states).
    - 3,991 candidates declared Meta spending to the TSE with no Report link (R$ 127M, median R$ 6,900): ads under
      a page or disclaimer that doesn't name them. Still open: page ↔ declared Instagram username (step 10).
- [x] **10. Instagram model** (`ingest-ig`)
  - [x] 10a. Business Discovery for the same candidates; keep the raw JSON responses.
    `just fetch-instagram-sample` (`ingest-ig fetch-sample`) asks for the 15 usernames Lula and Flávio declared to
    the TSE: the profile (followers, following, post count: today's) and the posts since 2026-08-16 (id, date, type,
    product type, likes, comments; **no captions**), 50 per answer, 3 s between calls →
    `data/raw/meta/instagram/president_2026_round_2/<username>/answer_NNN.json`. A username Meta can't see is an
    outcome saved as `not_visible.json`, not an error. Each answer saves `request.fetched_date` (since 2026-11-25).
    Results (run 2026-11-25): 13 of 15 visible, 4,679 posts, no answer with a token in it.
    - Not visible: `comitepopularoficial`, and `lulaoficialbluesky.bsky.social` (a Bluesky handle the TSE
      declaration put in the Instagram field; step 4 accepted it because dots are valid in usernames).
    - `flaviocomaverdade` (52k followers) and the two `denunciabr_reserva*` accounts have 0 posts.
    - **Open:** `geracaolula` (247 fetched of `media_count` 357, oldest 2026-08-28) and `tvcelular.com.br` (110 of
      142, oldest 2026-09-06): Meta sent a last page that wasn't full, so the fetch ended before 2026-08-16.
      `media_count` seems to count posts Business Discovery doesn't list (archived? collaborations?). Check by
      hand on the profile before trusting "posts per week" for those two.
  - [x] 10b. Tables `instagram/accounts` and `instagram/posts` (`ingest-ig` with no argument, offline;
    `just ingest-instagram`; the fetch recipe also runs it). Columns in `docs/columns.md`; views
    `instagram_accounts`, `instagram_posts`; checks 7–12 in `just check report instagram` (joins, repeats and
    counts all 0). 15 accounts, 4,679 posts; likes hidden on 13. Captions: fetched in step 11a; shown on the site or not: step 13 (#11).
- [ ] **11. Fetch what the correlations need** (the inputs listed in `docs/CORRELATIONS.md`). Each fetch saves raw
  answers and a table, like steps 9 and 10. Texts are kept in `data/raw/` and `data/processed/`, which are never
  deployed; what the site may show of them is decided in step 13.
  - [x] 11a. Instagram: add `caption`, `permalink` and `children{media_type}` (carousel parts) to the posts. Test
    once in the Explorer whether `view_count`, `collaborators` and `category` work on other accounts.
    Code ready (2026-11-26): the fields are asked, and `instagram_posts` has `caption`, `permalink` (only
    `https://www.instagram.com/` links accepted), `carousel_item_count`, `carousel_media_types`, `view_count`. Explorer test (2026-11-26):
    `view_count` works (only on some posts: videos, reels); `category` and `collaborators` are refused (#100).
    **Whole year (decided 2026-11-26):** every fetch goes back to 2026-01-01, to compare the accounts before and
    during the campaign. Instagram posts since 2026-01-01; ads delivered 2026-01-01 .. 2026-11-25. About 3× more
    Instagram calls, so a rate-limit error now waits 15 minutes and asks again (up to 8 times) instead of stopping.
    **Continue after a stop (2026-11-26):** both fetches (Instagram and ads) keep what a stopped run saved in
    `<sample>.part/` and continue from there (finished accounts or requests are skipped, the unfinished one is asked
    from its saved `next_after` cursor). A rate limit or an expired token costs a rerun, not the progress.
    Delete the `.part` folder to start over.
    Followers before the campaign can't be recovered (a snapshot of the fetch day); posts and their dates can.
    Pre-campaign ads may carry a disclaimer without "2026": they're fetched (by page), but may not link to a
    candidate (`candidate_id` null). **Fetched (2026-11-27):** 13 visible accounts, posts since 2026-01-01.
  - [x] 11b. Ad Library: add the ad texts (`ad_creative_bodies`, `ad_creative_link_titles`,
    `ad_creative_link_descriptions`).
    Code ready (2026-11-26): the four `ad_creative_*` text fields are asked, into the new table `meta/ad_texts`
    (one row per text and version; view `ad_texts`). The ads fetch also waits on rate limits now, like Instagram.
    **Fetched (2026-11-27):** 396 answers, ads delivered 2026-01-01 .. 2026-11-25: 19,741 ads (18,635 linked to a
    candidate by their disclaimer), 37,492 text rows.
  - [x] 11c. Ad Library: ads from pages not linked to a candidate, by `search_terms` (the candidate's name), to
    see the pages around them (party, supporters).
    Code ready (2026-12-02): `just fetch-ads-name-search` searches each candidate's `ballot_name` as an exact phrase
    (`LULA`, `FLAVIO BOLSONARO`), same dates as 9b, into `data/raw/meta/ads/president_2026_round_2_name_search/`.
    The ads go into the same tables (kept once; an ad the page fetch already has keeps that sample), and the new
    table `meta/ad_name_search_results` says whose name found each ad (view `ad_name_search_results`). Found by
    name means **mentions**, for or against: never counted as the candidate's ad. Pages of private people come
    with it (security file, #11). To do: run it, then check how many ads `LULA` brings (a request stops at 1,000
    answers = 50,000 ads) and whether the search ignores accents and case.
    **Fetched and checked (2026-12-04):** president: `LULA` 3,318 answers (165,835 ads), `FLAVIO BOLSONARO` 128
    (6,317); both end on an empty page, under the 20,000-answer cap. Governors (2026-12-02): 622 answers. Findings:
    - **Accents and case are ignored:** `FLAVIO BOLSONARO` finds 2,767 ads with the name in the text, only 1,874
      of them spelled without the accent; `VICENTINHO JÚNIOR` 370 and 264.
    - **The exact phrase holds:** ads where only the separate words appear are 0–3%.
    - **Meta finds names we can't see:** 69,963 of the `LULA` ads (42%) have it in neither the text nor the page
      name or disclaimer (governors: 2–30%). Probably text in the image, video or audio, which the API doesn't
      give. A mention we can't show is still counted as found by name, never as seen in the text.
    - **`CADU DE LULA`:** all 878 of his ads come back in `LULA`; in 517 the only `LULA` is his name. Step 12
      must drop those from Lula's mentions.
    - **`ALLYSON`:** 1,549 of 2,432 ads say `ALLYSON BEZERRA`; 159 have nothing about RN (other Allysons, ~7%).
  - [x] 11d. TSE electorate profile per municipality and zone (age, gender, schooling), from `cdn.tse.jus.br`.
    **Done (2026-11-27):** table `electorate_profile` (`just ingest-tse`). 28 CSVs (27 states + ZZ abroad), 11.0 million
    rows summed into 1.65 million groups (municipality × zone × gender × age band × schooling), 158,745,463 voters
    (roll of 2026-07-14). Marital status, race, gender identity, quilombola and interpreter are not read. Checks: no
    repeated group; the 6,292 (municipality, zone) pairs match `votes` both ways; every municipality outside ZZ has
    an IBGE code. Raw ZIP 408 MB, 2.5 GB extracted under `data/raw/tse/perfil_eleitorado/`.
  - [x] 11e. IBGE Censo 2022 per municipality: religion (Catholic, evangelical, none...), urban/rural, income,
    literacy. Check first that religion is published per municipality.
    **Done (2026-11-27):** new crate `ingest-census` (`just ingest-census`), host `servicodados.ibge.gov.br` (the API
    behind SIDRA, no token; security file, rule 1). Table `census_municipalities` (5,570 rows) from SIDRA tables
    10198 (religion), 9923 (urban/rural), 9543 (literacy), 10295 (income per person). Limits: religion is per
    municipality only for people aged **15 or more**, and only as **preliminary sample** estimates (June 2025);
    evangelicals are one group (no split by church). Brazil: 203,080,756 people, 87% urban; of the 15+, 57.1%
    Catholic, 26.4% evangelical, 9.2% no religion. Joins: every census row has a TSE code and a map shape; only
    Boa Esperança do Norte (MT, created after the census, 4,323 voters) has no census row.
  - [ ] 11f. Hand-written lists in `config/`: `themes.toml` (the words that count as each theme, and each term's
    bubble: bolsonarist, leftist, populist, or unlabeled; version 2, 2026-11-26: 22 themes, 317 terms,
    114 still unlabeled; open: the direction of
    the corruption labels) and `events.toml` (dated events, each with a source
    link).
  - [x] 11g. Second sample: the six governor races with a 2nd round (AC, AM, DF, ES, RN, TO; 12 candidates),
    as `governor_2026_round_2`, through the same fetches (ads, Instagram). More candidates, so comparisons across
    candidates start to mean something.
    Code ready (2026-12-02): a sample is now its races (office + round, every state), and every fetch takes
    `--sample <name>`; in `just`, `just sample=governor_2026_round_2 fetch-ads-sample` (also `fetch-ads-name-search`
    and `fetch-instagram-sample`). The president's stays the default. What the tables say before fetching: each of
    the 12 has one linked page (~18,000 ads in the Report in all) and 18 declared usernames. Name search notes:
    `ALLYSON` is one word (expect ads about other people named Allyson), `CELINA LEÃO` and `VICENTINHO JÚNIOR`
    have accents, and RN's `CADU DE LULA` also comes back in the president's `LULA` search.
    **Fetched (2026-12-02/03):** page ads 21,718 ads, name search 622 answers, Instagram 16 accounts (14 visible,
    14,158 posts). Name search findings: see 11c.
  - [x] 11h. Accounts that stopped early. After the whole-year fetch (2026-11-27), four accounts stopped on a page
    shorter than 50 posts, with posts left on the profile: `brasilcomlula` 2,365 of 2,743 (oldest 2026-06-11),
    `brasilquermais` 529 of 798 (2026-04-30), `geracaolula` 247 of 357 (2026-08-28), `tvcelular.com.br` 110 of 142
    (2026-09-06). The fetch took a short page as the last one. Now it follows the cursor until an empty page, and
    `just fetch-instagram-sample <username>...` asks only those accounts again (the rest is kept). If they still
    stop there, the profile count includes posts Business Discovery doesn't show (archived, hidden), and that's the end.
    **Result (2026-11-28):** asked again, all four stopped at the same post, on a page with no cursor at all: that's
    where they end on Business Discovery. The rest of `media_count` isn't shown (archived or hidden posts).
- [ ] **12. Engine: process** (new crate `correlation-engine`, offline, no network; design in
  `docs/ENGINE_MODEL.md`, options in `docs/ENGINE_BRAINSTORM.md`, elements in `docs/CORRELATIONS.md`). Rewritten
  2026-12-10. Each rule is tried first in DuckDB (`tools/sql/`), then written in Rust with tests.
  - [x] 12a. **The contract first:** the JSON files the engine writes and the page reads, with an example of each
    and a `version` field: one file per candidate, map files per office, the search index, the curve's α and τ.
    In a new `docs/site_data.md`. Texts: each distinct text once per candidate file, items point to it by number.
    **Written (2026-12-10):** `docs/site_data.md`, version 1: `search.json`, `maps/<office>_round_<n>.json`,
    `candidates/<candidate_id>.json`, `settings.json`, `themes.json`; 5 open points in its §8.
  - [x] 12b. **Links:** each ad to its candidate (disclaimer; or the candidate's own page, which also takes the
    ~61,000 pre-campaign ads without "2026" in the disclaimer; shared pages flagged, never credited). Name-search
    ads as **mentions**, never the candidate's own; a hit is dropped when the name only appears inside another
    candidate's name (`CADU DE LULA` in `LULA`). Ads chosen by candidate and office, never by `sample`.
    **Done (2026-12-10):** new crate `correlation-engine`, `just link-ads` (now `just engine`) → `engine/candidate_own_ads` and
    `engine/candidate_mentions` (`docs/columns.md`); tried first in `tools/sql/q/links.sql` (`just check links`).
    With the data of 2026-12-10: 316,492 own ads (90,556 by `own_page`; 1,248 on 14 shared pages go to no one);
    159,818 mentions (109,754 by another candidate). Dropped as inside another name: `CADU DE LULA` 572,
    `LULA DA FONTE` 209, `CINTHIA DE ALLYSON` 102... To run again after every fetch.
  - [x] 12c. **Elements:** posts and ads → words, themes and bubbles (`config/themes.toml`), hashtags, mentions,
    emojis, format.
    **Done (2026-12-11):** `just engine` (was `link-ads`) → `engine/item_elements` (`docs/columns.md`). **No
    stemmer** (decided 2026-12-11): `rust-stemmers` joined derived words (`trabalhador` matched every `trabalho`:
    231,210 text rows against 29,667 with the word; `milei` matched `mil`, `entregador` `entrega`). A word now
    matches itself, its plural and its feminine (`elements::word_forms`). First run: 661,806 items (124,988
    posts, 536,818 ads with texts); 370,230 have a theme term. Most found: `família` 66,602 items, `saúde`
    61,566, `🇧🇷` 53,873, `fé` 34,576, `educação` 32,677, `trabalhador` 27,833. Seen for the lists:
    `espírito santo` (12,713) is mostly the state, not the Holy Spirit.
  - [x] 12d. **Per candidate:** the candidate card (won/lost, votes, office, party); the demography card (vote
    share per municipality against the census and electorate profile, said as places, never people); the
    Instagram/ads card (Meta spend ranges, the TSE's exact boosting spend, **spend per theme**); the items (posts
    and ads) with date, format, themes, fetch-day counts, upload time, spend and impression ranges. The timeline
    ends per candidate: the day before their last round (2026-10-03 or 2026-10-24).
    Done 11/12/2026: `just engine` writes 20,989 files to `data/processed/engine/candidates/` (466 MB, ~2 min).
    Checked against DuckDB: Lula's votes and shares in both rounds, and his literacy correlation in round 2
    (−0.676, weighted, 5,570 municipalities). Items: 488,839 own ads, 100,821 posts, 156,527 mentions; 9,707
    candidates have spending. Found on the way: the disclaimer "Federação FE Brasil" was read as the term `fé`
    (10,550 of Lula's ads under religion), so `config/themes.toml` now has an `ignored` list of phrases that use
    their words up without counting; 19 fetched accounts are declared by several candidates (a party's), and
    their posts go to nobody. Lula's file is 79 MB (143,819 mentions): open point 6 of `docs/site_data.md`.
  - [x] 12e. **Map data per office:** winners per state (president, governor, senator) and municipality; the
    elected deputies per state.
    Done 13/12/2026: `just engine` writes 8 files to `data/processed/engine/maps/` (2.7 MB). Elected per office
    and round equal DuckDB's (president 0 then 1, governor 21 then 6, senator 54, federal deputy 505, state
    deputy 1,011, district deputy 24; Amapá's deputies have no results yet). São Paulo city's most voted for
    president, senator and federal deputy equal DuckDB's.
  - [x] 12f. **Search index:** every candidate (name, ballot name, office, state, party, id), accents folded.
    Done 14/12/2026: `just engine` writes `data/processed/engine/search.json`, 20,989 candidates, 5.4 MB (0.9 MB
    gzipped). The page must fold typed text like `tables::name_text::normalize` (step 13c).
- [x] **13. Engine: write and show** (static site, rule #12 unchanged: no code of ours runs on the host).
  - [x] 13a. **Write:** the engine's results → `data/site/` in the 12a format; texts cut, `@mentions` removed;
    `build-site` allowlist and hashes extended. Measure the largest candidate's file.
    Done 14/12/2026 (decided that day: 280 characters, also without e-mails, links and phone numbers; the 500
    most seen mentions plus `mentions_by_day`). `just engine` writes everything the site gets into
    `data/processed/engine/site/` (candidate copies, `search.json`, `maps/`, `themes.json`); `build-site` copies it
    by name pattern (another name stops the build) and writes `manifest.sha256`. Site candidate files 352 MB;
    Lula's 9.8 MB (1.3 MB gzipped), nearly all 18,466 own ads and 6,541 posts. Checked over every site text: no
    `@`, link or e-mail left, none over 280; the phone pattern, sampled, only took phone numbers.
    `settings.json`: written in 13c.
  - [x] 13b. **Security before WASM:** #12.8 updated (`'wasm-unsafe-eval'` in the CSP; `.wasm` in the allowlist and
    the hash manifest). Then install the `wasm32-unknown-unknown` target and `wasm-bindgen` (approved 2026-12-10).
    14/12/2026: #12.8 written (only `'wasm-unsafe-eval'`, never `'unsafe-eval'`; no WASI; the crate pinned with `=`
    to the CLI's version; the generated `.wasm` and glue copied by name into `data/site/wasm/`, in the manifest,
    the glue checked by `just lint-web`; served as `application/wasm`). CSP in `web/index.html` and `.wasm` in
    `tools/serve.mjs` done. Found installed already: the `wasm32-unknown-unknown` target and the `wasm-bindgen` CLI
    0.2.111 (the newest crate is 0.2.130, 30/10/2026). **Decided 14/12/2026:** pin `=0.2.130`; the CLI is updated by
    hand (`cargo install wasm-bindgen-cli --version 0.2.130 --locked`; installed 14/12/2026). The allowlist code
    comes with the module (13c).
  - [x] 13c. **The WASM module:** for one candidate's file and a day: the items that exist by then, their views,
    likes and comments at that day (the growth curve, `docs/ENGINE_MODEL.md` §4), the ranking for the chosen filter
    (spending, most paid, most viewed, most engaged), the sums for the cards. Tested natively like the rest.
    Done 14/12/2026: new crate `site-engine` (`just build-wasm` → `data/site/wasm/`, 232 KB + 9 KB glue); query and
    answer in `docs/site_data.md` §9. `spending` = own ads delivering on the day, `most_paid` = own ads started by
    the day (both by spend range; ranges never split per day). `settings.json` written by the engine now (data
    dates: TSE 2026-12-10, newest ad 2026-11-25, Instagram 2026-12-12). On Lula's real file (9.7 MB), in Node:
    read in 80 ms, each day's answer in 2–9 ms. `build-site` copies the module by name; `just lint-web` checks the
    glue; `just lint` runs clippy for `wasm32` too.
  - [x] 13d. **The page (JS shell):** office filter; the map in the center (no candidate: the office's winners;
    deputies: the elected per state; a candidate: their votes); the search box at the upper middle left; the three
    cards; the timeline at the bottom with its movable day and filters. `textContent` only (`just lint-web`).
    Done 14/12/2026: `web/main.js` and its modules (`page_text.js`, `labels.js`, `search.js`, `map.js`, `cards.js`,
    `timeline.js`); the old step-8 page is replaced. Choices made: the office map colours each municipality by
    the party of its most voted candidate, only the 3 parties with most municipalities in colour and the rest
    grey ("Outros"; more hues can't be told apart on a map by colour-blind readers); a candidate's map is one
    blue scale up to their 95th percentile share, zoomed to their state; ranges always shown with both ends
    ("R$ 1,2 mi a 1,8 mi", Meta's open band as "1 mi ou mais"); the address keeps the candidate
    (`#candidato=<id>`); each own ad links to its Ad Library page and each post to Instagram, in a new tab, with a
    warning under the link that it leaves the site (decided 14/12/2026; security #12.7). Checked in headless
    Chromium on the real data. Found and fixed in the engine on the way: posts fetched in both rounds had their
    terms counted twice (`read_post_texts`); ads in Meta's open top band of impressions (1,000,000 or more, 6,467
    ads) were left out of `spending` and ranked last among mentions (Lula's Meta spend was R$ 7.5–10.8 mi instead
    of R$ 14.4–19.2 mi); `top_municipalities` now carries the names. Left for later: the old
    `results/president_2026_round_2.json` is still written by `build-site` but no longer read.
  - [x] 13e. **Charts:** the chart library chosen by measuring its weight (decided 2026-11-26), for the graph view
    of the terms' engagement (moved from 13d: it needs the library).
    Done 15/12/2026: ECharts 6.1.0 vendored (1.1 MB, 368 KB gzipped), loaded only when "Ver gráficos" opens;
    measured on Lula's file in headless Chromium with the CPU slowed 4×: 885 ms from the click to six charts
    drawn (library loaded and parsed included), so no build-time SVG is needed. Charts computed in the browser
    from the candidate file (no engine change): Q11 (terms with most engagement), Q1 (themes' share of posts,
    both candidates when comparing), Q2 (themes per week, campaign shaded), Q3 (formats: posts and median
    engagement, two charts), and the terms found together (a network on a circle). Not done: Q10's network of
    accounts and pages (needs the bubbles' data), Q4–Q9, Q12, Q13.
  - [x] 13f. **Freeze the schema:** every column in `columns.md`; the new risks in the security file.
    Done 15/12/2026: every column of the 22 Parquet tables in `data/processed/` is in `docs/columns.md` (checked
    against the real files; `instagram_usernames` given its table), and every field of the site files in
    `docs/site_data.md` (112 names). Security #11 marked handled, with how the site keeps each rule; new
    `just check-site` (run by `just build-site`): no banned field, `@mention` or e-mail in `data/site/`.
    From here on step 14 only adds rows; a new column or field goes in these two files first.
  - Not blocking, filled in any time (data, not code): the corruption labels and the 114 unlabeled terms in
    `config/themes.toml`; `config/events.toml` (event marks on the timeline).
- [ ] **14. Fetch everything:** all candidates with a username, in batches within the API rate limits,
  fetching only what changed (like the ETag check for TSE files).
  **Plan (decided 2026-12-02, cut 2026-12-03):** one sample per office, round 1 (every candidate runs in it).
  President and governor: everyone (`president_2026_round_1`, `governor_2026_round_1`). Senator and deputies:
  those elected plus the 2 most voted who weren't, per state (`senator_`, `federal_deputy_`, `state_deputy_`,
  `district_deputy_2026_round_1_elected_and_runners_up`; `tables::race_selection`): 108 + 557 + 1,061 + 26
  candidates. Why the cut: Business Discovery allows **~70 calls/hour** (measured 2026-12-03: bursts of 59–75
  calls, then blocked 60 min), so everyone (60–130k calls) would take months. The block is Meta's error code 4,
  "Application request limit reached": a limit on our app, shared by every fetch that uses it, with no
  legitimate way to raise it. With the cut: 1,967 candidates,
  2,229 usernames, ~19,000 Instagram calls (~11 days); ~470,000 page ads (~7 h); name search ~500,000 ads (~8 h).
  A race without results (Amapá's deputies) brings only its elected (none yet), no runners-up.
  A fetch on a finished sample is refused unless `just refresh=true` (two quota-wasting restarts on 2026-12-02/03).
  - Name search **only for president, governor and senator** (the code refuses it for deputies: their ballot
    names are often common, so the search finds mostly other people).
  - Instagram **office by office, governor and senator first** (all Instagram fetches share one quota).

**Decisions to make along the way:** how to show ranges on the page; the exact cut of captions and ad texts
(step 13a). (Shared accounts: flagged, never credited to one candidate, step 12b.)

**Decided (2026-11-26):** captions and ad texts are shown cut, with `@mentions` removed (full text only in `data/`);
word roots through a stemmer library (`rust-stemmers`, step 12; **replaced 2026-12-11** by plural and feminine
forms, step 12c); a full chart library (ECharts or similar), with its
weight measured, falling back to charts drawn at build time as SVG (`docs/CORRELATIONS.md` §4).

## To look at later

- **Pages whose "paid for by" text doesn't name the 2026 campaign** (found 2026-11-21). Example: candidate
  `110002543926`, Vilmar Rigo ("Bolsonaro da Shopee", federal deputy, MT). He declared R$ 105,000 to Facebook to the
  TSE, but no Report row links to him. His ads are on page `240182482522442` "Vilmar Bolsonaro" with the text
  `Vilmar Bolsonaro` (R$ 75,151, 115 ads, 98% in MT): no `ELEICAO 2026`, no full name, no CNPJ. He declared
  `facebook.com/VILMARBOLSONARO` to the TSE.
  - A rule comparing the **declared Facebook URL** (`social_links`) with the **page name** (ignoring spaces and
    accents) finds pages for 173 of the 3,991 unlinked candidates (158 pages; R$ 6.2M declared, R$ 7.2M in the Report).
  - **The Report can't be used for these pages' spend.** The same page mixes texts: the candidate's plain name,
    `ELEICAO 2022 ...`, `ELEICAO 2024 ...`, and "These ads ran without a disclaimer" (in the 386 rows found: 64 name an
    older election, 125 have no text). With "all dates" only, 2026 campaign ads can't be told apart.
  - **The APIs give no direct link either** (checked against what we have access to, 2026-11-21):
    - Ad Library API (`ads_archive`): searches by page ID or by ad text; each ad has `page_id`, `page_name` and
      `bylines`, but no page username or URL and no Instagram account. Searching the ballot name in ad texts would
      only give us the same name match.
    - Looking up a page by its username (`graph.facebook.com/VILMARBOLSONARO?fields=id`) needs the
      "Page Public Metadata Access" feature, which needs app review. Our token has `public_profile` only.
      Not tried yet: confirm the refusal once, with the token in an environment variable (rule 6).
    - Instagram Business Discovery returns the Instagram account (username, name, bio, website, followers, posts),
      not the Facebook page linked to it.
  - **Possible plan:** a new link method `declared_facebook_page` that records the page as the candidate's (so
    step 9b fetches its ads) but credits **no** Report spend. The spend comes from the API, filtered to the campaign
    dates (`ad_delivery_date_min` / `max`), and only for ads whose `bylines` aren't another candidate's.
    The page-name match must also check the state (most of the page's spend in the candidate's state).
  - Side note, to check: those ads carry neither the CNPJ nor "Propaganda Eleitoral". The TSE rules for boosted
    content (Res. 23.610/2019, art. 29) seem to require both. Not verified against the current text.

## Done: TSE and IBGE ingest and the first map

- [x] **1. Workspace setup** — Cargo workspace (`crates/*`), empty `ingest-tse` binary crate, `/data` git-ignored
- [x] **2. Download and unzip** one TSE file, skipping it if already on disk (`ureq` + `zip`)
- [x] **3. Read the Latin-1 CSV** into typed Rust structs (`csv` + `encoding_rs`)
- [x] **4. Extract Instagram usernames** from declared URLs, with tests from real messy examples
- [x] **5. Write Parquet** and inspect it with DuckDB (v2.0.0): `data/processed/tse/declared_social_links_2026.parquet`
  (63,251 links + `instagram_outcome`) and `instagram_usernames_2026.parquet` (20,172 rows, one per candidate + username).
  Checks: `just check report instagram`. DuckDB found two parser bugs, now fixed: `instagram.com/channel/<id>` taken
  as the username `channel` (32 candidates), and `INSTAGRAM/FACEBOOK @x` taken as the username `facebook`.
- [x] **6. Candidates and results** files
  - [x] 6a. `consulta_cand` → `candidates_2026.parquet` (21,017 rows: one per candidate per round, personal data left out)
  - [x] 6b. `votacao_candidato_munzona` → `votes_by_municipality_zone_2026.parquet` (6.7M rows, streamed; 3.2 GB CSV → 63 MB, 50 MB RAM)
  - 6c. `votacao_secao` (votes per polling section): **moved to Phase 2** (decided 2026-11-14). One ZIP per state,
    808 MB for SP alone (about 5 GB in total), and it needs the polling-place file to be placed on a map.
  - Checks: `just check report results`
- [x] **6½. Split the workspace** (2026-11-14), see "Project layout" below
- [x] **7. Map base** — municipality boundaries, TSE↔IBGE code lookup, PMTiles
  - [x] 7a. TSE↔IBGE codes: the TSE's official `municipio_tse_ibge.zip` (same CDN) → `municipality_codes_2026.parquet`
    (5,571 rows). Every municipality with votes has an IBGE code. Checks: `just check report results` (queries 8–9).
  - [x] 7b. Boundaries (`ingest-ibge`, 2026-11-16): IBGE `BR_Municipios_2025.zip` (shapefile, 237 MB, host
    `geoftp.ibge.gov.br`) → `processed/ibge/municipalities_2025.parquet` (attributes) and `municipalities_2025.geojsonl`
    (470 MB, intermediate). 5,571 municipalities + 2 lagoons (`4300001`, `4300002`: no votes, no region).
    Every TSE municipality has a shape (`just check report results`, query 10). The IBGE API GeoJSON (12 MB) was
    rejected: it lacks Boa Esperança do Norte (MT, created 2025), and ignores `periodo`.
  - [x] 7c. PMTiles with `tippecanoe` v2.49 (apt): `processed/tiles/municipalities_2025.pmtiles`, 47 MB, zoom 0–11,
    layer `municipalities` with `ibge_municipality_code`, `municipality_name`, `state_abbreviation` only. Shared borders simplified once. Run: `just ingest-ibge` (~80 s).
- [x] **7½. Descriptive names** (2026-11-18): every table, column, struct and variable renamed from the TSE/IBGE
  abbreviations (`sq_candidato`, `nm_mun`...) and one-letter names to descriptive English. Clippy now refuses names of
  1–2 characters and a list of cut words (`clippy.toml`). Source columns: [columns.md](columns.md).
- [x] **8. First map**: a static page (MapLibre + PMTiles) colouring municipalities by one race's result
  - [x] 8a. `build-site` (2026-11-18): president, 2nd round, valid votes per IBGE municipality →
    `data/site/results/president_2026_round_2.json` (124 KB, 5,571 municipalities; abroad left out).
    Lula 64,056,078, Flávio Bolsonaro 59,654,544: equal to DuckDB's sums without `ZZ`.
  - [x] 8b. `web/` (index.html, style.css, map.js): MapLibre GL JS 6.16.0 + pmtiles 4.5.0, vendored in `web/vendor/`
    (see its README), coloured by the leader's share (red Lula ↔ blue Flávio, white = 50/50); hover shows votes.
    Votes are attached to the tiles with `setFeatureState` (feature id = `ibge_municipality_code` via `promoteId`).
    Strict Content-Security-Policy: only the site's own files. Checked in headless Chromium: no console errors.
  - [x] 8c. `just build-site` builds `data/site/` (47 MB: page, libraries, tiles, results); `just serve` views it at
    http://127.0.0.1:8000 (`tools/serve.mjs`, dev-only, supports HTTP Range).

## Project layout

```
crates/
  files/       library: download (HTTPS, host allowlist), extract (ZIP checks), safe_fs, data_root
  tables/      library: one struct per Parquet table (`tables::tse::*`, `tables::ibge::*`), ParquetSink to write,
               read_all/read_batches to read; `TseCsvColumns` maps TSE CSV headers to field names
  ingest-tse/  binary:  the TSE pipeline (CSV reading, Instagram usernames, campaign finance), writes the tse tables
  ingest-ibge/ binary:  IBGE mesh → ibge table, GeoJSON, PMTiles (runs tippecanoe)
  ingest-ads/  binary:  Meta Ad Library Report (saved by hand) → candidate ↔ page links and spend, the meta tables;
               `fetch-sample`: ads of linked pages from the Ad Library API
  ingest-ig/   binary:  declared Instagram usernames → Business Discovery (profiles, posts), raw answers → tables
  build-site/  binary:  data/site/, the only folder ever deployed: page + vendored libraries + tiles + results JSON
web/           the page's source (index.html, style.css, map.js) and vendor/ (MapLibre, PMTiles)
tools/
  check.just   `just check <command>`: DuckDB commands on the tables (candidate, top-municipalities, instagram, elected, sql, shell...)
  sql/         views.sql (one view per table), report_*.sql (checks), q/*.sql (queries behind the commands)
  serve.mjs    dev-only web server for data/site/ (`just serve`)
justfile       `just` lists everything; `just ci` = fmt + clippy + tests + cargo audit
clippy.toml    banned file-system calls (#8) and the naming rules (no 1–2 character names, no cut words)
```

New crates (`ingest-ibge`, `ingest-ig`...) download with `files` and read/write tables with `tables`.
A new table = a struct + `impl Table` in `tables` (+ `impl TseCsvColumns` if read from a TSE CSV),
and a line in [columns.md](columns.md).

Security: [security_risc_to_evaluate.md](security_risc_to_evaluate.md). Risks 2–9 are fixed and #1 partly;
#10 is a process (`cargo audit`), and #11 has rules for steps 4–7 and the site.
**⚠️ Before any deploy, read the deployment rules (#12):** no `tools/`, DuckDB CLI or `data/raw/` on the server.

## Data notes found so far

- TSE 2026 datasets are listed by the CKAN API:
  `https://dadosabertos.tse.jus.br/api/3/action/package_search?q=2026`
- Key files:
  - `consulta_cand/consulta_cand_2026.zip` — candidates
  - `consulta_cand/rede_social_candidato_2026.zip` — declared social networks
  - `votacao_candidato_munzona/votacao_candidato_munzona_2026.zip` — votes by municipality and zone
  - `votacao_secao/votacao_secao_2026_<UF>.zip` — votes by polling section, one ZIP per state
  - dataset `prestacao-de-contas-eleitorais-2026` — campaign finance
- CSV format: ISO-8859-1 (Latin-1), `;`-separated, quoted fields, CRLF line endings.
- Each ZIP has one CSV per state plus a `_BRASIL` file containing all of them; read only `BRASIL` to avoid double counting.
  Watch out: there is also a `_BR` file. It holds the presidential race (`SG_UF = "BR"`), not the whole country.
  The 27 state files plus `_BR` add up to exactly `_BRASIL` (63,251 rows in `rede_social_candidato_2026`).
- Download URL pattern: `https://cdn.tse.jus.br/estatistica/sead/odsele/<folder>/<file>.zip`
  (`rede_social_candidato_2026.zip` is 3.0 MB). Each ZIP also includes a `leiame.pdf` describing the columns.
- `encoding_rs` decodes the "ISO-8859-1" label as Windows-1252 (WHATWG rule). They differ only in bytes 0x80–0x9F,
  and the 2026 social-networks file has none of them, so the result is identical.
- In `csv` crate errors, trust `record N`: the `line:` it prints is one too low on CRLF files.
- `rede_social_candidato_2026`: 63,251 links, 18,542 candidates, 19,981 rows mentioning "INSTAGRAM".
  `SQ_CANDIDATO` doesn't fit in a u32 (values up to 280002554490). One candidate (`60002536979`) declared 913 links.
  Some values were already garbled by the TSE (`WHATSAPP 01 ¿ (44)...`), and some aren't URLs at all (`NÃO POSSUI`).
- TSE publishes no checksums (the CKAN `hash` field is empty), but the CDN sends an `ETag`, which we use to detect updates.
- Files are saved under `data/raw/tse/<folder>/`, and each ZIP is extracted to a folder with the same name.
- `SQ_CANDIDATO` is the candidate ID that joins candidates, social networks, votes and finance.
- 16,535 candidates declared an Instagram link, but the links are messy: uppercase, `?igsh=` tracking parameters, `INSTAGRAM: @handle` text, links to posts instead of profiles.
- Step 4 results (`src/instagram.rs`, file of 2026-11-12): **17,563 of 18,542 candidates** have at least one username.
  - Counted by the most certain way their username was found: 15,812 from links, 670 from text like `INSTAGRAM: @x`,
    and 1,081 only from a bare `@x`, which could also be TikTok or X.
  - Not usable: 92 links to posts or reels, 25 Instagram links that aren't profiles, 87 values with no single handle
    (e.g. `INSTAGRAM BETO RICHA`), and 78 invalid handles (accents, hyphens, over 30 characters). Invalid handles are reported, not guessed.
  - 1,785 candidates declared more than one username: personal and campaign accounts, sometimes party colleagues (one lists 5).
  - `utm_source=ig` in Linktree and site links is a tracking tag, not an Instagram profile.
  - To confirm with Business Discovery: the bare-`@` handles, and whether trailing `.` is really never part of a username.
  - Open: 2 bare-`@` values are Bluesky handles (`@x.bsky.social`) taken as Instagram usernames (found 2026-11-14).
  - `INSTAGRAM_SAMPLES=<n> cargo run -p ingest-tse` prints n examples of each outcome to review the rules.
- **Shared accounts (decide before the ads-vs-votes map):** many usernames aren't the candidate's own. In BA, 84–91 PSOL
  candidates each declared the same 4 accounts (`ronaldomansur.psol`, `meirereis.psol`...), and PSTU and Unidade Popular
  candidates list local party accounts. 17 usernames are shared by 5 or more candidates (472 rows). Their posts and ads
  can't be credited to one candidate.
- Share of candidates with a username per state: from 87% (AC) to 97.8% (SE).
- Step 6 (files of 2026-11-14):
  - Parquet totals equal the CSV: 6,742,678 rows, 787,855,424 nominal votes, 786,479,252 valid votes.
  - Every vote row joins to a candidate (`candidate_id` + `round_number`).
  - President: Lula (PT) elected in the 2nd round with 64.3M valid votes against 59.8M for Flávio Bolsonaro (PL).
  - Elected with an Instagram username: 100% of governors and senators, 99% of federal and 96% of state deputies.
  - **Amapá (AP): no federal or state deputy results yet.** No vote rows for those offices, and no result for its
    285 deputy candidates (so 505 of 513 federal and 1,011 of 1,035 state deputies are marked elected). Every other
    AP office is there. The pipeline will pick the results up when the TSE updates the files.
    Still missing on 2026-11-20, although the TSE republished the votes and candidates files that day.
  - `SG_UF = 'ZZ'` = votes cast abroad (2,604 rows, 702,533 valid votes): no Brazilian municipality, not on the map.
  - Vote types: `Válido`, `Anulado`, `Anulado sub judice` (pending in court, 1.26M votes), `Válido (legenda)`.
    Use `valid_nominal_votes` for results.
  - TSE "no value" markers: `#NULO` / `#NE` for text, `-1` for numbers. `tse_csv::null_text` / `null_code` turn them into nulls.
  - The candidates file has each candidate's full CPF, voter ID, e-mail, birth date, race and marital status.
    None of it is kept (see the security file, #11).
- TSE and IBGE use different municipality codes (5-digit vs 7-digit); a lookup table is required. Official source still to be confirmed.
- Campaign finance (files of 2026-11-20):
  - Dataset `prestacao-de-contas-eleitorais-2026`. Its candidates ZIP holds per-state CSVs plus four `_BRASIL` ones:
    contracted expenses (1.1 GB), paid expenses (718 MB), revenues, revenues by original donor. A separate
    `CNPJ_campanha_2026.zip` lists campaign CNPJs, which we don't need: the expenses file has them.
  - One `SQ_DESPESA` is one document split into line items (different descriptions and amounts): **sum the rows**.
    The TSE writes one placeholder row (`SQ_DESPESA` -1, amount 0) for each candidate with no expenses (3,174 rows).
  - Each candidate has exactly one accounts report: `Final` for most, `Parcial` (81) or `Relatório Financeiro` (35)
    for those still filing. 2nd-round candidates file their final report under round 2.
  - Amounts: `1140,50` (decimal comma, no thousands separator), always two decimals. Dates: `dd/mm/yyyy`.
  - **Not pure Latin-1:** a few free-text descriptions hold bytes 0x80–0x9F (Mac-encoded text such as `loca‹o de ve’culo`).
    Our reader (Windows-1252, WHATWG rules) reads them; DuckDB's `latin-1` and strict `windows-1252` refuse the file
    (use `ignore_errors=true` there). None of those bytes are in a column we keep.
  - 26 payment ids appear 2–6 times with identical rows (36 extra rows, R$ 598k), also in the TSE CSV. Kept as published.

- Meta Ad Library Report (downloaded by hand 2026-11-20 from facebook.com/ads/library/report, "Todas as datas",
  file `data/raw/ads_report/FacebookAdLibraryReport_2026-11-17_BR_lifelong.zip`, 123 MB). The page offers only
  rolling windows (last day, 7, 30, 90 days, all dates), with no past dates to pick.
  - Inside: `_advertisers.csv` (401,160 rows: page id, page name, **disclaimer** = "paid for by", spend in BRL,
    number of ads), `_locations.csv` (spend per state), and `regions/<state>.csv` (spend per page and disclaimer
    in one state; 27 states + `Unknown`). UTF-8 with BOM, comma-separated. State names as in the API
    (`São Paulo (state)`, `Federal District`...).
  - Spend is whole reais, or `≤100` for small amounts (238,878 of 401,160 rows). The state files add up to the
    national figure (Flávio: R$ 16,848,579 vs 16,848,581).
  - **The disclaimer names the campaign the way the TSE does:** `ELEICAO 2026 <full name> <office>`, sometimes
    with the campaign CNPJ. 5,744 rows start with `ELEICAO 2026` (R$ 470M). Variants exist: `ELEICOES 2026`,
    `ELEICAO2026`, and `ELEICAО` with a **Cyrillic О** (15 rows).
  - A first DuckDB match of `ELEICAO 2026 <candidate_name> ` linked 5,485 rows; the rules in `ingest-ads`
    (step 9d) link 5,917. Since the disclaimer names the 2026 election, the all-dates window doesn't mix in
    2022 campaigns.
  - The state files round down to whole reais: they add up to 1–2 reais below the national figure.
  - One page and disclaimer (Wagner Higa) appears twice in `_advertisers.csv`, with different amounts. Kept as published.
  - **Against the TSE (paid boosting to Meta + dLocal + EBANX), per candidate:** correlation 0.998 over 4,999
    candidates; Meta's figure is ~87% of the declared one for every office (0.85–0.90), probably the taxes on
    Meta's invoices (to confirm). 4,351 candidates who declared Meta spending (R$ 163M of R$ 684M, median R$ 7,500)
    aren't matched yet; 2,139 of them appear somewhere in a disclaimer under another spelling.

## First tasks outside the code

- [x] Register a Meta developer app (`eleicoes-map`, 2026-11-20). Still to do: the Instagram business account
- [x] Confirm identity and location with Meta to use the Ad Library API (2026-11-20)
- [x] Our own Instagram professional account for Business Discovery (step 10), done 2026-11-24:
  - a Facebook Page `Eleicoes-map` with a new Instagram professional account (Creator, not a personal one) linked to it;
  - a **second Meta app**, `eleicoes-map-itgran`: the Instagram use case can't be added to `eleicoes-map` (Meta
    allows only use cases of compatible categories in one app). `eleicoes-map` stays for the Ad Library;
  - in that app: use case "API do Instagram", **setup "com login do Facebook"** (Business Discovery exists only
    there), plus "Gerenciar tudo na sua Página". The Explorer must be on `graph.facebook.com`, not `graph.instagram.com`;
  - token permissions: `instagram_basic`, `pages_show_list`, `pages_read_engagement`, `business_management`, and
    **`instagram_manage_insights`**: without it `business_discovery` answers "(#10) Application does not have
    permission" (Meta's reference lists it as required). Not `instagram_content_publishing`, though the app has it.
    Development mode, no app review: the first query (`lulaoficial`) worked on 2026-11-24 (21,055,367 followers,
    5,632 posts; per post: id, timestamp, media_type, like_count, comments_count);
  - `me/accounts?fields=name,instagram_business_account` returns our Instagram account id, `17841479914647518`. It is set in
    `.env` as `META_INSTAGRAM_ACCOUNT_ID` (git-ignored; `just` loads it; `.env.example` shows the line);
  - ⚠️ Meta marks the "login do Facebook" setup as **obsolete** (new features only go to "login unificado"). To check
    whether the unified login offers Business Discovery, before step 14 depends on it.
- [ ] Test Business Discovery on 50 handles; measure how far back posts page and the real hourly quota
- [ ] Query the Ad Library for one governor race to see the state-reach data
