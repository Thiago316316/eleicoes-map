//! The numbers of one candidate at the end of one day (`docs/ENGINE_MODEL.md` §3, step 4 SHOW): which items
//! exist by then, the posts' estimated counts, the sums for the cards, and the items ranked by the chosen
//! filter. The page draws them; items are given by their position in the file's `items`.
//!
//! # What this file does, function by function
//!
//! 1. [`Timeline::day_view_json`]: a query as JSON → the day's view as JSON (what the page calls).
//! 2. [`Timeline::day_view`]: the day's view.
//!    1. [`Timeline::post_counts_at`]: a post's views, likes and comments at the day's end; none before
//!       its upload.
//!    2. [`Timeline::day_sums`]: what exists by the day, summed (the whole candidate, no filter).
//!       - [`started_by`], [`running_on`]: an ad's delivery against the day.
//!    3. [`Timeline::ranked_items`]: the items of the chosen ranking that pass the filters, best first.
//!       - [`Timeline::ranking_entry`]: one item's place in the ranking, if it has one.
//!         - [`Timeline::post_entry`]: a post's, by views or by likes and comments.
//!         - [`own_ad_key`]: an own ad's, by spend.
//!           - [`passes_filters`]: an item's themes and format against the query's.
//!
//! # The rankings
//!
//! - `most_viewed`: posts by estimated views (posts without views are left out);
//! - `most_engaged`: posts by estimated likes plus comments;
//! - `most_paid`: own ads that started by the day, by spend (upper bound, then lower);
//! - `spending`: own ads delivering on the day, by spend. Ranges are never split per day.

use serde::{Deserialize, Serialize};

use crate::candidate_data::{AdDelivery, Item, Post, Timeline};
use crate::growth_curve::{day_end_hours, moment_hours};

/// What the page asks.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DayQuery {
    /// `YYYY-MM-DD`.
    pub day: String,
    pub ranking: Ranking,
    /// Only items with this theme key, when given.
    #[serde(default)]
    pub theme: Option<String>,
    /// Only posts of this format (`reel`, `image`, `carousel`), when given; ads have none.
    #[serde(default)]
    pub format: Option<String>,
    /// How many ranked items to return.
    pub limit: usize,
}

/// How the items are ranked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ranking {
    Spending,
    MostPaid,
    MostViewed,
    MostEngaged,
}

/// A post's counts at a moment: estimated, or `None` when the file has none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct PostCounts {
    pub views: Option<u64>,
    pub likes: Option<u64>,
    pub comments: Option<u64>,
}

/// What exists by the end of the day, for the cards.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DaySums {
    pub posts: u64,
    pub own_ads: u64,
    pub own_ads_running: u64,
    /// Every mention that started by the day (`mentions_by_day`, not only the ones in the file).
    pub mentions: u64,
    /// The own ads that started by the day, their ranges summed.
    pub spend_reais: [u64; 2],
    /// The posts' estimated counts, summed.
    pub views: u64,
    pub likes: u64,
    pub comments: u64,
}

/// One ranked item: its position in the file's `items` and its numbers at the day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RankedItem {
    pub item: usize,
    #[serde(flatten)]
    pub counts: PostCounts,
    pub spend_reais: Option<[u64; 2]>,
}

/// The answer to a [`DayQuery`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DayView {
    pub day: String,
    pub sums: DaySums,
    pub ranking: Vec<RankedItem>,
}

/// An item's place in a ranking: bigger first, then by position.
type RankKey = (u64, u64);

impl Timeline {
    /// `query_json` (a [`DayQuery`]) → the [`DayView`] as JSON; an error the page shows otherwise.
    pub fn day_view_json(&self, query_json: &str) -> Result<String, String> {
        let query: DayQuery = serde_json::from_str(query_json).map_err(|error| format!("query: {error}"))?;
        let view = self.day_view(&query)?;
        serde_json::to_string(&view).map_err(|error| format!("answer: {error}"))
    }

    /// The sums and the ranking at the end of `query.day`.
    pub fn day_view(&self, query: &DayQuery) -> Result<DayView, String> {
        let day_end = day_end_hours(&query.day).ok_or_else(|| format!("{:?} is not a day", query.day))?;
        let day = query.day.as_str();
        Ok(DayView {
            day: query.day.clone(),
            sums: self.day_sums(day, day_end),
            ranking: self.ranked_items(query, day_end),
        })
    }

    /// `post`'s counts at `day_end` (hours since 1970), scaled by the curve from its fetch day; none
    /// before its upload or with an unreadable date.
    pub fn post_counts_at(&self, post: &Post, day_end: f64) -> Option<PostCounts> {
        let uploaded = moment_hours(&post.uploaded_at)?;
        let fetched = day_end_hours(&post.fetched_date)?;
        if uploaded >= day_end {
            return None;
        }
        let (age, age_on_fetch) = (day_end - uploaded, fetched - uploaded);
        let at_day = |count: Option<u64>| count.map(|count| self.curve.count_at(count, age, age_on_fetch));
        Some(PostCounts {
            views: at_day(post.views),
            likes: at_day(post.likes),
            comments: at_day(post.comments),
        })
    }

