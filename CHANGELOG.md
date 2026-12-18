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

- **11/12/2026** — Fetch everything (step 14).
  - Instagram `governor_2026_round_1` done on 11/12 (249 usernames: 177 fetched, 102,757 posts; 72 not visible).
  - Instagram `president_2026_round_1` done on 11/12 (42 usernames: 36 fetched, 15,030 posts) and ingested.
  - Ads `state_deputy_2026_round_1_elected_and_runners_up` done on 14/12 at 16:01 (64 requests, 3,998 answer
    pages; continued from request 21); ingested and `just engine` on 14/12: 720,883 ads in `meta/ads`; 669,268 own
    ads (`own_page` 207,022), 209,660 of them for 1,280 state deputy candidates; 159,818 mentions.
  - Checked on 15/12: two fetches stopped on 14/12, nothing running. Ads name search `president_2026_round_1`
    (started 14/12 at 17:46, stopped at 20:35): 1,372 answer pages, requests 1–4 done (SAMARA, ZEMA, RENAN SANTOS,
    HERTZ DIAS), request 5 (LULA) stopped at page 1,123; 9 names left. Instagram
    `district_deputy_2026_round_1_elected_and_runners_up` (stopped at 21:20): 23 of 30 usernames started (269
    answers, the last one `pastordanieldecastro`).
  - Checked on 17/12: nothing running since 15/12 at 22:00. Instagram
    `district_deputy_2026_round_1_elected_and_runners_up` done (30 usernames); Instagram
    `senator_2026_round_1_elected_and_runners_up` stopped after 11 usernames (the last `angelo.coronel`); ads name
    search `president_2026_round_1` still stopped in request 5 (LULA, 2,894 answer pages). Not started: ads name
    search `governor_2026_round_1` and `senator_2026_round_1_elected_and_runners_up`, Instagram
    `federal_deputy_` and `state_deputy_2026_round_1_elected_and_runners_up`.
  - Instagram still to fetch (declared usernames): `senator_` 145, `federal_deputy_`
    621, `state_deputy_` 1,145; `district_deputy_` 30 (23 started).
  - Ads: `president_2026_round_1`, `governor_2026_round_1`, `senator_2026_round_1_elected_and_runners_up` done (see
    Implementation); `district_deputy_2026_round_1_elected_and_runners_up` (8,174 ads, 4,875 linked) and
    `federal_deputy_2026_round_1_elected_and_runners_up` (11/12: 203,272 ads, 145,605 linked) done;
    the round-1 name searches: `president_` started (see above), `governor_` and `senator_` not started. `just engine` on 11/12: 493,164 own ads
    (`own_page` 141,400). Amapá's deputies still have no
    votes in `votes_by_municipality_zone` (TSE files of 01/12).
  Estimate: 1,967 candidates, 2,229 usernames, ~19,000 Instagram calls (~11 days); ~470,000 page ads (~7 h); name
  search ~500,000 ads (~8 h).
- **03/12/2026** — Instagram rate limit measured: about 70 calls/hour (bursts of 59–75 calls, then blocked for 60 min).
  All Instagram fetches share it.
- **26/11/2026** — Hand-written lists in `config/` (step 11f).
  - `config/themes.toml` version 2: 22 themes, 317 terms, 114 without a bubble label.
  - `config/events.toml` not started.

## Implementation

- **17/12/2026** — Notice that the fetches aren't finished: `web/index.html` `#collection-notice` under the top bar
  (Instagram of senators and federal and state deputies, and mentions, still missing; a 0 may be data not in yet;
  link to `sobre.html`); `web/style.css` `#collection-notice`; `web/sobre.html` "Quem aparece": mentions are
  searched only for president, governor and senator.
- **17/12/2026** — Candidates painted in their party's colour.
  - `web/party_colours.js` (new): the 30 parties' colours from English Wikipedia's `Module:Political_party`
    (read 17/12/2026); `distinctPartyColours` (lightness lifted into 0.62–0.80 OKLab, chroma capped at 0.15, a colour closer than ΔE 15
    to one shown with it swapped for the page palette's, own colours kept first), `partyColour`, `shareRamp`,
    `textColour`, `textOnColour`.
  - `web/map.js`: the office map's 3 parties in their colours, a `legend-note` when swapped; `showCandidateMap`
    takes the candidate's colour (`SHARE_RAMPS`, `PARTY_COLOURS` removed).
  - `web/compare.js`: `paintSides` / `unpaintSides` set `--first`, `--second`, `--*-text`, `--*-on`; the heading
    says when a colour was swapped (`compare-colour-note`). `web/main.js`: `candidateColours`.
  - `web/charts.js`, `web/chart_options.js`: the charts in the candidate's colour (`SINGLE_SERIES`,
    `CANDIDATE_COLOURS` removed). `web/cards.js`: `officeLine`, the party's swatch.
  - `web/explanations.js`: `office_map` and `map_share` texts; `web/style.css`: `.legend-note`, `.party-swatch`,
    `.compare-colour-note`, the pressed focus buttons' text; `site_files.rs`: `party_colours.js`; manifest count 34.
