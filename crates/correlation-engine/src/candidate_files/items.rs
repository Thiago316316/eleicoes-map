//! A candidate's `accounts`, `texts` and `items` (`docs/site_data.md` §5): their posts, their own ads
//! and the ads that mention them, up to the timeline's last day, sorted by date.
//!
//! # What this file does, function by function
//!
//! 1. [`candidate_items`]: the three lists of one candidate. Items outside the timeline are left out
//!    before their text is added, so `texts` holds only texts the items use.
//!    1. [`post_items`]: the posts of their accounts not shared with another candidate, from the
//!       account's latest fetch.
//!       - [`post_item`]: one post.
//!         - [`utc_moment`]: Meta's `+0000` time → `...Z`.
//!    2. [`own_ad_items`]: their own ads.
//!    3. [`mention_items`]: the ads that mention them.
//!    - [`started_within`]: an ad that started within the timeline.
//!      - [`within`]: a day within the timeline (also for posts).
//!    - [`TextList::position_of`]: a text's position in `texts`, added the first time.
//!    - [`themes_of`]: an item's themes and terms.
//!    - [`joined_ad_text`]: an ad's distinct texts, one paragraph each.
//!    4. [`Item::date`]: the day an item is placed on (upload or start of delivery), to sort.
//!    5. [`account`]: each account as the file shows it.
//!
//! The shapes of the accounts and of the three kinds of items are in [`item_kinds`].

use std::collections::HashMap;

use serde::Serialize;
use tables::engine::ItemKind;
use tables::instagram::InstagramPost;

mod item_kinds;
pub use item_kinds::{Account, AdItem, Item, MentionItem, PostItem};

use super::item_sources::{AccountFacts, AdFacts, ItemSources, ItemThemes};
use crate::item_texts::post_format;

impl Item {
    /// The day the item is placed on: its upload, or the start of its delivery.
    pub(super) fn date(&self) -> &str {
        let moment = match self {
            Self::Post(post) => &post.uploaded_at,
            Self::OwnAd(own_ad) => &own_ad.delivery_start,
            Self::Mention(mention) => &mention.delivery_start,
        };
        moment.get(..10).unwrap_or(moment)
    }
}

/// The candidate's three lists.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CandidateItems {
    pub accounts: Vec<Account>,
    pub texts: Vec<String>,
    pub items: Vec<Item>,
}

/// Each distinct text once; items point to it by position.
#[derive(Debug, Default)]
pub(super) struct TextList {
    pub(super) texts: Vec<String>,
    positions: HashMap<String, usize>,
}

impl TextList {
    /// The position of `text`, added at the end the first time.
    pub(super) fn position_of(&mut self, text: &str) -> usize {
        if let Some(position) = self.positions.get(text) {
            return *position;
        }
        self.texts.push(text.to_owned());
        self.positions.insert(text.to_owned(), self.texts.len() - 1);
        self.texts.len() - 1
    }
}

/// The first and last day of a timeline.
pub type Timeline<'days> = (&'days str, &'days str);

/// The accounts, texts and items of `candidate_id`, items placed within `timeline`, sorted by date
/// (posts, then ads, then mentions on the same day, each by id).
pub fn candidate_items(candidate_id: u64, timeline: Timeline, sources: &ItemSources) -> CandidateItems {
    let accounts_facts = sources
        .accounts_by_candidate
        .get(&candidate_id)
        .map_or(&[][..], Vec::as_slice);
    let mut texts = TextList::default();
    let mut items = post_items(accounts_facts, (sources, timeline), &mut texts);
    items.extend(own_ad_items(candidate_id, (sources, timeline), &mut texts));
    items.extend(mention_items(candidate_id, (sources, timeline), &mut texts));
    items.sort_by(|first, second| first.date().cmp(second.date()));
    let accounts = accounts_facts.iter().map(account).collect();
    CandidateItems {
        accounts,
        texts: texts.texts,
        items,
    }
}

/// The account as the file shows it.
fn account(facts: &AccountFacts) -> Account {
    Account {
        username: facts.username.clone(),
        followers_count: facts.followers_count,
        fetched_date: facts.fetched_date.clone(),
        visible: facts.visible,
        shared: facts.shared,
    }
}

/// The posts of each account that isn't shared, uploaded on or before `timeline_end`, by account then
/// post id.
fn post_items(
    accounts: &[AccountFacts],
    (sources, timeline): (&ItemSources, Timeline),
    texts: &mut TextList,
) -> Vec<Item> {
    let mut items = Vec::new();
    for (position, account) in accounts.iter().enumerate().filter(|(_, account)| !account.shared) {
        let all_posts = sources
            .posts_by_username
            .get(&account.username)
            .into_iter()
            .flatten();
        let mut posts: Vec<&InstagramPost> = all_posts
            .filter(|post| post.sample == account.sample && within(&post.published_date, timeline))
            .collect();
        posts.sort_by_key(|post| post.post_id);
        items.extend(
            posts
                .into_iter()
                .map(|post| Item::Post(post_item(post, (position, account), sources, texts))),
        );
    }
    items
}

