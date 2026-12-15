//! What the module reads (`docs/site_data.md` §5 and §6): the parts of a candidate's file and of
//! `settings.json` the numbers need. Fields it doesn't need are skipped, and an item `kind` it doesn't know
//! is kept as [`Item::Unknown`] (§5: "the page ignores a `kind` it doesn't know").
//!
//! # What this file does, function by function
//!
//! 1. [`Timeline::from_json`]: a candidate's file and the settings → a [`Timeline`]; a file of another
//!    version is refused.
//!    - [`check_version`]: the version this module knows, or an error.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::growth_curve::GrowthCurve;

/// The version of `docs/site_data.md` this module reads.
pub const SITE_DATA_VERSION: u32 = 1;

/// A post: when it was uploaded and its counts on the fetch day.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Post {
    pub uploaded_at: String,
    pub fetched_date: String,
    pub format: String,
    pub views: Option<u64>,
    pub likes: Option<u64>,
    pub comments: Option<u64>,
    pub themes: Vec<String>,
}

/// An own ad or a mention: its delivery and its ranges.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AdDelivery {
    pub delivery_start: String,
    pub delivery_stop: Option<String>,
    pub spend_reais: Option<[u64; 2]>,
    /// `[lower, null]` for Meta's open top band (1,000,000 or more).
    pub impressions: Option<(u64, Option<u64>)>,
    pub themes: Vec<String>,
}

/// An item of the timeline, by `kind`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Item {
    Post(Post),
    /// `ad` in the file (a two-letter name is refused by the lints).
    #[serde(rename = "ad")]
    OwnAd(AdDelivery),
    Mention(AdDelivery),
    /// A kind added after this module.
    #[serde(other)]
    Unknown,
}

/// The parts of a candidate's file read here.
#[derive(Debug, Deserialize)]
struct CandidateFileParts {
    version: u32,
    items: Vec<Item>,
    #[serde(default)]
    mentions_by_day: BTreeMap<String, u64>,
}

/// The parts of `settings.json` read here.
#[derive(Debug, Deserialize)]
struct SettingsParts {
    version: u32,
    growth_curve: GrowthCurve,
}

/// One candidate's items, their mentions per day, and the curve: what every day's numbers come from.
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    pub items: Vec<Item>,
    pub mentions_by_day: BTreeMap<String, u64>,
    pub curve: GrowthCurve,
}

impl Timeline {
    /// Reads a candidate's file and `settings.json`; refuses a version this module doesn't know.
    pub fn from_json(candidate_file: &str, settings: &str) -> Result<Self, String> {
        let file: CandidateFileParts =
            serde_json::from_str(candidate_file).map_err(|error| format!("candidate file: {error}"))?;
        let settings: SettingsParts =
            serde_json::from_str(settings).map_err(|error| format!("settings: {error}"))?;
        check_version("candidate file", file.version)?;
        check_version("settings", settings.version)?;
        Ok(Self {
            items: file.items,
            mentions_by_day: file.mentions_by_day,
            curve: settings.growth_curve,
        })
    }
}

/// `Ok` for [`SITE_DATA_VERSION`]; an error naming `what` for any other version.
fn check_version(what: &str, version: u32) -> Result<(), String> {
    if version == SITE_DATA_VERSION {
        Ok(())
    } else {
        Err(format!(
            "{what}: version {version}, but this page reads version {SITE_DATA_VERSION}"
        ))
    }
}