- **15/12/2026** — "Sobre os dados", the privacy and methodology page.
  - `web/sobre.html` (new, no script): sources, who appears, what is left out, how to read the numbers, visitors
    not tracked, legal basis (LGPD art. 7 §§ 3–4, art. 18), contact (placeholder `CONTATO_A_DEFINIR`).
  - `web/index.html`: `#about-link` in the top bar and a link in the footer; `web/style.css`: `.about-page`,
    `.about-text`, `.about-back`, `#about-link`, `#footer a`.
  - `crates/build-site/src/site_files.rs`: `sobre.html` in `PAGE_FILES`; manifest test count 33.
  - `justfile` `check-site`: warns while the contact is the placeholder.

- **15/12/2026** — Schema frozen (step 13f; step 13 done).
  - `justfile`: new recipe `check-site` (no `page_name`, `disclaimer`, `bylines`, `cpf`, `email`, `voter_id`,
    `birth_date`, `marital_status`, `declared_url`, `ad_snapshot_url`, `access_token` field and no `@mention` or
    e-mail in `data/site/`), run at the end of `build-site`.
  - Checked against the real files: all 22 Parquet tables' columns in `docs/columns.md`; all 112 site field
    names in `docs/site_data.md`.

- **15/12/2026** — "Ver gráficos": the graph view (step 13e).
  - `web/vendor/echarts.esm.min.mjs` (ECharts 6.1.0, Apache-2.0; licenses `echarts.LICENSE.txt`,
    `echarts.NOTICE.txt`, `echarts.LICENSE-d3.txt`), in `SHA256SUMS`, `web/vendor/README.md` and `VENDOR_FILES`.
  - `web/chart_data.js` (new): `postsOf`, `termLabel`, `themeLabel`, `termEngagement` (`postEngagement`,
    `median`), `themeShares`, `themesByWeek` (`weekStart`), `formatSummary`, `termNetwork` (`termCounts`,
    `pairCounts`).
  - `web/chart_options.js` (new): `baseOption`, `rankedBarsLayout`, `termBarsOption`, `themeSharesOption`,
    `themeLinesOption` (`themeLine`), `formatBarsOption`, `termNetworkOption`; `THEME_LINE_COLOURS` (5 colours,
    worst colour-blind pair ΔE 7.3, each line with its own marker).
  - `web/charts.js` (new): `openCharts` (`chartsHeading`, `chartBlocks`, `themeSharesBlock`, `chartBlock`,
    `numbersTable`), `drawCharts` (`listenForClose`, `loadECharts`, `releaseDrawn`).
  - `web/index.html`: `#charts-open` ("Ver gráficos") in `#candidate-actions`; `<dialog id="charts-dialog">`.
  - `web/main.js`: `openGraphView`. `web/explanations.js`: 5 texts (`chart_term_engagement`,
    `chart_theme_shares`, `chart_theme_weeks`, `chart_formats`, `chart_term_network`).
  - `crates/build-site/src/site_files.rs`: `charts.js`, `chart_data.js`, `chart_options.js` in `PAGE_FILES`;
    manifest test count 32.

- **14/12/2026** — "Fontes e links": the sources and CSV downloads (UI round 7).
  - `web/sources.js` (new): `#sources-open` at the top left opens `#sources-dialog` (`openSourcesPanel`): the
    download buttons (`downloadsSection`, `candidateDownloads`, `downloadButton`, `municipalityNames`) and the
    sources with their links (`SOURCES`, `sourcesSection`, `sourceBlock`: TSE, IBGE, Meta, the Instagram study).
  - `web/downloads.js` (new): `downloadCsv` (`;`, decimal comma, UTF-8 with BOM, formula cells escaped), `fileSlug`,
    and the tables `officeMapTable`, `candidateVotesTable`, `candidateItemsTable` (`itemRow`),
    `candidateSummaryTable` (`spendingRows`), `candidateListTable`, `themeTermsTable`.
  - `web/page_text.js`: `externalLink` moved here from `web/timeline.js` (with `isInstagramLink`, `isAdId`,
    `adLibraryLink`, `linkWarning`; a warning can be shared by several links).
  - `web/main.js`: `openSources` (the map of the candidate's office, else the filter's; the candidates on screen).
  - `crates/build-site/src/municipality_names.rs` (new): `write_municipality_names`, `municipality_names` →
    `municipalities.json` (5,571 municipalities); test `names_are_keyed_by_ibge_code_and_abroad_is_left_out`.
    `PAGE_FILES` gets `downloads.js` and `sources.js`; manifest test 28.
  - `docs/site_data.md` §2 and `docs/security_risc_to_evaluate.md` rule 12.7: the new file, links and downloads.