    /// Posts, own ads and mentions by `day`, the own ads' spend, the posts' counts.
    fn day_sums(&self, day: &str, day_end: f64) -> DaySums {
        let mut sums = DaySums::default();
        for item in &self.items {
            match item {
                Item::Post(post) => {
                    let Some(counts) = self.post_counts_at(post, day_end) else {
                        continue;
                    };
                    sums.posts += 1;
                    sums.views += counts.views.unwrap_or(0);
                    sums.likes += counts.likes.unwrap_or(0);
                    sums.comments += counts.comments.unwrap_or(0);
                }
                Item::OwnAd(own_ad) if started_by(own_ad, day) => {
                    let [lower, upper] = own_ad.spend_reais.unwrap_or_default();
                    sums.own_ads += 1;
                    sums.own_ads_running += u64::from(running_on(own_ad, day));
                    sums.spend_reais = [sums.spend_reais[0] + lower, sums.spend_reais[1] + upper];
                }
                Item::OwnAd(_) | Item::Mention(_) | Item::Unknown => {}
            }
        }
        sums.mentions = self
            .mentions_by_day
            .range(..=day.to_owned())
            .map(|(_, count)| count)
            .sum();
        sums
    }

    /// The items of `query.ranking` that pass its filters at `day_end`, best first (ties by position), at
    /// most `query.limit`.
    fn ranked_items(&self, query: &DayQuery, day_end: f64) -> Vec<RankedItem> {
        let mut entries: Vec<(RankKey, RankedItem)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(position, item)| self.ranking_entry((position, item), query, day_end))
            .collect();
        entries.sort_by(|(first_key, first), (second_key, second)| {
            second_key.cmp(first_key).then(first.item.cmp(&second.item))
        });
        entries
            .into_iter()
            .take(query.limit)
            .map(|(_, ranked)| ranked)
            .collect()
    }

    /// The key and numbers of the item at `position` in `query.ranking`; none when it isn't in it.
    fn ranking_entry(
        &self,
        (position, item): (usize, &Item),
        query: &DayQuery,
        day_end: f64,
    ) -> Option<(RankKey, RankedItem)> {
        let (key, counts, spend_reais) = match (query.ranking, item) {
            (Ranking::MostViewed | Ranking::MostEngaged, Item::Post(post)) => {
                let (key, counts) = self.post_entry(post, query, day_end)?;
                (key, counts, None)
            }
            (Ranking::MostPaid | Ranking::Spending, Item::OwnAd(own_ad)) => (
                own_ad_key(own_ad, query)?,
                PostCounts::default(),
                own_ad.spend_reais,
            ),
            _ => return None,
        };
        let ranked = RankedItem {
            item: position,
            counts,
            spend_reais,
        };
        Some((key, ranked))
    }

    /// A post's key (views, or likes plus comments) and counts at `day_end`; none when it doesn't pass the
    /// filters, isn't uploaded yet, or has no views for `most_viewed`.
    fn post_entry(&self, post: &Post, query: &DayQuery, day_end: f64) -> Option<(RankKey, PostCounts)> {
        if !passes_filters(&post.themes, Some(post.format.as_str()), query) {
            return None;
        }
        let counts = self.post_counts_at(post, day_end)?;
        let value = match query.ranking {
            Ranking::MostViewed => counts.views?,
            _ => counts.likes.unwrap_or(0) + counts.comments.unwrap_or(0),
        };
        Some(((value, 0), counts))
    }
}

/// An own ad's key (spend, upper then lower bound) in a ranking of ads; none when it isn't delivering
/// (`spending`) or hasn't started (`most_paid`) by the day, or doesn't pass the filters.
fn own_ad_key(own_ad: &AdDelivery, query: &DayQuery) -> Option<RankKey> {
    let in_ranking = if query.ranking == Ranking::Spending {
        running_on
    } else {
        started_by
    };
    if !in_ranking(own_ad, &query.day) || !passes_filters(&own_ad.themes, None, query) {
        return None;
    }
    let [lower, upper] = own_ad.spend_reais.unwrap_or_default();
    Some((upper, lower))
}

/// The ad's delivery started on or before `day`.
fn started_by(delivery: &AdDelivery, day: &str) -> bool {
    delivery
        .delivery_start
        .get(..10)
        .is_some_and(|start| start <= day)
}

/// The ad was delivering on `day`: started by then, and not stopped before (no stop: still running).
fn running_on(delivery: &AdDelivery, day: &str) -> bool {
    let not_stopped = delivery
        .delivery_stop
        .as_deref()
        .is_none_or(|stop| stop.get(..10).is_some_and(|stop_day| stop_day >= day));
    started_by(delivery, day) && not_stopped
}

/// The item has the query's theme (if any) and, when it has a format, the query's format (if any).
fn passes_filters(themes: &[String], format: Option<&str>, query: &DayQuery) -> bool {
    let theme_passes = query.theme.as_ref().is_none_or(|theme| themes.contains(theme));
    let format_passes = match (&query.format, format) {
        (Some(wanted), Some(format)) => wanted == format,
        (Some(_), None) => false,
        (None, _) => true,
    };
    theme_passes && format_passes
}

#[cfg(test)]
mod tests;
