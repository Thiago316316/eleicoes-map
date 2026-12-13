//! Reads what step 12c searches: each post's caption and format, and the texts of the ads that are a
//! candidate's own or a mention (step 12b).
//!
//! # What this file does, function by function
//!
//! 1. [`read_post_texts`]: every post of `instagram/posts`: its caption and format.
//!    - [`post_format`]: Instagram's media type and product type → `reel`, `carousel`, `image`, `video`.
//! 2. [`read_ad_texts`]: the texts of the chosen ads (the big `meta/ad_texts`, in batches). An ad
//!    without texts has no row.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use anyhow::Result;
use tables::engine::ItemKind;
use tables::instagram::InstagramPost;
use tables::meta::AdText;

/// One item's texts, and its format (posts only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemTexts {
    pub item_kind: ItemKind,
    pub item_id: u64,
    pub texts: Vec<String>,
    pub format: Option<&'static str>,
}

/// Every post, with its caption (none when the post has no caption) and format.
pub fn read_post_texts(root: &Path, year: u16) -> Result<Vec<ItemTexts>> {
    let mut posts = Vec::new();
    for batch in tables::read_batches::<InstagramPost>(root, year)? {
        posts.extend(batch?.into_iter().map(|post| ItemTexts {
            item_kind: ItemKind::Post,
            item_id: post.post_id,
            format: Some(post_format(&post.media_type, post.media_product_type.as_deref())),
            texts: post.caption.into_iter().collect(),
        }));
    }
    Ok(posts)
}

/// `REELS` → reel; `CAROUSEL_ALBUM` → carousel; `IMAGE` → image; any other video → video.
pub(crate) fn post_format(media_type: &str, media_product_type: Option<&str>) -> &'static str {
    match (media_type, media_product_type) {
        (_, Some("REELS")) => "reel",
        ("CAROUSEL_ALBUM", _) => "carousel",
        ("IMAGE", _) => "image",
        _ => "video",
    }
}

/// The texts of each ad of `chosen`, sorted by ad, in table order inside an ad.
pub fn read_ad_texts(root: &Path, year: u16, chosen: &HashSet<u64>) -> Result<Vec<ItemTexts>> {
    let mut texts_by_ad: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    for batch in tables::read_batches::<AdText>(root, year)? {
        for ad_text in batch?
            .into_iter()
            .filter(|ad_text| chosen.contains(&ad_text.ad_id))
        {
            texts_by_ad.entry(ad_text.ad_id).or_default().push(ad_text.text);
        }
    }
    Ok(texts_by_ad
        .into_iter()
        .map(|(ad_id, texts)| ItemTexts {
            item_kind: ItemKind::PoliticalAd,
            item_id: ad_id,
            texts,
            format: None,
        })
        .collect())
}