- **14/12/2026** — "Como foi calculado" explanations and highlighted labels (UI round 6).
  - `web/explanations.js` (new, in `PAGE_FILES`; manifest test 25): `EXPLANATIONS` (24 short texts, from
    `docs/site_data.md` and `docs/ENGINE_MODEL.md`), `explanationButton` (a "?" after a label), `openExplanation`,
    `explanationBox` (one shared `#explanation-box`, `role="dialog"`), `placeBox`, `closeExplanation` (Escape, a
    click elsewhere, a scroll, "Fechar"), `withExplanation`.
  - The "?" is on: the result badge (`badgeLine`), each round's votes, every section title (`heading` in
    `web/cards.js`), Meta spend and TSE boosting (`definitionRow` takes a key), every comparison row (`compareRow`
    takes `{ label, key }`), every timeline sum, the ranking select (`web/main.js`) and both map legends.
  - `web/style.css`: `--label` (pale gold): section titles, comparison labels, sum labels, legend subtitles and
    labels with a "?" in gold and bold; `.explain-button`, `#explanation-box`, `.badge-line`.

- **14/12/2026** — Two candidates side by side (UI round 5).
  - `web/compare.js` (new, in `PAGE_FILES`; manifest test 24): `showComparisonCards` with a heading card (both
    names, "Mapa e itens de" buttons) and three tabs (`COMPARE_TABS`): the summary rows (result, votes and share per
    round, Meta spend, TSE boosting, Instagram followers, posts, own ads, mentions; each value in its candidate's
    colour with a bar), and `sideBySide` columns for "De onde vieram os votos" and "Instagram e anúncios"; `SIDES`.
  - `web/cards.js`: `showTabs` (any tab set, with a preferred tab); `demographyParts` and `socialParts` return
    parts (were `demographyCard` and `socialCard`); `VOTES_TAB`, `SOCIAL_TAB` and `tabPanel` exported.
  - `web/index.html`: the strip `#card-tabs` holds `#card-tab-slot` and `#candidate-actions` (`#compare-start`,
    `#compare-exit`, `#clear-candidate`, labels on two lines); `#search-label`.
  - `web/main.js`: `chooseComparison` (the search box picks the second candidate, in orange; Escape cancels),
    `readCandidate`, `showChosenCandidate`, `showFocusedMap`, `startComparison`, `showComparison`,
    `leaveComparison`, `linkedCandidates` (link `#candidato=<id>&comparar=<id>`).
  - `web/timeline.js`: `showTimeline` takes `compared` and `focus` (two `CandidateTimeline`s, the days of both);
    `drawSums` shows both values; `comparisonKey`.
  - `web/map.js`: `SHARE_RAMPS` (blue, orange); `showCandidateMap` takes `side`.
  - `web/style.css`: `--first`/`--second` colours, the `compare-*` classes, `.strip-action`,
    `#search.choosing-comparison`.

