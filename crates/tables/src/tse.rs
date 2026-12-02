//! Tables built from TSE files by `ingest-tse`, under `data/processed/tse/`.
//!
//! # What this file holds, type by type
//!
//! 1. One module per TSE table, re-exported here: [`Candidate`], [`VotesByMunicipalityZone`],
//!    [`MunicipalityCodes`], [`DeclaredSocialLink`] and [`InstagramUsername`],
//!    [`CampaignExpense`] and [`CampaignExpensePayment`], [`ElectorateProfile`].
//! 2. [`TseCsvColumns`]: the TSE CSV column each field is read from.
//! 3. The [`Table`] name of each of them (`tse/<name>`).
//! 4. [`null_text`], [`null_id`], [`null_code`]: the TSE's "no value" markers → `None`.

mod campaign_finance;
mod candidates;
mod electorate_profile;
mod municipality_codes;
mod null_markers;
mod social_links;
mod votes;

pub use campaign_finance::{CampaignExpense, CampaignExpensePayment};
pub use candidates::Candidate;
pub use electorate_profile::ElectorateProfile;
pub use municipality_codes::MunicipalityCodes;
pub use null_markers::{null_code, null_id, null_text};
pub use social_links::{DeclaredSocialLink, InstagramUsername, UsernameSource};
pub use votes::VotesByMunicipalityZone;

use crate::Table;

/// A struct read from a TSE CSV file. The CSV headers are the TSE's short
/// names (`SQ_CANDIDATO`); our fields have descriptive ones (`candidate_id`).
/// `COLUMNS` pairs them: (TSE header, field name). `ingest-tse` renames the
/// headers with it before reading, so it is also the record of where each
/// field comes from (see the `leiame.pdf` inside each TSE ZIP).
///
/// A CSV column not listed here is not read. That is how personal data
/// (CPF, e-mail...) is left out of `Candidate`.
pub trait TseCsvColumns {
    const COLUMNS: &'static [(&'static str, &'static str)];
}

impl Table for Candidate {
    const NAME: &'static str = "tse/candidates";
}
impl Table for MunicipalityCodes {
    const NAME: &'static str = "tse/municipality_codes";
}
impl Table for VotesByMunicipalityZone {
    const NAME: &'static str = "tse/votes_by_municipality_zone";
}
impl Table for DeclaredSocialLink {
    const NAME: &'static str = "tse/declared_social_links";
}
impl Table for InstagramUsername {
    const NAME: &'static str = "tse/instagram_usernames";
}
impl Table for CampaignExpense {
    const NAME: &'static str = "tse/campaign_expenses";
}
impl Table for ElectorateProfile {
    const NAME: &'static str = "tse/electorate_profile";
}
impl Table for CampaignExpensePayment {
    const NAME: &'static str = "tse/campaign_expense_payments";
}
