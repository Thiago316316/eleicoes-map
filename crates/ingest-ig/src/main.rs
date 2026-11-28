//! ingest-ig: candidates' Instagram accounts (roadmap step 10).
//!
//! Two commands, like `ingest-ads`, on the sample race (president, 2nd round) for now:
//!
//! - `ingest-ig fetch-sample` (step 10a, online): the usernames candidates declared to the
//!   TSE (`instagram_usernames`, written by `ingest-tse`) → Business Discovery
//!   ([`business_discovery`]) → raw answers under `data/raw/meta/instagram/<sample>/<username>/`.
//!   Needs `META_INSTAGRAM_TOKEN` (app `eleicoes-map-itgran`) and `META_INSTAGRAM_ACCOUNT_ID`
//!   (`.env`); `just fetch-instagram-sample` asks for the token, then also builds the tables.
//! - `ingest-ig` (step 10b, offline): those raw answers → the tables `instagram/accounts` and
//!   `instagram/posts` ([`account_tables`]).

mod account_tables;
mod business_discovery;
mod calendar;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::path::Path;

use anyhow::{Result, bail};
use tables::ParquetSink;
use tables::instagram::{InstagramAccount, InstagramPost};
use tables::tse::{Candidate, InstagramUsername};

use business_discovery::{AccountOutcome, Credentials};

const ELECTION_YEAR: u16 = 2026;
/// `office_code` of the president (see `tables::tse::Candidate`).
const PRESIDENT_OFFICE: u8 = 1;

fn main() -> Result<()> {
    let root = files::data_root()?;
    let arguments: Vec<String> = env::args().skip(1).collect();
    match arguments
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => write_tables(&root),
        ["fetch-sample"] => fetch_sample(&root, &[]),
        ["fetch-sample", "--again", usernames @ ..] if !usernames.is_empty() => {
            let usernames: Vec<String> = usernames.iter().map(|name| name.to_lowercase()).collect();
            fetch_sample(&root, &usernames)
        }
        _ => bail!("usage: ingest-ig [fetch-sample [--again <username>...]]"),
    }
}

/// Step 10b: raw answers → `instagram/accounts` and `instagram/posts`.
fn write_tables(root: &Path) -> Result<()> {
    let samples = account_tables::sample_folders(root)?;
    if samples.is_empty() {
        println!("no answers in data/raw/meta/instagram/ yet (just fetch-instagram-sample): nothing written");
        return Ok(());
    }
    let rows = account_tables::read_samples(&samples)?;
    let mut accounts = ParquetSink::<InstagramAccount>::for_table(root, ELECTION_YEAR)?;
    for account in &rows.accounts {
        accounts.push(account)?;
    }
    accounts.finish()?;
    let mut posts = ParquetSink::<InstagramPost>::for_table(root, ELECTION_YEAR)?;
    for post in &rows.posts {
        posts.push(post)?;
    }
    posts.finish()?;
    let visible = rows
        .accounts
        .iter()
        .filter(|account| account.instagram_user_id.is_some())
        .count();
    println!(
        "instagram: {} samples, {} accounts ({visible} visible), {} posts ({} repeated, kept once)",
        samples.len(),
        rows.accounts.len(),
        rows.posts.len(),
        rows.repeated_posts
    );
    Ok(())
}

/// Step 10a: Business Discovery → raw answers. With `again` usernames, only those accounts are
/// asked again (from their first post); the others are kept from the finished fetch.
fn fetch_sample(root: &Path, again: &[String]) -> Result<()> {
    let root = root.to_path_buf();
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

    for username in again {
        if !usernames.contains_key(username) {
            bail!("{username} is not a username declared in {}", sample.name);
        }
    }
    let (sample_part, continued) = if again.is_empty() {
        business_discovery::start_sample(&root, &sample)?
    } else {
        println!("asking again: {}", again.join(", "));
        (
            business_discovery::start_sample_again(&root, &sample, again)?,
            false,
        )
    };
    if continued {
        println!(
            "continuing the unfinished fetch in {} (delete it to start over)",
            sample_part.display()
        );
    }
    let mut outcomes: BTreeMap<String, usize> = BTreeMap::new();
    for username in usernames.keys() {
        let outcome =
            business_discovery::fetch_account(&root, &sample, &sample_part, &credentials, username)?;
        let label = match outcome {
            AccountOutcome::Fetched {
                posts,
                from_earlier_run,
            } => {
                if from_earlier_run == 0 {
                    println!("  {username:<32} {posts} posts");
                } else {
                    println!("  {username:<32} {posts} posts ({from_earlier_run} saved by an earlier run)");
                }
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