- **14/12/2026** — The page (step 13d), replacing the step-8 page.
  - `web/index.html`: top bar (office filter `#office-filter`, round filter `#round-filter`), side column (search box,
    cards), map, timeline `#timeline`, footer with `settings.json` `data_dates`.
  - `web/main.js` (`start`, `showDataDates`, `buildOfficeFilter`, `showOffice`, `markChosen`, `showCandidate`,
    `candidateIdFromLink`, `showError`); the address keeps the candidate (`#candidato=<id>`).
  - `web/page_text.js` (`textElement`, `fetchSiteFile`, `fetchSiteText`, `checkVersion`, `ownValue`, number, range
    and day formats, `dayRange`); `web/labels.js` (Portuguese labels of offices, results, formats, rankings, the 25
    census variables, platforms; `audienceLabel`).
  - `web/search.js` (`createSearchBox`, `showMatches`, `matchingCandidates`, `compareMatches`, `resultButton`,
    `foldName`, `foldLetter`): `foldName` folds like `tables::name_text::normalize`.
  - `web/map.js` rewritten (`createMap`, `mapStyle`, `watchHover`, `showOfficeMap`, `partySlots`,
    `showOfficeLegend`, `officeDetails`, `showCandidateMap`, `shareScale`, `showCandidateLegend`,
    `candidateDetails`, `clearVotes`, `resizeMap`, `stateBounds`, `extendBounds`): office view by the party of the
    most voted (3 colours + "Outros"), candidate view by vote share.
  - `web/cards.js` (`showCards`, `candidateCard`, `demographyCard`, `barRow`, `relationSentence`, `socialCard`,
    `topRanges`, `accountLine`): candidate, demography and Instagram/ads cards.
  - `web/timeline.js` (`showTimeline`, `loadEngine`, `fillSelect`, `presentThemes`, `presentFormats`, `drawTrack`,
    `drawDay`, `drawSums`, `rankedEntry`, `postLines`, `adLines`, `hideTimeline`): the day slider, ranking, theme
    and format filters, the sums and the 10 first items from `CandidateTimeline::day_view`; `externalLink`: each
    post links to Instagram and each own ad to its Ad Library page (`https://www.facebook.com/ads/library/?id=`,
    digits only), in a new tab, with a warning under the link that it leaves the site
    (`docs/security_risc_to_evaluate.md` #12.7, `docs/site_data.md` §8 point 5 decided).
  - `just up`: `just engine`, `just build-site`, then `just serve` (offline, from the saved data).
  - `build-site` `PAGE_FILES` lists the 7 page files; the manifest test counts 22 files.
- **14/12/2026** — The WASM module (step 13c).
  - New crate `site-engine` (lib, `cdylib` + `rlib`): `Timeline::from_json` (`check_version`),
    `Timeline::day_view_json`, `Timeline::day_view`, `Timeline::post_counts_at`, `Timeline::day_sums`,
    `Timeline::ranked_items`, `Timeline::ranking_entry`, `Timeline::post_entry`, `own_ad_key`, `started_by`,
    `running_on`, `passes_filters`; `growth_curve` (`GrowthCurve::share_reached`, `GrowthCurve::count_at`,
    `day_end_hours`, `day_number`, `days_from_civil`, `moment_hours`); `bindings` (`CandidateTimeline::new`,
    `CandidateTimeline::day_view`, `wasm32` only). Rankings `most_viewed`, `most_engaged`, `most_paid`, `spending`.
  - `just build-wasm` → `target/site-engine/` (checks the `wasm-bindgen` CLI equals the pin `=0.2.130`);
    `build-site` depends on it and copies `wasm/site_engine_bg.wasm` and `wasm/site_engine.js`
    (`site_files::copy_wasm_module`) and `settings.json`.
  - `site_settings::write_site_settings` (`data_dates`, `tse_date`, `http_date_day`, `newest_ad_day`,
    `instagram_fetch_day`) → `data/processed/engine/site/settings.json`.
  - `docs/site_data.md` §9: the module's query and answer. First run on Lula's file: read in 80 ms, 2–9 ms a day.
- **14/12/2026** — Site files (step 13a).
  - `just engine` writes the site's copy of every candidate file into `data/processed/engine/site/candidates/`:
    `candidate_files::site_copy` (`site_copy`, `mentions_by_day`, `most_seen_mentions`, `seen_rank`, `site_items`,
    `site_text_position`, `Item::text_mut`); the 500 most seen mentions (`MENTIONS_SHOWN`), new field
    `mentions_by_day`. `candidate_files::write_both_copies` writes both copies.
  - `site_texts::site_text` (`without_private_parts`, `is_year_range`, `tidy_spaces`, `cut_text`): e-mails, links,
    `@mentions` and phone numbers removed, cut at 280 characters (`CUT_LENGTH`). New dependency `regex`.
  - `site_themes::write_site_themes` (`site_themes`, `site_term`) → `data/processed/engine/site/themes.json`.
  - `build-site` copies `data/processed/engine/site/` by name (`engine_files::copy_engine_files`,
    `copy_listed_folder`, `is_map_file_name`, `is_candidate_file_name`; any other name stops the build) and
    writes `data/site/manifest.sha256` (`manifest::write_manifest`, `site_file_paths`, `add_folder_files`).
  - First run: site candidate files 352 MB (whole: 466 MB); Lula's 9.8 MB (1.3 MB gzipped; 500 of 143,160
    mentions); 208,674 texts, none over 280 characters; 315 terms; `data/site/` 409 MB, 21,008 files.
- **14/12/2026** — Search index (step 12f): `just engine` also writes `data/processed/engine/search.json`
  (`docs/site_data.md` §3): `search_index::write_search_index` (`search_entry`, `shown_name`, `search_key`).
  First run: 20,989 candidates, 5.4 MB. `card::final_result` now shared (`pub(crate)`).
- **13/12/2026** — Map files (step 12e): `just engine` also writes `data/processed/engine/maps/<office>_round_<n>.json`
  (`docs/site_data.md` §4): `map_files::write_map_files` (`races`, `map_file`, `states`, `municipalities`,
  `more_voted`). First run: 8 files, 2.7 MB, 5,571 municipalities.