/// One post, of the account at `position`.
fn post_item(
    post: &InstagramPost,
    (position, account): (usize, &AccountFacts),
    sources: &ItemSources,
    texts: &mut TextList,
) -> PostItem {
    let ItemThemes { themes, terms } = themes_of(sources, ItemKind::Post, post.post_id);
    PostItem {
        post_id: post.post_id.to_string(),
        account: position,
        uploaded_at: utc_moment(&post.published_at),
        format: post_format(&post.media_type, post.media_product_type.as_deref()),
        carousel_item_count: post.carousel_item_count,
        fetched_date: account.fetched_date.clone(),
        views: post.view_count,
        likes: post.like_count,
        comments: post.comments_count,
        themes,
        terms,
        text: post.caption.as_deref().map(|caption| texts.position_of(caption)),
        permalink: post.permalink.clone(),
    }
}

/// `2026-10-04T16:00:09+0000` → `2026-10-04T16:00:09Z`; any other form is kept.
fn utc_moment(published_at: &str) -> String {
    published_at
        .strip_suffix("+0000")
        .map_or_else(|| published_at.to_owned(), |moment| format!("{moment}Z"))
}

/// The candidate's own ads that have facts and started on or before `timeline_end`, by ad id.
fn own_ad_items(
    candidate_id: u64,
    (sources, timeline): (&ItemSources, Timeline),
    texts: &mut TextList,
) -> Vec<Item> {
    let own = sources.own_by_candidate.get(&candidate_id).into_iter().flatten();
    own.filter_map(|own_ad| {
        let facts = started_within(sources.ads.get(&own_ad.ad_id)?, timeline)?;
        let ItemThemes { themes, terms } = themes_of(sources, ItemKind::PoliticalAd, own_ad.ad_id);
        Some(Item::OwnAd(AdItem {
            ad_id: own_ad.ad_id.to_string(),
            delivery_start: facts.delivery_start.clone(),
            delivery_stop: facts.delivery_stop.clone(),
            spend_reais: facts.spend_reais,
            spend_estimated: facts.spend_estimated,
            impressions: facts.impressions,
            platforms: facts.platforms.clone(),
            link_method: own_ad.link_method,
            themes,
            terms,
            text: joined_ad_text(sources, own_ad.ad_id).map(|text| texts.position_of(&text)),
        }))
    })
    .collect()
}

/// The ads that mention the candidate, have facts and started on or before `timeline_end`, by ad id.
fn mention_items(
    candidate_id: u64,
    (sources, timeline): (&ItemSources, Timeline),
    texts: &mut TextList,
) -> Vec<Item> {
    let mentions = sources
        .mentions_by_candidate
        .get(&candidate_id)
        .into_iter()
        .flatten();
    mentions
        .filter_map(|mention| {
            let facts = started_within(sources.ads.get(&mention.ad_id)?, timeline)?;
            let ItemThemes { themes, terms } = themes_of(sources, ItemKind::PoliticalAd, mention.ad_id);
            Some(Item::Mention(MentionItem {
                ad_id: mention.ad_id.to_string(),
                delivery_start: facts.delivery_start.clone(),
                delivery_stop: facts.delivery_stop.clone(),
                spend_reais: facts.spend_reais,
                spend_estimated: facts.spend_estimated,
                impressions: facts.impressions,
                platforms: facts.platforms.clone(),
                search_terms: mention.search_terms.clone(),
                by_candidate_id: mention.by_candidate_id,
                name_in_text: mention.name_in_text,
                themes,
                terms,
                text: joined_ad_text(sources, mention.ad_id).map(|text| texts.position_of(&text)),
            }))
        })
        .collect()
}

/// The ad's facts when its delivery started within `timeline`.
fn started_within<'facts>(facts: &'facts AdFacts, timeline: Timeline) -> Option<&'facts AdFacts> {
    within(&facts.delivery_start, timeline).then_some(facts)
}

/// `day` (`YYYY-MM-DD`) is between the first and last day of `timeline`, both included.
fn within(day: &str, (first_day, last_day): Timeline) -> bool {
    (first_day..=last_day).contains(&day)
}

/// The item's themes and terms; empty when it has none.
fn themes_of(sources: &ItemSources, item_kind: ItemKind, item_id: u64) -> ItemThemes {
    sources
        .item_themes
        .get(&(item_kind, item_id))
        .cloned()
        .unwrap_or_default()
}

/// The ad's distinct texts joined by a blank line; none without texts.
fn joined_ad_text(sources: &ItemSources, ad_id: u64) -> Option<String> {
    let texts = sources.ad_texts.get(&ad_id).filter(|texts| !texts.is_empty())?;
    Some(texts.join("\n\n"))
}
