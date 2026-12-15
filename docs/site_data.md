# Site data: the contract between the engine and the page (step 12a)

Written 2026-12-10. The files the engine (`correlation-engine`, step 12) writes for the site, and that the page
(JS shell and WASM module, step 13) reads. Design: `docs/ENGINE_MODEL.md`.

**Who writes them:** the engine (`just engine`), in one run, for every candidate, into
`data/processed/engine/site/`; never by hand. `build-site` copies them into `data/site/` with the other site files
(only names on its list: `crates/build-site/src/engine_files.rs`) and writes `manifest.sha256`, the hash of every
file (step 13a). This document is the only
hand-written part: the engine follows it, and a test checks a generated file against the examples below.

## 1. Rules for every file

- **`version`:** every file starts with `"version": 1`. The page refuses a file whose version it doesn't know
  (it shows an error, never wrong numbers). A change that breaks the page raises the version, here and in both
  programs together.
- **Names:** keys in English, `snake_case`, whole words (like the tables). Values shown to visitors (names,
  labels, texts) are in Portuguese, as in the sources.
- **Dates:** a day is `"YYYY-MM-DD"`; a moment is UTC, `"YYYY-MM-DDTHH:MM:SSZ"`.
- **Money:** Meta's ranges in whole reais (`[lower, upper]`, as Meta gives them); the TSE's exact amounts in
  centavos (whole numbers, never floats).
- **Ids:** `candidate_id` (TSE) and `ibge_municipality_code` are numbers. **Meta ids (posts, ads) are strings:**
  they can pass 2^53, where JavaScript numbers lose digits.
- **Municipalities:** always by `ibge_municipality_code`, the code the map tiles use (`promoteId`).
- **Value kinds:** every number is **exact**, a **range** (`[lower, upper]`, never a midpoint), or **derived**
  (computed by the engine from exact values or ranges, rule in this file). **Estimates** (counts at a day) are
  never stored: the page computes them from the fetch-day counts and the curve (§6).
- **Missing:** a field that can be missing is `null`, never left out, so the shape is always the same. Each
  table below says which.