- **11/12/2026** — Candidate files (step 12d): `just engine` also writes one JSON per candidate to
  `data/processed/engine/candidates/<candidate_id>.json` (`docs/site_data.md` §5; whole texts), through
  `safe_fs::start_folder_replacement` and `replace_folder`.
  - `candidate_files::write_candidate_files`; `card` (`card`, `office_key`, `timeline_end`,
    `votes_by_municipality`), `vote_totals::read_vote_totals`, `municipality_profiles::read_municipality_profiles`
    (25 variables from `census_municipalities` and `electorate_profile`), `demography::demography`
    (`census_relations`: Pearson correlation weighted by voters, minimum 30 municipalities).
  - `spending::read_spending_totals` (`meta_reais`, `meta_reais_by_state`, `meta_reais_by_theme`,
    `tse_boosting_cents` from category 20420000, `meta_audience`).
  - `item_sources::read_item_sources` and `items::candidate_items` (`accounts`, `texts`, `items` of kinds `post`,
    `ad`, `mention`; shapes in `items::item_kinds`).
  - First run: 20,989 files, 466 MB (Lula's 79 MB); 488,839 own ads, 100,821 posts, 156,527 mentions; 9,707
    candidates with `spending`.
  - New dependency of `correlation-engine`: `serde_json`.
- **11/12/2026** — `config/themes.toml`: top-level `ignored` list (first entry `fe brasil`), read by
  `theme_lists::add_ignored_phrase`; `ElementFinder::item_elements` skips terms without themes.
- **11/12/2026** — Elements (step 12c): `just engine` also writes `engine/item_elements` (view `item_elements`;
  columns in `docs/columns.md`): theme terms, themes, hashtags, `@accounts`, emojis and post format of every post
  and of the ads in `candidate_own_ads` or `candidate_mentions`.
  - `theme_lists::read_theme_lists` (reads `config/themes.toml`; stops on two bubbles for one term, an unknown
    list, or a term with nothing to match), `elements::ElementFinder`, `elements::word_forms` (plural and
    feminine forms), `elements::text_marks` (hashtags, accounts, emojis), `elements::term_matcher` (phrases
    first), `item_texts::read_post_texts` and `read_ad_texts`.
  - New in `tables::engine`: `ItemElement`, `ItemKind`, `ElementKind`. New dependency `toml` 1.2.3.
  - First run: 661,806 items (124,988 posts, 536,818 ads with texts), 2,995,662 rows; 370,230 items with a
    theme term.
- **10/12/2026** — Links (step 12b): new crate `correlation-engine` and `just link-ads` → `engine/candidate_own_ads`
  and `engine/candidate_mentions` (views `candidate_own_ads`, `candidate_mentions`; columns in `docs/columns.md`).
  - `link_inputs::read_link_inputs`, `links::own_ads` (disclaimer link, else `own_page`), `links::mentions`
    (`name_sighting`: whole words, accents folded, dropped when only inside another ballot name).
  - New tables in `tables::engine`: `CandidateOwnAd`, `OwnAdLinkMethod`, `CandidateMention`.
  - Tried first in `tools/sql/q/links.sql` (`just check links`).
  - First run: 316,492 own ads (`own_page` 90,556; 1,248 on shared pages left to no one), 159,818 mentions
    (109,754 by another candidate). Dropped inside another name: `CADU DE LULA` 572, `LULA DA FONTE` 209,
    `CINTHIA DE ALLYSON` 102, `SAMANDA DE LULA` 56, `ALLYSON ELIAS` 49, `CARLOS LULA` 45, `DR CELIO LULA DO BEM`.
- **10/12/2026** — Site data contract (step 12a): new `docs/site_data.md`, version 1. Files `search.json`,
  `maps/<office>_round_<n>.json`, `candidates/<candidate_id>.json`, `settings.json`, `themes.json` under
  `data/site/`; rules for dates, money (reais ranges, TSE centavos), ids (Meta ids as strings), value kinds, privacy;
  5 open points (§8).
  - Same day: `census_relations` uses every census and electorate variable, weighted by voters, over every
    municipality of the race; mentions (name-search ads) are an item kind of their own (`kind: "mention"`,
    `by_candidate_id`, `name_in_text`); a race needs 30 municipalities for `census_relations` (DF, RR, AP and AC
    are left out); new `spending.meta_audience`, who saw the ads per gender and age band, as a range weighted by
    each ad's lowest and highest impressions.
- **10/12/2026** — Engine and site design, stages 1–4 of 4 (brainstorm → mental model → architecture decisions →
  new roadmap). No code.
  - Stage 1: new `docs/ENGINE_BRAINSTORM.md`. Stemmer `rust-stemmers`: go.
  - Stage 2: new `docs/ENGINE_MODEL.md`. Hybrid (process and write offline, show with a WASM module); unit: the
    candidate; items: posts and ads; one-day steps; estimates only for views at a day (growth curve).
  - Stage 3 (10/12/2026): decisions in `docs/ENGINE_MODEL.md` §5: growth curve from published measurements
    (Lomax, α = 0.5, τ = 1.17 h) for views, likes and comments; timeline ends per candidate; JSON; WASM toolchain
    allowed; spending per theme; each distinct text stored once per candidate file.
  - Stage 4 (10/12/2026): steps 12 (process: 12a–12f) and 13 (write and show: 13a–13f) rewritten in
    `docs/ROADMAP.md`.
- **09/12/2026** — Ads `senator_2026_round_1_elected_and_runners_up` fetched (step 14), finished 09/12 19:39:
  `data/raw/meta/ads/senator_2026_round_1_elected_and_runners_up/`, 1,852 answers, 91,872 ads (80,667 kept in
  `meta/ads` under this sample; the rest repeated or already in another sample); 54,843 linked to a candidate.
- **08/12/2026** — Ads `governor_2026_round_1` fetched (step 14), 07/12 21:30 – 08/12 19:39 with a stop at 23:00:
  `data/raw/meta/ads/governor_2026_round_1/`, 2,011 answers (10 requests), 99,889 ads from 99 pages; 66,210 linked
  to a candidate. Of the 33,679 not linked, 32,340 started before 2026-08-16 (disclaimer without the campaign).
  `governor_2026_round_2` ads now carry `sample` `governor_2026_round_1` (kept once).
- **06/12/2026** — Ads `president_2026_round_1` fetched (step 14): `data/raw/meta/ads/president_2026_round_1/`, 543
  answers, 27,012 ads; `just ingest-ads`: 27,011 ads in `meta/ads`, 23,961 linked to a candidate. Its pages include
  Lula's and Flávio Bolsonaro's, so the 19,740 `president_2026_round_2` ads now carry `sample`
  `president_2026_round_1` (kept once, first sample in name order).
- **04/12/2026** — Name search results checked (steps 11c, 11g; both marked done in `docs/ROADMAP.md`).
  - Accents and case ignored by Meta; exact phrase holds (0–3% with the words apart).
  - 69,963 `LULA` ads (42%) without the name in text, page name or disclaimer (governors 2–30%).
  - `CADU DE LULA`: 878 ads, all also in `LULA`, 517 with no other `LULA`. `ALLYSON`: 1,549 of 2,432 say
    `ALLYSON BEZERRA`, 159 with nothing about RN.
- **04/12/2026** — Ad Library name search, president, fetched (step 11c):
  `data/raw/meta/ads/president_2026_round_2_name_search/`, 3,446 answers: `LULA` 3,318 (165,835 ads),
  `FLAVIO BOLSONARO` 128 (6,317 ads). Table `meta/ad_name_search_results` rebuilt.
- **04/12/2026** — Test coverage gate: `just coverage`, part of `just ci` (in place of `just test`).
  - Measures which functions the tests run (`-C instrument-coverage`, `llvm-cov`); fails under 90%
    (`minimum_percent`). Now 360 of 360.
  - New `tools/coverage_exceptions.txt`: 24 functions not counted (online steps, token reading, tippecanoe,
    the six `main`).
  - Rules in `docs/code_style.md` section 5.
- **04/12/2026** — New tests, one or more for every function outside the exceptions list.
  - New test files: `crates/build-site/src/tests.rs`, `crates/files/src/download/tests.rs`,
    `crates/files/src/safe_fs/tests.rs`, `crates/ingest-ads/src/tests.rs`, `crates/ingest-census/src/tests.rs`,
    `crates/ingest-ibge/src/mesh/tests.rs`, `crates/ingest-ig/src/tests.rs`, `crates/ingest-tse/src/tests.rs`.
  - Whole runs in a temporary data folder: the site; the census table; the mesh from a 2-municipality
    shapefile; the 6 TSE datasets from small CSVs; the ads Report from a ZIP with every region; a Meta ads
    fetch and an Instagram fetch on answers given by the tests (rate limit, stop and continue, `--again`).
  - `tempfile` dev-dependency in `build-site`, `ingest-census`, `ingest-ibge`; `zip` in `ingest-ads`.

- **03/12/2026** — Cut samples for senator and deputies (step 14).
  - New `crates/tables/src/race_selection.rs`, shared by `ingest-ads` and `ingest-ig`: `CandidateSelection`
    (`Everyone`, `ElectedAndRunnersUp`), `race_candidates`, `valid_votes_by_candidate`, `elected_and_runners_up`,
    `runners_up`.
  - Rule: per race (`electoral_unit_abbreviation`), everyone elected plus the 2 most voted who weren't (round-1
    `valid_nominal_votes`); candidates without valid votes are never runners-up.
  - Samples `senator_2026_round_1_elected_and_runners_up` (108 candidates, with name search),
    `federal_deputy_2026_round_1_elected_and_runners_up` (557), `state_deputy_2026_round_1_elected_and_runners_up`
    (1,061), `district_deputy_2026_round_1_elected_and_runners_up` (26); new field `Sample::selection`, functions
    `elected_and_runners_up` in both `samples.rs`.
