# Correlations: what we want to show, and from what

Written 2026-11-25. The model and architecture of the **correlation engine** (roadmap step 12), the core of the
project. The ingest crates are the base: they only gather sources into `data/processed/`. Fetching the inputs is
roadmap step 11.

Nothing here is settled data. Every element below has a status:

- **have**: already in a table;
- **can fetch**: an API we already use gives it, but we don't ask for it yet;
- **can derive**: computed from something we have or can fetch;
- **by hand**: a list we write ourselves, with sources;
- **not possible**: no API or open dataset gives it (reason given). Kept here for the record.

"To test" means one call in the Graph API Explorer settles it.

## 1. The central idea

> The 2026 election was strongly shaped by social media, Instagram more than any other platform.

We don't try to *prove* that. We try to **show patterns and events** that make it visible, and say plainly what
each pattern can and can't mean. The questions, grouped:

1. **Words and themes.** Which themes each candidate pushes, how often, and when: religion, democracy, workers'
   rights, security, economy, corruption, family, agribusiness...
2. **Formats.** Video, reel, image, carousel: what each candidate uses, and what gets the most engagement.
3. **Bubbles.** Which accounts and pages move around a candidate: satellite accounts, accounts that pay for ads
   naming them, accounts tagged in posts. Example: a candidate on the right posts a lot about Jesus *and* does
   better where the population is more religious and more rural.
4. **Paid vs organic.** What the campaign paid to push (ads), to whom (age, gender, state), and how it compares
   with what it posted for free.
5. **Content × demography.** Which themes and formats the ads aimed at which age, gender and state, and how votes
   line up with the census profile of each place.
6. **Events.** Debates, the 1st round, scandals, endorsements: did posting, themes or spending change around them?
7. **Whatever else shows up.** The engine should make it cheap to look at a new pairing.

### What a correlation here can and can't say

- **Two candidates is not a statistic.** The round-2 sample is Lula vs Flávio. Comparing them is *description*.
  Real correlations need many units: 5,570 municipalities, 27 states, ~180 days, or many candidates (governors,
  senators, deputies: a later sample).
- **Votes are per place, followers are people.** "Religious followers" can't be measured (§2.4). What we *can*
  say is "this candidate did better in municipalities with a higher evangelical share". That is a fact about
  places, not about the people who follow him (the ecological fallacy). The site must say so next to the chart.
- **Snapshots.** Likes, comments and followers are counted on the day we fetched (2026-11-25), after the
  election, not on the day of the post. Followers *during* the campaign can't be recovered now.
- **Ranges.** Ad spend and impressions are ranges (`lower`–`upper`). Charts show the range, or say which bound.
- **Many comparisons.** Out of hundreds of pairings, some will look strong by chance. Patterns the site
  highlights must hold on more than one cut (per state *and* per week, for example).

## 2. Elements: the tokens the engine counts

An **element** is anything a post or ad can "have": a word, a theme, a format, a tagged account. The engine turns
every post and ad into a list of elements, then counts them per candidate, day, state, format... Every chart in
§3 is a count of elements cut one way or another.

### 2.1 Words and themes (from captions and ad texts)

