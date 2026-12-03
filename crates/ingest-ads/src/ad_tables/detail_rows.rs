//! The rows an ad adds besides its own: where it was seen, its texts, and who saw it.
//!
//! # What this file does, function by function
//!
//! 1. [`add_region_shares`]: where it was seen, by state.
//! 2. [`add_texts`]: its texts, by kind and position.
//!    - [`texts_by_kind`]: the four text lists of the ad.
//! 3. [`add_demographics`]: who saw it, by age and gender.

use std::mem;

use anyhow::Result;
use tables::meta::{AdDeliveryByRegion, AdDemographic, AdText, AdTextKind};

use super::AdRows;
use super::api_values::parse_share;
use super::raw_ad::{RawAd, RawDemographicShare, RawRegionShare};
use crate::report_files::REGION_STATES;

/// One row per region the ad reached. Regions with no state (`Unknown`, abroad) are kept
/// with no state, and counted for the summary.
pub(super) fn add_region_shares(rows: &mut AdRows, ad_id: u64, shares: Vec<RawRegionShare>) -> Result<()> {
    for share in shares {
        let state_abbreviation = REGION_STATES
            .iter()
            .find(|(name, _)| *name == share.region)
            .and_then(|(_, state)| *state);
        if state_abbreviation.is_none() {
            *rows
                .regions_without_state
                .entry(share.region.clone())
                .or_default() += 1;
        }
        rows.regions.push(AdDeliveryByRegion {
            ad_id,
            state_abbreviation: state_abbreviation.map(str::to_owned),
            impression_share: parse_share(&share.percentage)?,
            region_name: share.region,
        });
    }
    Ok(())
}

/// The ad's four text lists, taken out of it, with their kind.
pub(super) fn texts_by_kind(raw: &mut RawAd) -> [(AdTextKind, Vec<String>); 4] {
    [
        (AdTextKind::Body, mem::take(&mut raw.ad_creative_bodies)),
        (AdTextKind::LinkTitle, mem::take(&mut raw.ad_creative_link_titles)),
        (
            AdTextKind::LinkDescription,
            mem::take(&mut raw.ad_creative_link_descriptions),
        ),
        (
            AdTextKind::LinkCaption,
            mem::take(&mut raw.ad_creative_link_captions),
        ),
    ]
}

/// One row per text, numbered by its position in its list (one per version of the creative).
pub(super) fn add_texts(
    texts: &mut Vec<AdText>,
    ad_id: u64,
    by_kind: [(AdTextKind, Vec<String>); 4],
) -> Result<()> {
    for (text_kind, kind_texts) in by_kind {
        for (position, text) in kind_texts.into_iter().enumerate() {
            texts.push(AdText {
                ad_id,
                text_kind,
                position: u32::try_from(position)?,
                text,
            });
        }
    }
    Ok(())
}

/// One row per (age range, gender) the ad reached.
pub(super) fn add_demographics(
    demographics: &mut Vec<AdDemographic>,
    ad_id: u64,
    shares: Vec<RawDemographicShare>,
) -> Result<()> {
    for share in shares {
        demographics.push(AdDemographic {
            ad_id,
            impression_share: parse_share(&share.percentage)?,
            age_range: share.age,
            gender: share.gender,
        });
    }
    Ok(())
}