- **03/12/2026** — Finished samples are not fetched again by accident.
  - New `safe_fs::check_fetch_may_start` in `crates/files/src/safe_fs.rs`: refuses a finished folder with no
    `.part` to continue, before the token is read.
  - `--refresh` argument (`read_fetch_arguments` in both `main.rs`, struct `FetchArguments`); `justfile` variable
    `refresh` (`just refresh=true sample=... fetch-ads-sample`).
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

- **17/12/2026** — "Sobre os dados" without a contact for now: `web/sobre.html` section "Contato" says the channel
  will be published there (placeholder `CONTATO_A_DEFINIR` removed); `just check-site` no longer warns about it;
  `docs/security_risc_to_evaluate.md` updated (the deploy doesn't wait for a contact).
- **15/12/2026** — Docs for step 13f: `docs/columns.md` `instagram_usernames_<year>` as a table;
  `docs/security_risc_to_evaluate.md` risk 11 from open to handled (the site's rules, `just check-site`, the deploy
  checklist line); `docs/ROADMAP.md` 13f and step 13 ticked.
- **15/12/2026** — `web/explanations.js` `openExplanation`: the "?" box moves into the open window (modal
  `dialog`) when its button is in one, so it isn't hidden behind it.
- **14/12/2026** — Page UI/UX, round 4.
  - New `web/resizers.js` (`makeResizer`, `applySize`, `savedSize`, `forgetSize`): drag handles
    `#timeline-resizer` (the timeline's height, now `#timeline-area`) and `#side-resizer` (the card column's width);
    mouse, touch, arrow keys, double click or Home back to the default; a dragged size kept in `localStorage`
    (`docs/security_risc_to_evaluate.md` #12.7). `makeResizers` in `web/main.js`.
  - The card tabs moved out of the column into `#card-tabs`, a strip on its outer edge next to the map, the buttons
    stacked, each label written across on two fixed lines (`CARD_TABS` `lines`, `.card-tab-line`; `showCards` takes
    `{ cards, tabs }`; `chooseTab` by id; arrow keys up/down). `resizeMap` skips fitting while the map's box is
    still too small.
  - The card column is wider by default (30% of the window, 380–560px; was 350px); the timeline starts at 40% of
    the window's height.
  - `build-site` `PAGE_FILES` adds `resizers.js`; the manifest test counts 23 files.
- **14/12/2026** — Page UI/UX, round 3: the candidate card stays on top; "De onde vieram os votos" and "Instagram e
  anúncios" become two tabs under it, one shown at a time (`cardTabs`, `chooseTab`, `tabPanel`, `CARD_TABS` in
  `web/cards.js`; `role="tablist"`, arrow keys move between tabs; the chosen tab is kept for the next candidate).
- **14/12/2026** — Page UI/UX, round 2.
  - Every control in dark yellow (`--control` colours in `web/style.css`): buttons, pressed office and round buttons
    filled, the selects, the search box border, the day slider, "Ver mais", "Voltar ao mapa do cargo".
  - Highlighted: the day (`#timeline-day-label`, a yellow tag), the sum labels, the candidate's full name
    (`card-full-name`), office line (`card-office`), the result badge (`resultBadgeClass` in `web/cards.js`: green
    `badge-elected`, red `badge-not-elected`), and each post's counts (`count-values`, with "estimado neste dia" as
    `count-note` below, in `web/timeline.js`).
