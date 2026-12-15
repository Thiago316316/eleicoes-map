//! What the timeline's items are made from, read once for every candidate: the Instagram accounts and
//! posts, the ads (own and mentions) with their texts, and each item's themes and terms.
//!
//! # What this file does, function by function
//!
//! 1. [`read_item_sources`]: every table below, by candidate or by item.
//!    1. [`read_accounts`]: each candidate's fetched accounts, and whether another candidate declared
//!       the same one.
//!       - [`latest_fetches`]: each username's latest fetch (its posts are that fetch's sample).
//!    2. [`read_posts`]: the posts, by username.
//!    3. [`read_ad_facts`]: dates, money and platforms of the own ads and mentions.
//!       - [`ad_facts`]: one ad's.
//!    4. [`read_ad_texts`]: their distinct texts, in table order.
//!    5. [`read_item_themes`]: each item's themes and term positions (`engine/item_elements`).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use anyhow::Result;
use tables::engine::{CandidateMention, CandidateOwnAd, ElementKind, ItemElement, ItemKind};
use tables::instagram::{InstagramAccount, InstagramAccountOutcome, InstagramPost};
use tables::meta::{AdText, PoliticalAd};
use tables::tse::InstagramUsername;

use crate::theme_lists::ThemeTerm;

/// A candidate's declared account that was fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountFacts {
    pub username: String,
    /// The sample of the latest fetch: the posts of that fetch only.
    pub sample: String,
    pub followers_count: Option<u64>,
    pub fetched_date: String,
    pub visible: bool,
    /// Declared by another candidate too (a party's account): its posts are nobody's.
    pub shared: bool,
}

/// Impressions as Meta gives them: the lower bound, and the upper bound; `None` for Meta's open top band
/// (1,000,000 or more: 6,467 ads on 14/12/2026). Written as `[lower, null]`.
pub type ImpressionRange = (u64, Option<u64>);

/// An ad's dates, money (ranges) and platforms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdFacts {
    pub delivery_start: String,
    pub delivery_stop: Option<String>,
    pub spend_reais: Option<[u64; 2]>,
    /// The spend is Meta's estimate in reais of another currency.
    pub spend_estimated: bool,
    pub impressions: Option<ImpressionRange>,
    pub platforms: Vec<String>,
}

/// An item's theme keys and the positions of its terms in the theme list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemThemes {
    pub themes: Vec<String>,
    pub terms: Vec<usize>,
}

/// Everything the items are made from.
#[derive(Debug, Default)]
pub struct ItemSources {
    pub accounts_by_candidate: HashMap<u64, Vec<AccountFacts>>,
    pub posts_by_username: HashMap<String, Vec<InstagramPost>>,
    pub ads: HashMap<u64, AdFacts>,
    pub ad_texts: HashMap<u64, Vec<String>>,
    pub item_themes: HashMap<(ItemKind, u64), ItemThemes>,
    pub own_by_candidate: HashMap<u64, Vec<CandidateOwnAd>>,
    pub mentions_by_candidate: HashMap<u64, Vec<CandidateMention>>,
}

/// Reads the tables of `year` for the `own` ads and the `mentions` (step 12b); `terms` is the theme
/// list (step 12c). A missing table stops the run.
pub fn read_item_sources(
    root: &Path,
    year: u16,
    (own, mentions): (&[CandidateOwnAd], &[CandidateMention]),
    terms: &[ThemeTerm],
) -> Result<ItemSources> {
    let wanted: HashSet<u64> = own
        .iter()
        .map(|own_ad| own_ad.ad_id)
        .chain(mentions.iter().map(|mention| mention.ad_id))
        .collect();
    let mut sources = ItemSources {
        accounts_by_candidate: read_accounts(root, year)?,
        posts_by_username: read_posts(root, year)?,
        ads: read_ad_facts(root, year, &wanted)?,
        ad_texts: read_ad_texts(root, year, &wanted)?,
        item_themes: read_item_themes(root, year, terms)?,
        ..ItemSources::default()
    };
    for own_ad in own {
        sources
            .own_by_candidate
            .entry(own_ad.candidate_id)
            .or_default()
            .push(own_ad.clone());
    }
    for mention in mentions {
        sources
            .mentions_by_candidate
            .entry(mention.candidate_id)
            .or_default()
            .push(mention.clone());
    }
    Ok(sources)
}