| Element | How | Status |
|---|---|---|
| Caption text | Business Discovery field `caption` | can fetch (decision #11: may name private people) |
| Ad text | Ad Library fields `ad_creative_bodies`, `ad_creative_link_titles`, `..._descriptions` | can fetch |
| Words | Normalize like the disclaimers: lowercase, fold accents (`católico` = `catolico`), split on non-letters | can derive |
| Word forms | A word matches itself, its plural and its feminine (`evangélico`, `evangélicos`, `evangélica`). A stemmer (`rust-stemmers`) was tried and dropped (2026-12-11): it joined derived words (`trabalhador` with `trabalho`, `milei` with `mil`) | have (step 12c) |
| Themes | What a term is about: 22 curated word lists in `config/themes.toml` (religion, evangelical, democracy, workers, social programs, security...) | by hand |
| Bubbles | Which political public a term engages: `bolsonarist`, `leftist`, `populist`, or `unlabeled` (same file, below) | by hand |
| Multi-word terms | `direitos dos trabalhadores`, `salário mínimo`, `bolsa família`: matched as phrases, before single words | can derive |
| Hashtags | `#...` in captions | can derive (needs captions) |
| Mentions | `@...` in captions: tagged accounts | can derive (needs captions) |
| Emojis | 🙏 ✝️ 🇧🇷 as elements (🙏 is a religion signal) | can derive |
| Sentiment / tone | Needs a Portuguese model. Lexicon-based tone is unreliable. | not planned (could be revisited) |
| Words spoken in videos | Needs downloading videos and speech-to-text: heavy, and stores media | not planned |
| Text written on images | Needs OCR on downloaded images | not planned |

Theme lists are the most subjective part of the project. They live in one file. The site shows the list behind
every theme ("religion = these 40 words"), so anyone can check what was counted.

**Two axes: theme and bubble.** Every term has a theme (what it's about) and a bubble (whose public it engages).
The same theme splits across bubbles. In *democracy*, `voto impresso` and `anistia` are bolsonarist and `ditadura`
is leftist. In *social programs*, `bolsa família` is populist, `pé-de-meia` leftist, and `minha casa minha vida`
neither. The author's rule: a term belongs to the bubble whose public **engages** with it most ("returns"), not to
the side it seems to come from. The definitions are in the file's `[bubbles]` table.

- `populist`: against whatever looks bad to the people at the moment, from any side (`escala 6x1` ended there).
  It also takes the "I'm a common person" and "I solve problems, not politics" talk (local works, hospitals). An
  `apolitical` bubble was considered and dropped (2026-11-26): it isn't a real discourse, and it fits here.
- `unlabeled`: not classified yet. It isn't "neutral": nobody has judged it. Its share is reported, so the chart
  says how much of a candidate's text the labels cover.

What the engine computes with bubbles:

1. **Mix per candidate and week.** The share of posts (and of ads, and of ad spend) with terms of each bubble.
   "Flávio's posts: 40% bolsonarist terms, 12% populist", and how it moves toward the 2nd round. This is the
   headline the bubbles exist for: a candidate's *register*, separate from their topics. For example, a leftist
   candidate drifting populist in the last weeks.
2. **Testing the labels.** A bubble label is a hypothesis about engagement, so it can be checked: do posts with
   bubble *X* terms get more likes/comments than the account's median, on accounts of bubble *X*? Labels that fail
   the test are shown as such (or re-labeled), not hidden. With two candidates this is weak. It gets meaningful with
   the governor sample (roadmap 11g) and later all candidates.
3. **Theme × bubble.** The heatmap of which bubble each theme is spoken in, per candidate. It answers "both talk
   about corruption, but in whose vocabulary?".

On the site, a bubble is always shown as **the project's classification**, with its definition and term list one
click away. It is never presented as a fact about the candidate or about voters.

**Open (corruption):** in the author's draft, scandal names sit in the bubble they *belong to* (`mensalão`,
`petrolão` → leftist; `rachadinha` → bolsonarist). By the "returns" rule they would swap: `mensalão` engages the
bolsonarist public, who use it against the left. One rule for the whole file is needed. If both meanings are useful,
the file can give a term a second label, `about = "leftist"` (the side it targets), separate from its bubble.

### 2.2 Formats

| Element | How | Status |
|---|---|---|
| Video / image / carousel | `media_type` | have |
| Reel vs feed | `media_product_type` | have |
| Carousel size and mix (3 images, 1 video...) | `children{media_type}` | can fetch |
| Plays / views of a reel | `view_count`: works on other accounts' media (tested 2026-11-26), sent only for some posts (videos, reels) | can fetch (step 11a) |
| Video duration | Not a field in the Graph API; only by downloading the video | not possible (without storing media) |
| Text-only posts | Instagram has no text-only post. Threads does; the Threads API has profile lookup and keyword search with their own permissions | not possible on IG; Threads is a possible later source |
| Stories | Disappear after 24 h; only the owner can read them through the API | not possible |
| Lives | Not available for other accounts | not possible |
| Collaboration posts (two accounts co-author) | `collaborators`: refused by Business Discovery (tested 2026-11-26, error #100) | not possible |
| Ad format (image, video, carousel) | No field in the Ad Library API; `ad_snapshot_url` is excluded (it carries the token) | not possible |
| Ad platforms | `publisher_platforms` | have |

### 2.3 Engagement and time

| Element | How | Status |
|---|---|---|
| Likes, comments per post | `like_count`, `comments_count` (snapshot) | have (likes hidden on 13 posts) |
| Post date and hour | `timestamp` | have: posting hour and weekday are free elements |
| Engagement rate | likes+comments ÷ followers (today's followers: biased for growing accounts) | can derive, with a warning |
| Comment texts | Business Discovery doesn't list comments on other accounts' posts | not possible |
| Shares, saves, reach | Insights exist only for one's own account | not possible |
| Followers over time | Today's snapshot only. Daily fetches from now on would build a series, but the campaign is over | not possible for 2026 |
| Periods | Before the campaign (2026-01-01 .. 2026-08-15), campaign to the 1st round (.. 2026-10-04), between rounds (.. 2026-10-25), after (.. today). Every count can be cut by period: "how did the account change once the campaign started?" | can derive |
| Events | A dated list: debates, 1st round (2026-10-04), 2nd round (2026-10-25), major news, endorsements, court decisions. Each with a source link (`config/events.toml`) | by hand |

### 2.4 Bubbles: related accounts and pages

| Element | How | Status |
|---|---|---|
| Satellite accounts | Usernames the candidate declared to the TSE (`brasilcomlula`, `pode_espalhar`...) | have |
| Pages paying for ads that name the candidate | Report and API disclaimers; `page_shared_with_other_candidates` | have (6 pages); more by searching `search_terms` |
| Tagged / mentioned accounts | `@` in captions; the tagged accounts' own profiles (followers, category) through Business Discovery | can derive / can fetch |
| Who follows the candidate (the hip-hop pages example) | No API lists another account's followers, or the accounts it follows | not possible |
| Follower demographics (age, city, religion) | Insights, owner-only; religion is never measured anywhere | not possible |
| Account category (artist, church, news...) | `category`: "nonexisting field" on Business Discovery (tested 2026-11-26) | not possible |
| Facebook pages related to a page | No longer in the Graph API | not possible |
| Co-occurrence | Two elements (themes, hashtags, mentions) in the same post: edges of a graph | can derive |

**The bubble** we can draw from those is a graph. The nodes are the candidate, their satellite accounts, ad pages,
mentioned accounts and themes. The edges are "posted together", "paid for", "mentioned". It shows *whom the
campaign connects itself to*, not who listens to it. Who listens is visible only through votes per place (§2.5).

### 2.5 Demography: of ads, and of places

| Element | How | Status |
|---|---|---|
| Who saw each ad: age × gender | `ad_demographics` | have |
| Where each ad was seen: state share | `ad_delivery_by_region` | have |
| Where an organic post was seen | Owner-only insights | not possible |
| Votes per municipality and zone | `votes_by_municipality_zone` | have |
| Electorate profile per municipality/zone: age, gender, schooling, marital status | TSE "perfil do eleitorado" (open data, same host `cdn.tse.jus.br`) | can fetch |
| Religion per municipality: Catholic, evangelical, none... | IBGE Censo 2022 results on religion (published 2025). Municipality level to confirm | can fetch |
| Urban/rural, income, literacy, age pyramid per municipality | IBGE Censo 2022 (SIDRA tables) | can fetch |
| Region (North, Northeast...), capital vs interior | IBGE codes | can derive |

"Type of post × demography of post" works for **ads**: theme of the ad text × who saw it × where. For organic posts
there's no audience data, only the place-level link through votes.

## 3. The questions, as charts

Each question names its inputs and the chart. The engine computes each one per candidate (and per sample).

| # | Question | Inputs | Chart |
|---|---|---|---|
| Q1 | Which themes does each candidate post about, and what share of posts? | captions, themes | horizontal bars, candidates side by side |
| Q2 | How does each theme rise and fall over the campaign? | captions, themes, dates, events | lines per week, events as vertical marks |
| Q3 | Which formats do they use, and which get more engagement? | media type, product type, likes, comments | bars (share) + dot plot (median engagement per format) |
| Q4 | Do themes and formats go together (religious posts as reels?) | themes × formats | heatmap |
| Q5 | What do they pay to push vs post for free? | ad texts and themes vs caption themes | paired bars: themes in ads vs in posts |
| Q6 | Who were their ads aimed at? | ad demographics, ad themes | age × gender heatmap per theme |
| Q7 | Where did the ad money go, and did votes follow? | spend per state, votes per state | map + scatter (spend share vs vote share per state) |
| Q8 | Do votes line up with the profile of places (religion, rural, income)? | votes per municipality, census | scatter per municipality (5,570 points), colored by region |
| Q9 | Did anything change around events? | posts, ads, spend per day, events | timeline with before/after windows |
| Q10 | Who is in each candidate's bubble? | satellites, ad pages, mentions, co-occurrence | network graph |
| Q11 | Which elements appear most often for a candidate? | all elements | ranked bars (the "graph tab", §4) |
| Q12 | When do they post (hour, weekday) and does that matter? | timestamps, engagement | heatmap hour × weekday |
| Q13 | Is Instagram bigger than the rest? | Ad Library `publisher_platforms` (Facebook vs Instagram vs Threads); TSE spending by supplier (Meta vs Google...) | stacked bars |

Q13 is the only way to address "more Instagram than any other" with data we can get. Ads list the platforms
they ran on, and TSE spending names the supplier. Organic reach on other networks (TikTok, YouTube, X, Kwai) isn't
in any source we use: **not possible** now, recorded as a gap.

## 4. The user flow, and what it needs from the engine

```
1. Page opens      → map of Brazil, no data.
2. Pick candidate  → map fills (votes per municipality; ad spend per state as a layer)
                   → cards appear: the strongest patterns for that candidate (Q1, Q3, Q7, Q8 headlines).
3. Timeline box    → at the bottom: a slider over the year (2026-01-01 .. today), the campaign
                     (2026-08-16 .. 2026-10-25) shaded, events marked.
   (bottom)          Filters: most paid (ads), most comments, most likes, a format, a theme.
                     As the slider moves, a card shows the post (or ad) that best matches the filter
                     on that date, and changes as days pass.
4. Graph tab       → optional: the candidate's elements as charts (Q11 ranked bars, Q10 network, Q2 lines).
```

What each part needs, all **precomputed**, because the site is static (no SQL at request time, rule #12):

| Part | File the engine writes, per candidate | Notes |
|---|---|---|
| Map | votes and vote share per municipality and round; spend range and ad impression share per state | votes partly exist for step 8 |
| Cards | a short list of patterns, each with its numbers and one plain sentence | the sentence is a template filled with numbers, not free text |
| Timeline | per day: posts and ads with date, format, themes, likes, comments, spend range, caption/ad text | "most paid" ranks **ads** by spend. Organic posts have no spend: a boosted post shows up as an ad, and matching ad text to a caption can tie them (approximate) |
| Graph tab | element counts; co-occurrence edges; theme lines per week | |

**Showing a post:**

- **Caption text:** `textContent` only (rule #12).
- **Image:** not loaded from Meta's servers. That would be third-party content at runtime, and the URLs expire.
  The card shows the format, date, counts and text, plus a **link** that opens the post on Instagram (a
  permalink, not an embed). Thumbnails would mean storing media: a step 13 decision.
- **Privacy:** captions can name or show private people (risk #11). **Decided (2026-11-26):** the site shows
  captions and ad texts **cut, with `@mentions` removed**. The full text stays in `data/` (never deployed). The
  exact cut (length; what else to remove: phone numbers, e-mails, links) is set in step 13.

**Charts** (decided 2026-11-26): a full chart library (Apache ECharts or similar: bars, lines, heatmaps, network
graphs), vendored like the map libraries. Its weight on the visitor's side is **measured** (download size, time to
first chart, a mid-range phone). If the experience gets poor, the charts are **drawn at build time**: `build-site`
renders them to static SVG files, so the visitor only downloads pictures. That is like a server that renders and
caches the most requested charts, without a server: the site stays static (rule #12). A real server that renders
on request is the last option. It falls under rule #12.5 (an API: documented in the security file first).

## 5. The engine crate

**Crate `correlation-engine`** (binary). It reads only `data/processed/` (Parquet) and `config/` (theme and event
lists), and writes `data/processed/correlations/`. `build-site` turns those into the site JSON.

- **No network:** it doesn't depend on `files::download` or `files::api` and has no allowed host, so a bug can't
  leak anything. Writes go through `safe_fs`, like every crate.
- **Steps, each testable alone:** posts and ads → elements; elements → counts per cut; counts → charts data and
  cards. The theme lists are data, so changing a theme needs no code change.
- **DuckDB stays the lab:** `tools/sql/` keeps the quick checks while we look; the engine is what the site uses.

The fetches these inputs need are roadmap step 11; open decisions are listed there too.