- **14/12/2026** — Page UI/UX, round 1 (step 13d stays open for UI work).
  - Timeline: the first 5 ranked items shown, the other 5 behind `#timeline-more` ("Ver mais (5)" / "Ver menos",
    `showMoreButton` in `web/timeline.js`; stays open while the day or filters change); larger text (sums 22px,
    items 14–15px, the day 17px), clearer contrast.
  - Dark theme in `web/style.css` (dark grey panels, light grey text, MapLibre controls restyled); `web/map.js` uses
    the dark steps of the palette (`PARTY_COLOURS`, `OTHER_PARTIES_COLOUR`, `NO_DATA_COLOUR`, `SHARE_RAMP` from
    dark to light, `MAP_BACKGROUND`).
  - `web/map.js`: the map fits again whenever its box changes size (`ResizeObserver`); `maxBounds` widened so a
    short, wide map shows all of Brazil.
- **14/12/2026** — Engine fixes found while building the page (step 13d); `just engine` must run again.
  - `item_texts::read_post_texts` reads each post once (`keep_the_row_with_a_caption`): posts fetched in round 1
    and round 2 had every term and theme twice in `engine/item_elements` (posts: 726,778 rows, 609,754 distinct).
  - Meta's open top band of impressions (1,000,000 or more, no upper bound; 6,467 ads): new type
    `item_sources::ImpressionRange`, written `[lower, null]`; `spending::own_ad_money` counts those ads (and ads
    without impressions) instead of leaving them out (Lula's `meta_reais`: [7,506,900, 10,822,434] →
    [14,433,900, 19,183,636]); `site_copy::seen_rank` ranks them above every closed range. `site-engine`
    `AdDelivery::impressions` reads the open band.
  - `demography::top_municipalities` adds `municipality_name` and `state_abbreviation` (`MunicipalityProfile`
    `municipality_name`).
  - `docs/site_data.md` §5: those fields; `spend_reais` and `impressions` can be `null`.
- **14/12/2026** — `just lint` also runs clippy for `wasm32-unknown-unknown`; `just lint-web` builds the module
  and checks its glue; `clippy.toml` `allow-invalid` on `std::os::unix::fs::symlink` (absent on `wasm32`);
  `tools/coverage_exceptions.txt` allows the WASM bindings. `build_site` takes the WASM folder.
