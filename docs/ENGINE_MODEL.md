# Engine and site: mental model (stage 2 of 4)

Written 2026-12-09, from the answers to `docs/ENGINE_BRAINSTORM.md` §10. Chosen direction: **E, hybrid**
(brainstorm §2.E): heavy work once, on our machine; light, dynamic work in the visitor's browser, in a small
WASM module.

## 1. The whole picture

```
 OUR MACHINE (offline, run with `just`)                       STATIC HOST          VISITOR'S BROWSER
 ┌──────────┐   ┌──────────┐   ┌────────────┐   ┌──────────┐   ┌───────────┐   ┌──────────────────────────┐
 │ 0 FETCH  │──▶│ 1 INGEST │──▶│ 2 PROCESS  │──▶│ 3 WRITE  │──▶│ data/site │──▶│ 4 SHOW                   │
 │ TSE,IBGE,│   │ raw →    │   │ the engine │   │ the site │   │ files     │   │ JS shell: map, cards,    │
 │ Meta     │   │ Parquet  │   │ (Rust)     │   │ files    │   │ only, no  │   │ search box, timeline     │
 └──────────┘   └──────────┘   └────────────┘   └──────────┘   │ code runs │   │ WASM: the numbers at the │
   exists         exists          new              new         └───────────┘   │ chosen day, filtered,    │
                                    ▲                                          │ ranked, summed           │
                       config/ (themes, events)                                └──────────────────────────┘
```

Three parts, as you said (process, write, show), plus the two that already exist before them (fetch,
ingest). Two corrections to keep in mind:

- **"Server side" is our machine, not a web server.** Process and write run when we run `just`, before
  deploying. The host only hands out files; no code of ours runs there (security #12 stays as written).
- **WASM computes, JS draws.** A WASM module can't touch the page by itself: the map (MapLibre), the cards and
  the timeline are drawn by the page's JS, which asks the WASM module for numbers. So "show" is a thin JS shell
  plus the WASM module.

## 2. The concepts

| Concept | What it is | Answer it comes from |
|---|---|---|
| **Candidate** | The unit of everything. Every file, card and timeline is about one candidate. The map with no candidate chosen is the only view across candidates. | Q1 |
| **Item** | One thing on the timeline: a **post** or an **ad**. More kinds can be added to the selector later (a group of ads with the same text, a day...). | Q2 |
| **Day** | The timeline's step: one day, from 2026-01-01 to the last day of the campaign. | Q3 |
| **Value kinds** | Every number is **exact** (votes, post date, format, counts on the fetch day), a **range** (ad spend, impressions: shown as ranges, never guessed), or an **estimate** (only where the true value at a day doesn't exist: views, likes and comments at a day). | Q4 |
| **Candidate file** | What WRITE produces for one candidate, and all SHOW needs for it: the card data, the items, the votes per municipality. The **contract** between the engine and the page. | Q5 |
| **Map files** | Per office: the winners (and, for deputies, the elected per state). Plus the tiles we already have. | layout |
| **Search index** | All candidates' names, office, state, party, id: one small file. | layout |

## 3. What each part does

### 2 PROCESS (the engine, Rust, offline)

Reads `data/processed/` and `config/`. Never the network.

1. **Link:** each ad to its candidate (disclaimer, or the candidate's own page: brainstorm finding on pre-campaign
   ads); name-search ads as **mentions**, never as the candidate's own ads.
2. **Elements:** each post and ad → words (with plural and feminine forms), themes, bubbles, hashtags, mentions,
   emojis, format.
3. **Curves:** for each post with a view count, what the estimate needs (see §4).
4. **Per candidate:** the card numbers (votes, won/lost, demography against the census), the items, the votes
   per municipality.

### 3 WRITE

Turns the engine's results into the site's files, in the contract format: per-candidate files, map files, search
index. Text goes out cut, with `@mentions` removed (decided 2026-11-26). `build-site` keeps doing the rest (tiles,
HTML, hashes, the allowlist).

### 4 SHOW (the browser)

1. Load the search index and map files.
2. A candidate chosen → load **its** file only.
3. The slider moves to a day, or a filter changes → the WASM module computes over that candidate's items: which
   items exist by that day, their values at that day (exact, range, or estimate), the ranking for the filter
   (spending, most paid, most viewed, most engaged), the sums for the cards. JS draws the result.

## 4. The estimate: views, likes and comments at a day (growth curve)

The only estimates. We know a post's counts **on the fetch day** (a snapshot) and its upload time. For the end
of a day *d* between them, with ages in hours:

```
count(d) = count_on_fetch_day × F(age at the end of d) / F(age on the fetch day)
F(a) = 1 − (1 + a / τ)^(−α)        α = 0.5, τ = 1.17 hours
```

`F` is the share of a post's interactions reached at age *a*. Dividing by `F(age on the fetch day)` makes the
estimate equal the real count on the fetch day: the curve only shapes how the counts got there. Before the
upload there is nothing.

What the curve says: 27% of the 20-day count in the first hour, 50% by 3 h, 75% by 13 h, 83% by 24 h, 96% by
a week; after 20 days it still grows a few percent (a long tail). Our posts are weeks to months old on the
fetch day, so `F(age on the fetch day)` is 0.97–0.99.

**Where the numbers come from** (searched 2026-12-10):

- Thorgren, Mohammadinodooshan, Carlsson, *Temporal Dynamics of User Engagement on Instagram: A Comparative
  Analysis of Album, Photo, and Video Interactions*, WebSci 2024 (CrowdTangle, up to 75 snapshots per post over
  20 days): "75% of the likes being received during the first 13.1 hours after upload and 75% of the comments
  being received during the first 7.5 hours"; the interaction rate drops "by close to a factor of 100 over the
  first 24 hours"; photos, albums and videos follow a similar pattern.
  https://www.ida.liu.se/~nikca89/papers/websci24.pdf
- Crane, Sornette, *Robust dynamic classes revealed by measuring the response function of a social system*,
  PNAS 2008 (5 million YouTube videos): after a burst, views relax as a power law `1/t^p`, with p ≈ 1.4 for
  the endogenous class (and 0.6, 0.2 for others). https://arxiv.org/abs/0803.2189
- Szabo, Huberman, *Predicting the popularity of online content*, CACM 2010: later counts are strongly
  predicted by early counts on a log scale (the same post keeps its rank). https://arxiv.org/abs/0811.0405

`F` is a Lomax (Pareto II) curve: its rate falls as a power law with exponent α + 1 = 1.5, the shape Crane and
Sornette measured. α and τ were chosen so that the curve meets both Instagram facts above (75% at 13.1 h of the
20-day count, rate ÷100 over the first 24 h).

**Limits, said on the page:** the Instagram study measured likes and comments of large accounts, not views; we
use the same curve for views (a reel may have a longer tail). One curve for every post ignores posts that go
viral late. If we ever want better, calibrate with our own daily snapshots (brainstorm §3.1, option 4).

- **Process** stores per post: upload time, the counts on the fetch day, the fetch day.
- **Show** (WASM) computes `count(d)` for the chosen day. `α` and `τ` are written once in the site data, not in
  the code, so they can change without a rebuild of the module.
- On the page: labeled as estimated; the real count and its date next to it; the rule one click away.

## 5. Architecture decisions (stage 3, 2026-12-10)

| # | Question | Decision |
|---|---|---|
| 1 | Shape of the curve | From published measurements: the Lomax curve of §4 (α = 0.5, τ = 1.17 h). |
| 2 | Likes and comments at a day | Estimated with the same curve as views. |
| 3 | Last day of the timeline | Per candidate: the day before their last round (2026-10-03 if out in round 1; 2026-10-24 if in round 2). |
| 4 | Format between engine and page | JSON. |
| 5 | WASM toolchain | Allowed: the `wasm32-unknown-unknown` target, `wasm-bindgen`, and `'wasm-unsafe-eval'` in the CSP. Installed when coding starts; security #12.8 updated first. |
| 6 | Big candidates | Each distinct text stored once per candidate file; ads and posts point to it by number (see below). |
| 7 | "% of spending by post" | Spending per theme. |

**About 6 (what the question means).** The candidate file is downloaded when the visitor picks a candidate. For
most candidates it is small, but the largest one has 17,360 ads whose texts add up to 6.2 million characters:
a ~6 MB download on a phone, before compression. Campaigns run the same text many times: those 17,360 ads have
only **809 different texts** (196,000 characters). Stored once each, with every ad pointing to its text by
number, the file shrinks about 30 times, with nothing lost. The other option was a second file of texts loaded
only when a text is shown; with the texts stored once it shouldn't be needed.

## 6. Stage 4: done

Steps 12 (12a–12f) and 13 (13a–13f) of `docs/ROADMAP.md` were rewritten from these decisions (2026-12-10).