- **Privacy** (security #11, rule #12.7):
  - no CPF, voter id, e-mail, birth date, race or marital status (they never reach `data/processed`);
  - texts are already cut, with `@mentions`, e-mails, links and phone numbers removed (decided 2026-11-26 and
    14/12/2026, §8; `correlation-engine/src/site_texts.rs`);
  - the name or disclaimer of a page **not linked to a candidate** is never written;
  - links are built by the engine from validated parts only (`https://www.instagram.com/...` permalinks);
  - the page sets every text with `textContent`.

## 2. The files

| File | One per | Loaded |
|---|---|---|
| `search.json` | site | when the page opens |
| `maps/<office>_round_<n>.json` | office and round | when the office filter changes |
| `candidates/<candidate_id>.json` | candidate (20,989: the 28 round-2 rows repeat round-1 ids) | when a candidate is chosen |
| `themes.json` | site | with the first candidate (cards and graph view) |
| `settings.json` | site | when the page opens |
| `municipalities.json` | site | on the first CSV download that needs names ("Fontes e links") |

`municipalities.json` (added 14/12/2026, UI round 7) is written by `build-site` from the TSE's table of TSE and
IBGE codes: `{ "version": 1, "municipalities": { "3550308": ["São Paulo", "SP"] } }`, IBGE's spelling, places
abroad left out (5,571 municipalities, the map's).

All under `data/site/`. Offices (`<office>`): `president`, `governor`, `senator`, `federal_deputy`,
`state_deputy`, `district_deputy`.

## 3. `search.json`

Every candidate of 2026, for the search box and for names on the map.

```json
{
  "version": 1,
  "candidates": [
    {
      "candidate_id": 280002542548,
      "ballot_name": "LULA",
      "name": "LUIZ INÁCIO LULA DA SILVA",
      "office": "president",
      "state_abbreviation": "BR",
      "party_abbreviation": "PT",
      "result": "elected",
      "search_key": "lula luiz inacio lula da silva"
    }
  ]
}
```

| Field | Kind | Notes |
|---|---|---|
| `name` | exact | `social_name` when the candidate has one, else `candidate_name` |
| `state_abbreviation` | exact | the electoral unit: a state, `DF`, or `BR` |
| `result` | exact | the final result: `elected`, `not_elected`, or `null` (no result yet: Amapá's deputies) |
| `search_key` | derived | ballot name and name, lowercase, accents folded: the page folds the typed text the same way |
| `office` | exact | the `card.office` keys (§5), vices and substitutes included |

The fold is `tables::name_text::normalize`, then lowercase: accented letters and Cyrillic look-alikes become plain
Latin letters, and every run of other characters (spaces, `.`, `'`, `-`) one space (`D'ÁVILA` → `d avila`). The
page's folding of what is typed must do the same (step 13c). Candidates are by `candidate_id`, each once, from
their last round's row. Step 12f writes `data/processed/engine/site/search.json`; `build-site` copies it. Measured on
14/12/2026: 20,989 candidates, 5.4 MB (0.9 MB gzipped); `result` `null` for 1,340 (vices, substitutes and
Amapá's deputies).

## 4. `maps/<office>_round_<n>.json`

What the map shows with no candidate chosen. Names come from `search.json` by `candidate_id`.

```json
{
  "version": 1,
  "office": "federal_deputy",
  "round_number": 1,
  "states": {
    "SP": { "elected": [280001607830, 280001612345], "valid_votes": 24515022 }
  },
  "municipalities": {
    "3550308": { "most_voted": 280001607830, "most_voted_votes": 412003, "valid_votes": 6120450 }
  }
}
```

| Field | Kind | Notes |
|---|---|---|
| `states.<uf>.elected` | exact | the elected of that state (president: under `BR`), most voted first; empty when there are no results yet |
| `valid_votes` | exact | valid nominal votes for the office in that state or municipality |
| `municipalities.<code>.most_voted` | exact | the candidate with most valid votes there (ties: lower `candidate_id`) |

One file per office with votes of its own and per round that has candidates: 8 for 2026 (`president` and
`governor` rounds 1 and 2; `senator`, `federal_deputy`, `state_deputy`, `district_deputy` round 1). `elected` is the
round's result: empty in round 1 for a race decided in round 2. `states` holds the units with candidates (no `DF`
for `state_deputy`, only the 6 round-2 states for `governor_round_2`). Step 12e writes the files to
`data/processed/engine/site/maps/`; `build-site` copies them to `data/site/maps/`. Measured on 13/12/2026: 2.7 MB in all;
5,571 municipalities (with Boa Esperança do Norte, MT, 5101837, newer than the 2022 census).

## 5. `candidates/<candidate_id>.json`

Everything the cards and the timeline need for one candidate. A candidate without Instagram or ads still has a
file: `accounts`, `texts` and `items` are empty, `spending` is `null`.

Step 12d writes these files with whole texts into `data/processed/engine/candidates/`. Step 13a writes the site's
copy alongside, into `data/processed/engine/site/candidates/`: texts cut (§8 point 1), only the 500 most seen
mentions, and every mention counted per day in `mentions_by_day` (§8 point 6). `build-site` copies the site's copy
into `data/site/candidates/`. Measured on 11/12/2026, whole texts: 466 MB in all, Lula's 79 MB (143,819 mentions),
the next 3.8 MB.

```json
{
  "version": 1,
  "candidate_id": 280002542548,
  "timeline_start": "2026-01-01",
  "timeline_end": "2026-10-24",
  "card": {
    "ballot_name": "LULA",
    "office": "president",
    "state_abbreviation": "BR",
    "party_abbreviation": "PT",
    "result": "elected",
    "rounds": [
      { "round_number": 1, "votes": 58123456, "valid_votes_share": 0.481 },
      { "round_number": 2, "votes": 64056078, "valid_votes_share": 0.518 }
    ]
  },
  "votes_by_municipality": {
    "1": { "1100015": [4029, 14214] },
    "2": { "1100015": [4029, 14214] }
  },
  "demography": {
    "votes_by_major_region": { "Nordeste": 21000345 },
    "top_municipalities": [ { "ibge_municipality_code": 3550308, "municipality_name": "São Paulo",
                              "state_abbreviation": "SP", "votes": 3200450, "share": 0.52 } ],
    "census_relations": [
      { "variable": "evangelical_share", "correlation": -0.41, "municipalities": 5570 }
    ]
  },
  "spending": {
    "meta_reais": [12000000, 15500000],
    "meta_reais_by_state": { "SP": [2400000, 3100000] },
    "meta_reais_by_theme": { "workers": [3100000, 4000000] },
    "tse_boosting_cents": 2001234567,
    "meta_audience": { "female_25-34": [0.181, 0.187], "male_25-34": [0.172, 0.176] }
  },
  "accounts": [
    { "username": "lulaoficial", "followers_count": 13500000, "fetched_date": "2026-11-27", "visible": true }
  ],
  "texts": [ "Brasil do lado certo...", "Hoje em Recife..." ],
  "items": [
    {
      "kind": "post",
      "post_id": "18012345678901234",
      "account": 0,
      "uploaded_at": "2026-09-12T18:55:36Z",
      "format": "reel",
      "carousel_item_count": null,
      "fetched_date": "2026-11-27",
      "views": 1830000,
      "likes": 210000,
      "comments": 9100,
      "themes": ["workers"],
      "terms": [12, 40],
      "text": 1,
      "permalink": "https://www.instagram.com/reel/AbCdEf/"
    },
    {
      "kind": "ad",
      "ad_id": "1234567890123456",
      "delivery_start": "2026-09-01",
      "delivery_stop": "2026-09-10",
      "spend_reais": [1000, 1499],
      "impressions": [100000, 124999],
      "platforms": ["facebook", "instagram"],
      "link_method": "disclaimer",
      "themes": ["workers"],
      "terms": [12],
      "text": 0
    }
  ],
  "mentions_by_day": { "2026-09-01": 312, "2026-09-02": 280 }
}
```

### `card`

| Field | Kind | Notes |
|---|---|---|
| `rounds[].votes` | exact | valid nominal votes, summed over every zone |
| `rounds[].valid_votes_share` | derived | `votes` ÷ the office's valid votes in the candidate's state (`BR` for president), 4 decimals |
| `office` | exact | `president`, `vice_president`, `governor`, `vice_governor`, `senator`, `federal_deputy`, `state_deputy`, `district_deputy`, `first_senate_substitute`, `second_senate_substitute`, or `other` |
| `result` | exact | `elected`, `not_elected`, or `null` when the TSE gives no result (vices and substitutes: their votes are the head of the ticket's, so `rounds` is empty) |

### `votes_by_municipality`

Per round (`"1"`, `"2"`), per municipality: `[candidate's votes, valid votes for the office there]`, both exact;
the page computes the share. Municipalities with no votes for the candidate are left out (deputies: most of
them).

### `demography` (derived; the card says *places*, never *people*; `null` for vices and substitutes, and for candidates without any vote)

| Field | Kind | Notes |
|---|---|---|
| `votes_by_major_region` | exact | votes summed per IBGE major region (the last round with votes; votes abroad are left out) |
| `top_municipalities` | exact / derived | the 10 municipalities with most votes; `share` = votes ÷ valid votes there; `municipality_name` and `state_abbreviation` from the census (added 14/12/2026, step 13d: the page can't count on the map tiles for names), `null` for a municipality not in it |
| `census_relations` | derived | per variable (below): the correlation between the candidate's vote share and the variable, weighted by voters, over every municipality of the candidate's race (`municipalities`; a municipality without votes for them counts as 0%). Left out (empty list) when the race has fewer than **30 municipalities** (decided 2026-12-10: DF 1, RR 15, AP 16 and AC 22 are left out) |

Variables (decided 2026-12-10: all of them), per municipality: from the census (`census_municipalities`), the
shares of Catholic, evangelical, spiritist, Umbanda/Candomblé, other religions and no religion (of people 15 or
older), the urban share, the literacy rate, the mean and median household income per person; from the electorate
profile (`electorate_profile`), the shares of each age band, of women, and of each schooling level. **Weighted by
voters:** a municipality with 1 million voters counts more than one with 3,000, so small towns don't decide the
result.

The 25 keys of `variable`: `catholic_share`, `evangelical_share`, `spiritist_share`, `umbanda_candomble_share`,
`other_religions_share`, `no_religion_share`, `urban_share`, `literacy_rate`, `income_per_person_mean`,
`income_per_person_median`; `voters_aged_16_17_share`, `voters_aged_18_24_share`, `voters_aged_25_34_share`,
`voters_aged_35_44_share`, `voters_aged_45_59_share`, `voters_aged_60_or_more_share`, `women_share`,
`schooling_illiterate_share`, `schooling_reads_and_writes_share`, `schooling_elementary_incomplete_share`,
`schooling_elementary_complete_share`, `schooling_high_school_incomplete_share`,
`schooling_high_school_complete_share`, `schooling_college_incomplete_share`, `schooling_college_complete_share`.
`correlation` has 3 decimals.

### `spending` (`null` with no ads and no TSE boosting)

| Field | Kind | Notes |
|---|---|---|
| `meta_reais` | range | sum of the lower bounds, sum of the upper bounds, of the candidate's own ads (§5 items; every own ad, also outside the timeline); Meta's estimate in reais for other currencies |
| `meta_reais_by_state` | range, derived | each ad's range × its `impression_share` in the state, summed, rounded to whole reais; delivery to no known state is left out |
| `meta_reais_by_theme` | range, derived | the range of the ads having the theme, summed (an ad with two themes counts in both: the shares don't add up to the total) |
| `tse_boosting_cents` | exact | contracted "impulsionamento" expenses (category 20420000) declared to the TSE; `null` when none |
| `meta_audience` | range, derived | who saw the candidate's own ads, per `<gender>_<age band>` (Meta's `ad_demographics`): the share of the views, as `[lower, upper]`. Computed twice, weighting each ad's share by its lowest impressions, then by its highest (Meta's open top band, 1,000,000 or more, weighs its lower bound both times); the two results, smaller first (decided 2026-12-10). `null` with no ads. Mentions never count |

### `accounts`

The candidate's declared Instagram usernames that were fetched, by username. `followers_count` is a snapshot on
`fetched_date` (exact, that day only, the latest fetch); `null` when not visible. `shared` (added 11/12/2026):
another candidate declared the same account (a party's, 19 of them): its posts are left out of `items`, since
they are nobody's own.

### `texts`

Each distinct text once (decision 6, `docs/ENGINE_MODEL.md` §5); items point to it by position. Already cut,
`@mentions` removed.

### `items`

Posts, ads and mentions placed within `timeline_start` and `timeline_end`, sorted by date (`uploaded_at`, or
`delivery_start` for ads and mentions). More kinds may come later; the page ignores a `kind` it doesn't know.
Posts come from the account's latest fetch only.

**Post** (`kind: "post"`):

| Field | Kind | Notes |
|---|---|---|
| `account` | exact | position in `accounts` |
| `format` | exact | `reel`, `image`, `carousel` (from `media_type` and `media_product_type`) |
| `carousel_item_count` | exact | `null` unless a carousel |
| `views` | exact on `fetched_date` | `null` for images and carousels (Meta sends it only for some posts) |
| `likes` | exact on `fetched_date` | `null` when the account hides likes |
| `comments` | exact on `fetched_date` | |
| `themes` | derived | theme keys of `themes.json` found in the caption |
| `terms` | derived | positions of the matched terms in `themes.json` `terms` (the graph view) |
| `text` | | position in `texts`; `null` without a caption |
| `permalink` | exact | only `https://www.instagram.com/` links (checked by the ingest, step 11a) |

**Ad** (`kind: "ad"`): only the candidate's own ads (linked by their disclaimer or by the candidate's own
page; never ads of shared pages, never name-search mentions).

| Field | Kind | Notes |
|---|---|---|
| `delivery_stop` | exact | `null` while running; the page then uses the fetch day |
| `spend_reais`, `impressions` | range | as Meta gives them; for other currencies, Meta's estimate in reais, with `spend_estimated` `true` (added 11/12/2026); `impressions` is `[lower, null]` in Meta's open top band (1,000,000 or more: 6,467 ads; fixed 14/12/2026, those ads were left out of `spending` before); `null` when Meta gives none |
| `link_method` | exact | how the ad was tied to the candidate: the `meta/ads` values (`campaign_cnpj`, `candidate_name`, `candidate_name_ignoring_spaces`, `candidate_name_and_office`), or `own_page` (new, step 12b) |
| `themes`, `terms`, `text` | | as for posts (ad texts: each distinct body, title and description once, joined by a blank line) |

**Mention** (`kind: "mention"`, decided 2026-12-10): an ad found by searching the candidate's name (step 11c) that
isn't one of their own ads: for or against them, by anyone. Never counted in `spending`.

| Field | Kind | Notes |
|---|---|---|
| `ad_id`, `delivery_start`, `delivery_stop`, `spend_reais`, `impressions`, `platforms` | as for ads | |
| `search_terms` | exact | the name that found it (`LULA`) |
| `by_candidate_id` | exact | the candidate whose page ran it (a deputy's ad naming Lula), or `null`: the page isn't linked to a candidate, and **its name is never written** (security #11) |
| `name_in_text` | exact | `true` when the name is in the ad's text; `false` when Meta found it elsewhere (image, video: 42% of `LULA`'s) |
| `themes`, `terms`, `text` | | as for ads; `text` is `null` when the ad has none |

Dropped: hits where the name only appears inside another candidate's name (`CADU DE LULA` in `LULA`, step 12b).

**Only the most seen** (decided 14/12/2026): the site's copy keeps the 500 mentions with the most impressions
(upper bound, then lower bound; Meta's open top band first), then the most spend (upper bound), then by `ad_id`; the whole file keeps them all.

### `mentions_by_day` (added 14/12/2026, site copy only)

Day (`delivery_start`) → how many mentions started that day within the timeline, **all of them**, shown or not
(exact). The timeline draws the mentions from this, and the page says how many are listed out of the total.

## 6. `settings.json`

```json
{
  "version": 1,
  "growth_curve": { "alpha": 0.5, "tau_hours": 1.17 },
  "periods": {
    "before_campaign": ["2026-01-01", "2026-08-15"],
    "campaign_round_1": ["2026-08-16", "2026-10-03"],
    "between_rounds": ["2026-10-05", "2026-10-24"]
  },
  "elections": { "round_1": "2026-10-04", "round_2": "2026-10-25" },
  "data_dates": { "tse": "2026-12-01", "meta_ads": "2026-12-09", "instagram": "2026-12-09" }
}
```

The page computes a post's views, likes and comments at the end of a day *d* (`docs/ENGINE_MODEL.md` §4):

```
count(d) = count × F(age at the end of d) / F(age on fetched_date),   F(a) = 1 − (1 + a / tau_hours)^(−alpha)
```

`data_dates` is shown in the page footer ("data up to..."): `tse`, the day the TSE last changed the votes file
(its `Last-Modified`); `meta_ads`, the day the newest ad was created; `instagram`, the latest Instagram fetch.
`null` when unknown. Step 13c writes `data/processed/engine/site/settings.json` (`site_settings.rs`); the periods and
election days are constants of 2026.

## 7. `themes.json`

What the site shows behind every theme and bubble, from `config/themes.toml` (the lists are public: CORRELATIONS
§2.1).

```json
{
  "version": 1,
  "themes": { "workers": { "label": "Trabalhadores", "description": "..." } },
  "bubbles": { "leftist": { "label": "Esquerda", "description": "..." } },
  "terms": [
    { "term": "salário mínimo", "themes": ["workers"], "bubble": "populist" }
  ]
}
```

`terms` positions are what items' `terms` point to. `bubble` is `unlabeled` or `ambiguous` when not classified,
and `ignored` for the phrases of the `ignored` list (no themes; never in an item's `terms`). `description` is `null`
when the themes file has none. Step 13a writes `data/processed/engine/site/themes.json`.

## 8. Open points (decided while building the engine, then written here)

1. ~~Cut length~~: decided 14/12/2026, 280 characters (`…` included), cut at the last space that fits. Before the
   cut, e-mails, links (with a scheme, `www.`, or a bare domain of a common ending: `bit.ly/x`, `lula.com.br`),
   `@mentions` and Brazilian phone numbers are removed; year ranges (`2023-2026`), money and law numbers stay.
   A text with nothing left is `null`. Each distinct cut text once (two texts that only differed in a link become
   one).
2. ~~`census_relations`~~: decided 2026-12-10, all variables, weighted by voters, minimum 30 municipalities (§5).
3. ~~Ad audiences~~: decided 2026-12-10, `spending.meta_audience`, weighted by the lowest and highest impressions (§5).
4. ~~Mentions~~: decided 2026-12-10, an item kind of their own (§5).
5. ~~An Ad Library link per ad~~: decided 14/12/2026, yes: `https://www.facebook.com/ads/library/?id=<ad_id>`,
   built by the page from the numeric id only (no field in the file), opened in a new tab with a warning that it
   leaves the site (security #12.7). Shown for own ads in the timeline.
6. ~~The largest files~~: decided 14/12/2026, the 500 most seen mentions, and every mention counted per day
   (`mentions_by_day`, §5). Lula's whole file was 79 MB, nearly all of it 143,819 mentions.

## 9. The WASM module: query and answer (step 13c)

`crates/site-engine`, built by `just build-wasm` into `data/site/wasm/` (`site_engine_bg.wasm` and its glue
`site_engine.js`). The page makes two calls:

```js
import init, { CandidateTimeline } from "./wasm/site_engine.js";
await init();
const timeline = new CandidateTimeline(candidateFileText, settingsText); // throws on a version it doesn't know
const view = JSON.parse(timeline.day_view(JSON.stringify(query)));      // throws on a bad query
```

**Query:**

```json
{ "day": "2026-09-10", "ranking": "most_paid", "theme": "workers", "format": null, "limit": 20 }
```

| Field | Notes |
|---|---|
| `day` | `YYYY-MM-DD`; the numbers are at the end of that day (UTC, like every date here) |
| `ranking` | `most_viewed` (posts by estimated views; posts without views left out), `most_engaged` (posts by estimated likes plus comments), `most_paid` (own ads that started by the day, by spend: upper bound, then lower), `spending` (own ads delivering on the day, by spend) |
| `theme` | optional: only items with that theme key |
| `format` | optional: only posts of that format; ads have no format, so an ad ranking with a format is empty |
| `limit` | how many ranked items to return |

**Answer:**

```json
{
  "day": "2026-09-10",
  "sums": { "posts": 2, "own_ads": 2, "own_ads_running": 1, "mentions": 5, "spend_reais": [1100, 1698],
            "views": 957, "likes": 570, "comments": 57 },
  "ranking": [ { "item": 4, "views": null, "likes": null, "comments": null, "spend_reais": [1000, 1499] } ]
}
```

| Field | Kind | Notes |
|---|---|---|
| `sums` | exact / range / estimate | what exists by the end of the day, for the whole candidate (no filter): posts uploaded, own ads started and still delivering, mentions started (from `mentions_by_day`, so all of them), the own ads' spend ranges summed, the posts' estimated counts summed |
| `ranking[].item` | | the item's position in the file's `items` (the page reads the rest there) |
| `views`, `likes`, `comments` | estimate | the post's counts at the end of the day (§6 curve; never above the fetched count); `null` for ads, and when the file has none |
| `spend_reais` | range | the ad's whole range; ranges are never split per day |

Ties keep the file's order. Items of a `kind` the module doesn't know are skipped.