- **14/12/2026** — Security before WASM (step 13b): `docs/security_risc_to_evaluate.md` rule #12.8 and the deploy
  checklist cover the WASM module; `web/index.html` CSP `script-src 'self' 'wasm-unsafe-eval'`; `tools/serve.mjs`
  serves `.wasm` as `application/wasm`.
- **14/12/2026** — `search.json` and `maps/` move to `data/processed/engine/site/`. `candidate_files::write_json`
  makes a missing folder. `site_files::hex_sha256` shared (`pub(crate)`). `docs/site_data.md` §8 points 1 and 6
  decided; `bubble` `ignored` in `themes.json`. `just build-site` needs `just engine` first.
- **13/12/2026** — `candidate_files::read_election_results` reads the candidates and votes once for steps 12d and
  12e; `write_candidate_files` takes them. `docs/site_data.md` §4: which map files exist, `elected` per round.
- **11/12/2026** — `docs/site_data.md`: 20,989 candidate files (not 21,017); `card.office` keys for vices and
  substitutes; `demography` `null` for them; the 25 `census_relations` variables; new fields `accounts[].shared`
  and `spend_estimated` (ads and mentions); items cut to the timeline; open point 6 (largest files).
- **11/12/2026** — `correlation-engine` tests split: `tests/row_builders.rs`, `candidate_files/tests/`
  (`demography_cases.rs`, `money_tables.rs`, `item_tables.rs`). `run_engine` reads the theme list once.
- **11/12/2026** — `just link-ads` renamed `just engine` (it runs steps 12b and 12c). Theme terms match their
  plural and feminine forms instead of a stemmer's roots: `rust-stemmers` tried and removed (it matched
  `trabalhador` in 231,210 text rows against 29,667 with the word). Header of `config/themes.toml`,
  `docs/CORRELATIONS.md` §2.1, `docs/ENGINE_BRAINSTORM.md`, `docs/ENGINE_MODEL.md` updated.
- **11/12/2026** — `serde` 1.0.229 (yanked) → 1.0.230.
- **10/12/2026** — `normalize` moved from `ingest-ads` (`disclaimer_text.rs`) to `tables::name_text`, shared with
  the engine; it now drops an accent written apart from its letter (U+0300–U+036F, `FLA\u{301}VIO` → `FLAVIO`)
  instead of splitting the word. 24 disclaimers in `ads` have such accents: `just ingest-ads` may link a few more.
- **07/12/2026** — Instagram rate limit: `MOST_RATE_LIMIT_WAITS` (8 × 15 min) now counts waits in a row; the
  count goes back to 0 after a page (`AccountFetch::ask_for_page` in
  `crates/ingest-ig/src/business_discovery/account_fetch.rs`). Before, it added up every wait of an account, so an
  account crossing two 60-minute blocks stopped the run. New tests `each_rate_limit_block_gets_all_its_waits`,
  `a_block_longer_than_every_wait_stops_the_run` in `crates/ingest-ig/src/tests.rs`.
- **07/12/2026** — `serde_json` 1.0.154 → 1.0.157 in `Cargo.lock` (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
- **04/12/2026** — `docs/ROADMAP.md` step 14: Meta error code 4 is an app-level limit with no legitimate way to
  raise it.
- **04/12/2026** — Programs split so tests can run them without the network.
  - `build-site`: `main` → `build_site(root, web_folder)`. `ingest-census`: `main` → `ingest_census(root)`.
  - `ingest-tse`: `fetch_every_csv` (online, returns `TseCsvs`) then `ingest_every_dataset`; each `ingest_*`
    takes its CSV path; new `check_a_csv_per_state`.
  - `ingest-ads`: `ad_library_api::fetch_sample` reads the token and calls `fetch_sample_with(.., ask, waits)`
    (`AskApi`, `Waits`); new `page_searches_of_sample`, `name_searches_of_sample` in `main.rs`. `FIELDS` and
    `print_answer_line` moved to `ad_library_api/ads_archive_answer.rs`.
  - `ingest-ig`: `business_discovery::fetch_account` takes a `DiscoveryAsker` (account id, `AskApi`, `Waits`)
    instead of `Credentials`; new `Credentials::ask_meta`, `Credentials::asker`; `main.rs` `fetch_sample`
    → `fetch_sample_with`. Tests of `main.rs` moved to `crates/ingest-ig/src/tests.rs`.
  - `files::download::save_body`: `check_announced_length`, `check_received_length`, `check_is_zip` now
    `pub(super)` (tested). `ingest-census` `MOST_ROUNDING_GAP` now `pub(super)`.
- **03/12/2026** — Samples `senator_`, `federal_deputy_`, `state_deputy_`, `district_deputy_2026_round_1` (every
  candidate) removed, replaced by the `_elected_and_runners_up` ones. `race_candidates` (ingest-ads) and
  `race_candidate_ids` (ingest-ig) now call `tables::race_selection::race_candidates`.
- **03/12/2026** — Tests of `crates/ingest-ads/src/main.rs` moved to `crates/ingest-ads/src/tests.rs` (file over
  300 lines).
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
