//! The API's answers as saved: only the fields we read, numbers still as text.
//!
//! # What this file holds, type by type
//!
//! 1. [`SavedAnswer`]: one saved answer, holding its ads.
//!    - [`SavedRequest`]: for a name search (step 11c), whose name was searched.
//! 2. [`RawAd`]: one ad, with the fields we asked for.
//!    - [`RawRange`]: a lower–upper range (spend, impressions, audience).
//!    - [`RawRegionShare`]: the share of impressions in one region.
//!    - [`RawDemographicShare`]: the share in one (age range, gender).

use serde::Deserialize;

/// One saved answer: what we asked and the ads.
#[derive(Debug, Deserialize)]
pub(super) struct SavedAnswer {
    #[serde(default)]
    pub(super) request: SavedRequest,
    pub(super) data: Vec<RawAd>,
}

/// The part of the saved request the tables read. Both are missing for a search by page.
#[derive(Debug, Default, Deserialize)]
pub(super) struct SavedRequest {
    pub(super) searched_candidate_id: Option<u64>,
    pub(super) search_terms: Option<String>,
}

/// One ad as the API sends it. Only the fields we asked for (see `ad_library_api::FIELDS`).
#[derive(Debug, Deserialize)]
pub(super) struct RawAd {
    /// The API calls it `id`.
    #[serde(rename = "id")]
    pub(super) ad_id: String,
    pub(super) page_id: String,
    pub(super) page_name: String,
    pub(super) bylines: Option<String>,
    pub(super) ad_creation_time: String,
    pub(super) ad_delivery_start_time: String,
    pub(super) ad_delivery_stop_time: Option<String>,
    pub(super) currency: Option<String>,
    pub(super) spend: Option<RawRange>,
    pub(super) impressions: Option<RawRange>,
    pub(super) estimated_audience_size: Option<RawRange>,
    #[serde(default)]
    pub(super) publisher_platforms: Vec<String>,
    #[serde(default)]
    pub(super) languages: Vec<String>,
    #[serde(default)]
    pub(super) delivery_by_region: Vec<RawRegionShare>,
    #[serde(default)]
    pub(super) demographic_distribution: Vec<RawDemographicShare>,
    /// The texts (step 11b); missing in answers fetched before.
    #[serde(default)]
    pub(super) ad_creative_bodies: Vec<String>,
    #[serde(default)]
    pub(super) ad_creative_link_titles: Vec<String>,
    #[serde(default)]
    pub(super) ad_creative_link_descriptions: Vec<String>,
    #[serde(default)]
    pub(super) ad_creative_link_captions: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawRange {
    pub(super) lower_bound: Option<String>,
    pub(super) upper_bound: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawRegionShare {
    pub(super) region: String,
    pub(super) percentage: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawDemographicShare {
    pub(super) age: String,
    pub(super) gender: String,
    pub(super) percentage: String,
}