/// Candidate id → their declared usernames that were fetched, sorted by username.
fn read_accounts(root: &Path, year: u16) -> Result<HashMap<u64, Vec<AccountFacts>>> {
    let fetches = latest_fetches(tables::read_all(root, year)?);
    let declared: Vec<InstagramUsername> = tables::read_all(root, year)?;
    let mut candidates_by_username: HashMap<&str, BTreeSet<u64>> = HashMap::new();
    for row in &declared {
        candidates_by_username
            .entry(&row.username)
            .or_default()
            .insert(row.candidate_id);
    }
    let mut accounts: HashMap<u64, Vec<AccountFacts>> = HashMap::new();
    for row in &declared {
        let Some(fetch) = fetches.get(&row.username) else {
            continue;
        };
        let account = AccountFacts {
            username: row.username.clone(),
            sample: fetch.sample.clone(),
            followers_count: fetch.followers_count,
            fetched_date: fetch.fetched_date.clone(),
            visible: fetch.outcome == InstagramAccountOutcome::Fetched,
            shared: candidates_by_username[row.username.as_str()].len() > 1,
        };
        accounts.entry(row.candidate_id).or_default().push(account);
    }
    for list in accounts.values_mut() {
        list.sort_by(|first, second| first.username.cmp(&second.username));
        list.dedup_by(|first, second| first.username == second.username);
    }
    Ok(accounts)
}

/// Username → its latest fetch (an account asked by two samples has two rows).
fn latest_fetches(accounts: Vec<InstagramAccount>) -> HashMap<String, InstagramAccount> {
    let mut latest: HashMap<String, InstagramAccount> = HashMap::new();
    for account in accounts {
        let newer = latest
            .get(&account.username)
            .is_none_or(|known| account.fetched_date > known.fetched_date);
        if newer {
            latest.insert(account.username.clone(), account);
        }
    }
    latest
}

/// Username → its posts.
fn read_posts(root: &Path, year: u16) -> Result<HashMap<String, Vec<InstagramPost>>> {
    let mut posts: HashMap<String, Vec<InstagramPost>> = HashMap::new();
    for batch in tables::read_batches::<InstagramPost>(root, year)? {
        for post in batch? {
            posts.entry(post.username.clone()).or_default().push(post);
        }
    }
    Ok(posts)
}

/// Ad id → its facts, for the `wanted` ads.
fn read_ad_facts(root: &Path, year: u16, wanted: &HashSet<u64>) -> Result<HashMap<u64, AdFacts>> {
    let mut facts = HashMap::new();
    for batch in tables::read_batches::<PoliticalAd>(root, year)? {
        for political_ad in batch?
            .iter()
            .filter(|political_ad| wanted.contains(&political_ad.ad_id))
        {
            facts.insert(political_ad.ad_id, ad_facts(political_ad));
        }
    }
    Ok(facts)
}

/// The ad's dates, spend (Meta's reais estimate when in another currency), impressions, platforms.
fn ad_facts(political_ad: &PoliticalAd) -> AdFacts {
    let in_reais = political_ad.spend_lower_reais.zip(political_ad.spend_upper_reais);
    let estimated = political_ad
        .spend_lower_reais_estimated
        .zip(political_ad.spend_upper_reais_estimated);
    AdFacts {
        delivery_start: political_ad.delivery_start_date.clone(),
        delivery_stop: political_ad.delivery_stop_date.clone(),
        spend_reais: in_reais.or(estimated).map(|(lower, upper)| [lower, upper]),
        spend_estimated: in_reais.is_none() && estimated.is_some(),
        impressions: political_ad
            .impressions_lower
            .map(|lower| (lower, political_ad.impressions_upper)),
        platforms: political_ad
            .platforms
            .split(',')
            .filter(|platform| !platform.is_empty())
            .map(str::to_owned)
            .collect(),
    }
}

/// Ad id → its distinct texts, for the `wanted` ads.
fn read_ad_texts(root: &Path, year: u16, wanted: &HashSet<u64>) -> Result<HashMap<u64, Vec<String>>> {
    let mut texts: HashMap<u64, Vec<String>> = HashMap::new();
    for batch in tables::read_batches::<AdText>(root, year)? {
        for ad_text in batch?
            .into_iter()
            .filter(|ad_text| wanted.contains(&ad_text.ad_id))
        {
            let ad_texts = texts.entry(ad_text.ad_id).or_default();
            if !ad_texts.contains(&ad_text.text) {
                ad_texts.push(ad_text.text);
            }
        }
    }
    Ok(texts)
}

/// (item kind, id) → its themes and the positions of its terms in `terms`.
fn read_item_themes(
    root: &Path,
    year: u16,
    terms: &[ThemeTerm],
) -> Result<HashMap<(ItemKind, u64), ItemThemes>> {
    let positions: HashMap<&str, usize> = terms
        .iter()
        .enumerate()
        .map(|(position, term)| (term.term.as_str(), position))
        .collect();
    let mut item_themes: HashMap<(ItemKind, u64), ItemThemes> = HashMap::new();
    for batch in tables::read_batches::<ItemElement>(root, year)? {
        let rows = batch?
            .into_iter()
            .filter(|row| matches!(row.element_kind, ElementKind::Theme | ElementKind::Term));
        for row in rows {
            let found = item_themes.entry((row.item_kind, row.item_id)).or_default();
            match row.element_kind {
                ElementKind::Theme => found.themes.push(row.element),
                ElementKind::Term => found.terms.extend(positions.get(row.element.as_str())),
                _ => {}
            }
        }
    }
    Ok(item_themes)
}
