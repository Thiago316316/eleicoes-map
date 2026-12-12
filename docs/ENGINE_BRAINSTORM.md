# Engine and site: brainstorm (stage 1 of 4)

Started 2026-12-09. No code in this phase. The order is:

1. **Brainstorm** (this file): ideas, each with pros and cons. Nothing here is decided.
2. **Mental model**: the few concepts everything else is built on (what a "candidate view" is, what "at time t"
   means, where each number comes from).
3. **Architecture decisions**: one choice per question, in `docs/ENGINE_MODEL.md` §5.
4. **New roadmap**: steps 12–13 of `docs/ROADMAP.md` rewritten from those decisions.

Decided already (kept here so the brainstorm doesn't reopen them):

- **Stemmer: go** (2026-12-09). `rust-stemmers` (Portuguese), under the vendoring rules. **Dropped 2026-12-11**
  (step 12c): it joined derived words; terms match their plural and feminine forms instead.
- **Parked, not needed before the engine:** the corruption labels in `config/themes.toml`, `config/events.toml`,
  the chart library, the 114 unlabeled terms. They are data or presentation; the engine reads them as input.

## 0. What the site should do (the author's description)

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ [office filter: president | governor | senator | federal dep. | state dep.]  │
│ ┌──────────────┐                                                             │
│ │ search  🔍   │                                                             │
│ ├──────────────┤                    MAP (center)                             │
│ │ candidate    │   with no candidate: the winners of the office in the       │
│ │ won/lost,    │   filter (deputies: the elected ones in each state)         │
│ │ votes, role, │   with a candidate: their votes                             │
│ │ party        │                                                             │
│ ├──────────────┤                                                             │
│ │ demography   │                                                             │
│ │ who voted,   │                                                             │
│ │ from where   │                                                             │
│ ├──────────────┤                                                             │
│ │ instagram /  │                                                             │
│ │ ads: spend,  │                                                             │
│ │ % per post   │                                                             │
│ └──────────────┘                                                             │
├──────────────────────────────────────────────────────────────────────────────┤
│ TIMELINE of the selected candidate, with a movable reference point:          │
│ ──────●───────────────── filters: spending, most paid, most viewed,          │
│ "at this date: the most watched video uploaded so far" most engaged...       │
│ [graph view: engagement of the terms]                                        │
└──────────────────────────────────────────────────────────────────────────────┘
```

The key requirement: the timeline is **dynamic**. The visitor moves the reference point and the filters, and the
answer changes ("the most watched video at that time, by upload"), using **deduced values** where the real
value at that time doesn't exist.

## 1. The sizes we're dealing with (measured 2026-12-09)

| Data | Size | Note |
|---|---|---|
| Candidates | 21,017 rows; 1,744 elected in round 1 (1,540 deputies) | the search index covers all |
| Votes | 6.7 million rows (candidate × municipality × zone × round) | ~5,570 municipalities per candidate at most |
| Instagram posts | 22,231 (round-2 samples; grows with step 14) | largest account 2,365 posts, median 975 |
| Posts with views | 12,576 (videos, reels) | a snapshot on the fetch day |
| Ads | ~360,000; per candidate: median 8, largest 17,360 | spend and impressions are ranges |
| Ad text rows | 789,802 | the heaviest table |
| Current site | 47 MB, of which 46 MB tiles (PMTiles, loaded by range) | results JSON: 128 KB |

What this says: **the whole dataset is too big to send to a visitor, but one candidate is small.** The largest
candidate is a few thousand posts and ~17,000 ads; the typical deputy is tens of posts and a handful of ads.
Per-candidate files of tens to hundreds of KB (compressed) cover almost everyone.

## 2. Where the engine runs

### A. Everything precomputed at build time (static files, plain JS on the page)

The engine runs on our machine; it writes one set of files per candidate (and per office for the map); the page
only draws them.

- **Pros:** fits every rule in the security file as it is (#12: no SQL at request time, deploy a folder). Cheapest
  hosting (any static host, a CDN). Fast. Nothing to attack on a server. The engine is plain Rust, tested like
  the ingest crates.
- **Cons:** every view must be computed in advance. A slider over 365 days × 6 filters × 2,000 candidates is fine
  if the slider only *selects* among precomputed items; it's not fine if each position needs a new calculation
  over everything. Any new question needs a rebuild.

### B. Server engine (an API answers each request)

- **Pros:** any question, any filter combination, computed on demand. The page stays thin. New questions without a
  rebuild.
- **Cons:** breaks #12.4 as written; needs #12.5 (a documented API: fixed endpoints, validated parameters,
  read-only database). A server to run, pay for, patch and keep up during traffic peaks (election days). Attack
  surface: every endpoint is input from strangers. Latency on the slider (a request per movement, or debouncing).
  The data is final after the election, so most of that power computes the same answers again and again.

### C. Engine in the browser (WASM)

The same Rust engine, compiled to WebAssembly. The page downloads the candidate's data file and the engine
computes the views locally, as the slider moves.

- **Pros:** dynamic without a server: the site stays static (#12 kept). One engine, the same code and tests
  offline and in the browser. Fast once loaded; no request per slider movement. Rust's safety in the browser.
- **Cons:** a new toolchain (`wasm32` target, `wasm-bindgen`), and "don't install binaries" means each tool
  needs your approval. The `.wasm` file costs download time (hundreds of KB to a few MB, depending on what it
  links: Parquet/Arrow readers are heavy). Phones: memory and CPU are limited. The Content-Security-Policy needs
  `'wasm-unsafe-eval'` (a change to rule #12.8, to document). Debugging across JS and WASM is harder.

### D. DuckDB-WASM in the browser

Ship the database engine to the page and query Parquet files there.

- **Pros:** SQL on the client: the most flexible; the queries we already write in `tools/sql/` could move as they
  are.
- **Cons:** third-party runtime code of several MB (vendored, but large and hard to review). SQL built in the
  page, from visitor actions: not a server risk, but a large surface to reason about. Heavy on phones. Puts the
  logic in SQL strings instead of tested Rust.

### E. Hybrid: precompute the heavy part, compute the light part in the page

The build-time engine does everything that needs the whole dataset or is expensive: stemming, themes and
bubbles per post and ad, linking ads to candidates, votes and census per municipality, deduced values per day.
It writes, per candidate, a compact table of **items** (posts and ads with date, format, themes, counts, deduced
series). The page then does only cheap work over one candidate's items: filter by date, rank, pick the top one,
sum a window. That cheap part is JS, or a small WASM module.

- **Pros:** dynamic slider and filters with a static site. The heavy, subjective rules (themes, links, deductions)
  stay in tested Rust, run once. The page's work is small (thousands of items, not millions), so plain JS may
  be enough, and WASM becomes an option rather than a requirement. A server can still be added later for one
  thing that needs it, without redoing the rest.
- **Cons:** two places where logic lives (build and page); the boundary must be drawn carefully, or the same
  rule ends up written twice. The item format becomes a contract between the engine and the page.

### F. Variations to keep in mind

- **E with WASM for the page part:** the page logic is the engine's own Rust (one codebase), compiled small
  because it only reads our compact format (no Parquet in the browser).
- **Lazy per-candidate files:** the page loads a candidate's file only when chosen; nothing is loaded upfront
  except the search index and the map's base data.
- **A server only for search** (if the index is too big for the page): the smallest possible API. Probably
  unnecessary: 21,017 names fit in a few hundred KB.

**First impression (not a decision):** E covers the requirement with the fewest new risks; whether the page part is
JS or WASM can be decided by measuring, once the item format exists. B is the only one that breaks a rule
we wrote down; D brings the most third-party code.

## 3. "At time t": deduced values

The Instagram numbers are a **snapshot** on the fetch day (after the election): views, likes, comments,
followers. Ads give ranges and delivery dates. The timeline asks what was true *at a date*. Options:

### 3.1 Views and engagement of posts at a date

1. **No deduction: only what existed by then.** At date *t*, rank the posts uploaded on or before *t* by their
   final count. "The most watched video *uploaded by then*."
   - Pros: no model, honest, simple.
   - Cons: old viral posts dominate every later date; the slider changes little once a big post exists.
2. **A window: the most watched among posts uploaded in the last N days** (7, 30).
   - Pros: no model; the answer changes as the slider moves; easy to explain.
   - Cons: N is a choice; still final counts, not counts at *t*.
3. **A growth curve: views(t) = final × f(age)**, with f rising fast and flattening (most views of a reel come in its
   first days).
   - Pros: answers "what was trending at that moment", the closest to the request.
   - Cons: f is an assumption. The same f for everyone ignores that some posts go viral late. Must be shown as
     an estimate.
4. **Calibrate the curve with our own snapshots:** fetch some accounts again every day for 2–3 weeks; the new
   posts' views at day 1, 2, 3... give the real shape of f for this kind of account.
   - Pros: the deduction rests on measured data, not a guess; can be per size of account.
   - Cons: costs Instagram quota (shared with step 14, ~70 calls/hour); post-election posts may behave
     differently from campaign posts.

### 3.2 Ads at a date

- **Spread evenly:** an ad's spend and impressions (lower and upper) spread over its delivery days.
  - Pros: simple; sums per day and per week make sense.
  - Cons: real delivery isn't even (front-loaded or budget-capped); ads still running have no stop date
    (use the fetch day).
- **Only active ads:** at date *t*, the ads delivering that day, ranked by their total range.
  - Pros: no spreading at all.
  - Cons: compares long ads with short ones.

### 3.3 Followers at a date

Not recoverable (`docs/CORRELATIONS.md` §2.3). Options: show only today's count, clearly dated; or deduce from
posts' engagement over time (weak). Probably: today's count, labeled.

### 3.4 What any deduction needs on the site

Every deduced number is labeled as estimated, with the rule one click away (like the theme lists). The real
snapshot value and its date are always shown next to it.

## 4. The map

| Idea | Pros | Cons |
|---|---|---|
| No candidate: color each **state** by the winning party (governor, senator) | clear, small | president needs municipalities to be interesting |
| No candidate: color each **municipality** by the most voted candidate of the office | rich, uses the tiles we have | for deputies the "most voted" is one of many winners |
| Deputies: per state, the **elected list** in a side panel, map colored by party share of elected | matches "the elected deputies in each state" | party share is a different unit than people |
| Candidate chosen: municipality choropleth of their **vote share** | the core view; data exists | deputies' votes are spread thin: most municipalities near 0% |
| Candidate chosen: add the **ad spend per state** layer | Q7 of CORRELATIONS | ranges; only states |

## 5. The cards

1. **Candidate card** (won/lost, votes, role, party): all in the TSE tables. Small; could even be part of the
   search index.
2. **Demography card** ("who voted, from where"):
   - per municipality: vote share against census and electorate profile (religion, urban, income, age);
   - **the ecological limit:** it says *places* where they did better, never *people* who voted for them. The card
     must say so (CORRELATIONS §1).
   - Options: top/bottom municipalities; a correlation per census variable; regions. Pros/cons: correlations
     need many municipalities (fine for president/governor/senator; deputies are concentrated, which is itself
     the story: "80% of the votes came from 3 municipalities").
3. **Instagram/ads card** (spend, % of spending by post):
   - **Spend per post is not in any source:** ads are tied to a Facebook page, not to an Instagram post.
     Options: match ad text to captions (approximate, CORRELATIONS §4); show spend per *theme* instead of per
     post; show "posts" and "ads" side by side without linking them.
   - Spend: Meta ranges plus the TSE's exact declared boosting (campaign finance). Both are useful: TSE is exact
     but has no detail, Meta has detail but ranges.

## 6. The search

| Idea | Pros | Cons |
|---|---|---|
| One index file of all 21,017 candidates (name, ballot name, office, state, party, id) | instant search, no server | a few hundred KB upfront (less compressed) |
| Index split by office or state | smaller first load | needs the filter first |
| Load the index only on the first keystroke | nothing upfront | a small delay once |

Accent and case folding like the engine's (`Flávio` = `flavio`).

## 7. The timeline and graph view

- **What one candidate's timeline file holds:** per post/ad: date, kind, format, themes, bubbles, final counts,
  spend range, deduced series (or what the page needs to compute it), short cut text (`textContent`, mentions
  removed: decided 2026-11-26), permalink for posts.
- **Size:** the largest candidates (thousands of posts, ~17,000 ads) are the risk. Options: ads grouped by
  identical text (campaigns run the same text many times); texts in a second file loaded on demand.
- **Graph view (engagement of terms):** per term or theme, per week: posts, engagement, spend. Precomputed per
  candidate (small) or computed in the page from the items (flexible).

## 8. Data format between engine and page

| Format | Pros | Cons |
|---|---|---|
| JSON | readable, no decoder, what the site uses now | biggest; parsing large files is slow on phones |
| Parquet | what we use everywhere | needs a heavy reader in the page |
| Our own compact columns (arrays of numbers + a string table), JSON or binary | small, fast, trivial to read in JS or WASM | a format to define and test |

Compression (gzip/brotli) is done by the host either way.

## 9. Hosting (only to see what each choice above requires)

- **Static host** (Cloudflare Pages, GitHub Pages, a bucket + CDN): fits A, C, D, E. Needs HTTP Range for PMTiles
  (checklist).
- **A server or VPS**: needed only for B (or the "search only" variant).

## 10. Questions for stage 2 (mental model)

1. Is the unit of everything the **candidate**, with the map as the only cross-candidate view?
2. What is an **item** on the timeline: a post, an ad, a group of identical ads, a day?
3. What does **"at time t"** mean for each number: final count, window, or estimate (§3)?
4. Which numbers are **exact, ranges, or estimates**, and how does each show on the page?
5. Where is the line between **build** and **page** (§2.E)?
