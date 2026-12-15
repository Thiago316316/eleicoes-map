//! Step 13a: the site's copy of a candidate's file (`docs/site_data.md` §5). Its texts go through
//! [`site_texts::site_text`]. Only the [`MENTIONS_SHOWN`] most-seen mentions are kept, and every mention
//! is counted per day (decided 14/12/2026: Lula's whole file was 79 MB, 143,819 of its items mentions).
//!
//! # What this file does, function by function
//!
//! 1. [`site_copy`]: the copy of one file.
//!    1. [`mentions_by_day`]: every mention, counted per day of delivery start.
//!    2. [`most_seen_mentions`]: the positions of the mentions to show.
//!       - [`seen_rank`]: how a mention ranks: most impressions, then most spend, then ad id.
//!    3. [`site_items`]: the items kept, each pointing to its text in the new `texts`.
//!       - [`site_text_position`]: a text's position once cut, computed once per text.
//!         - [`Item::text_mut`]: the item's text position, to change it.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use super::CandidateFile;
use super::items::{CandidateItems, Item, MentionItem, TextList};
use crate::site_texts;

/// The mentions each candidate's site file keeps, the most seen (decided 14/12/2026).
pub const MENTIONS_SHOWN: usize = 500;

/// A candidate's file as the site gets it: the cut file, then the mentions per day.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SiteCandidateFile {
    #[serde(flatten)]
    pub file: CandidateFile,
    /// Day (`YYYY-MM-DD`) → mentions that started that day, every one of them, shown or not.
    pub mentions_by_day: BTreeMap<String, u64>,
}

/// How a mention ranks: by impressions (upper, then lower bound), by spend, then by ad id.
type SeenRank<'item> = (Reverse<[u64; 2]>, Reverse<u64>, &'item str);

impl Item {
    /// The position of the item's text, to change it.
    fn text_mut(&mut self) -> &mut Option<usize> {
        match self {
            Self::Post(post) => &mut post.text,
            Self::OwnAd(own_ad) => &mut own_ad.text,
            Self::Mention(mention) => &mut mention.text,
        }
    }
}

/// The site's copy of `file`: texts cut, the most seen mentions only, every mention counted per day.
pub fn site_copy(file: CandidateFile) -> SiteCandidateFile {
    let mentions_by_day = mentions_by_day(&file.items.items);
    let shown = most_seen_mentions(&file.items.items);
    let CandidateItems {
        accounts,
        texts,
        items,
    } = file.items;
    let (texts, items) = site_items(items, &texts, &shown);
    let items = CandidateItems {
        accounts,
        texts,
        items,
    };
    SiteCandidateFile {
        file: CandidateFile { items, ..file },
        mentions_by_day,
    }
}

/// Day → how many mentions started that day.
fn mentions_by_day(items: &[Item]) -> BTreeMap<String, u64> {
    let mut by_day: BTreeMap<String, u64> = BTreeMap::new();
    for item in items.iter().filter(|item| matches!(item, Item::Mention(_))) {
        *by_day.entry(item.date().to_owned()).or_default() += 1;
    }
    by_day
}

/// The positions in `items` of the [`MENTIONS_SHOWN`] mentions with the best [`seen_rank`].
fn most_seen_mentions(items: &[Item]) -> HashSet<usize> {
    let mut mentions: Vec<(SeenRank, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(position, item)| match item {
            Item::Mention(mention) => Some((seen_rank(mention), position)),
            Item::Post(_) | Item::OwnAd(_) => None,
        })
        .collect();
    mentions.sort_unstable();
    mentions
        .into_iter()
        .take(MENTIONS_SHOWN)
        .map(|(_, position)| position)
        .collect()
}

/// Most impressions first (Meta's open top band, 1,000,000 or more, above every closed range), then most
/// spend; ties by ad id. A missing range counts as zero.
fn seen_rank(mention: &MentionItem) -> SeenRank<'_> {
    let impressions = mention
        .impressions
        .map_or([0, 0], |(lower, upper)| [upper.unwrap_or(u64::MAX), lower]);
    let [_, spend_upper] = mention.spend_reais.unwrap_or_default();
    (Reverse(impressions), Reverse(spend_upper), &mention.ad_id)
}

/// The posts, the own ads and the `shown` mentions of `items`, in order, each pointing to its cut text
/// in the returned `texts` (each distinct cut text once).
fn site_items(items: Vec<Item>, texts: &[String], shown: &HashSet<usize>) -> (Vec<String>, Vec<Item>) {
    let mut site_texts = TextList::default();
    let mut positions_once_cut: HashMap<usize, Option<usize>> = HashMap::new();
    let mut kept = Vec::new();
    for (position, mut item) in items.into_iter().enumerate() {
        if matches!(item, Item::Mention(_)) && !shown.contains(&position) {
            continue;
        }
        let text = item.text_mut();
        *text = text
            .and_then(|whole| site_text_position(whole, texts, (&mut site_texts, &mut positions_once_cut)));
        kept.push(item);
    }
    (site_texts.texts, kept)
}

/// The position in `site_texts` of the text at `whole` in `texts`, once cut; none when nothing of it is
/// left. Each whole text is cut only once.
fn site_text_position(
    whole: usize,
    texts: &[String],
    (site_texts, positions_once_cut): (&mut TextList, &mut HashMap<usize, Option<usize>>),
) -> Option<usize> {
    *positions_once_cut.entry(whole).or_insert_with(|| {
        let text = texts.get(whole)?;
        site_texts::site_text(text).map(|cut| site_texts.position_of(&cut))
    })
}

#[cfg(test)]
mod tests;
