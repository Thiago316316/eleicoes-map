//! ingest-ig: candidates' Instagram accounts (roadmap step 10).
//!
//! For now step 10a on the sample race (president, 2nd round), like the ads:
//! the usernames candidates declared to the TSE (`instagram_usernames`, written by
//! `ingest-tse`) → Business Discovery ([`business_discovery`]) → raw answers under
//! `data/raw/meta/instagram/<sample>/<username>/`. Tables come in 10b.
//!
//! Needs `META_INSTAGRAM_TOKEN` (a token of the app `eleicoes-map-itgran`, not the Ad
//! Library one); `just fetch-instagram-sample` asks for it. See the roadmap.

mod business_discovery;

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use tables::tse::{Candidate, InstagramUsername};

use business_discovery::{AccountOutcome, Credentials};

const ELECTION_YEAR: u16 = 2026;
/// `office_code` of the president (see `tables::tse::Candidate`).
const PRESIDENT_OFFICE: u8 = 1;

fn main() -> Result<()> {
    let root = files::data_root()?;
    let sample = business_discovery::PRESIDENT_ROUND_2;
    // Checked first, so a missing token stops the run before anything is deleted.
    let credentials = Credentials::from_environment()?;

    let race: BTreeSet<u64> = tables::read_all::<Candidate>(&root, ELECTION_YEAR)?
        .into_iter()
        .filter(|candidate| candidate.office_code == PRESIDENT_OFFICE && candidate.round_number == 2)
        .map(|candidate| candidate.candidate_id)
        .collect();
    // One request per username, even if two candidates declared the same one.
    let mut usernames: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    for declared in tables::read_all::<InstagramUsername>(&root, ELECTION_YEAR)? {
        if race.contains(&declared.candidate_id) {
            usernames
                .entry(declared.username)
                .or_default()
                .insert(declared.candidate_id);
        }
    }
    println!(
        "{}: {} candidates, {} declared usernames, posts since {}",
        sample.name,
        race.len(),
        usernames.len(),
        sample.posts_since
    );

    let sample_part = business_discovery::start_sample(&root, &sample)?;
    let mut outcomes: BTreeMap<String, usize> = BTreeMap::new();
    for username in usernames.keys() {
        let outcome =
            business_discovery::fetch_account(&root, &sample, &sample_part, &credentials, username)?;
        let label = match outcome {
            AccountOutcome::Fetched { posts } => {
                println!("  {username:<32} {posts} posts");
                "fetched"
            }
            AccountOutcome::NotVisible => {
                println!("  {username:<32} not visible (no Business/Creator account with that name)");
                "not visible"
            }
            AccountOutcome::InvalidUsername => {
                println!("  {username:<32} not a valid Instagram username: not asked");
                "invalid username"
            }
        };
        *outcomes.entry(label.to_owned()).or_default() += 1;
    }
    business_discovery::finish_sample(&root, &sample, &sample_part)?;
    println!("{outcomes:?}");
    Ok(())
}
