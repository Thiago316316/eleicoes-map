//! ingest-ig: candidates' Instagram accounts (roadmap step 10).
//!
//! # What this file does, function by function
//!
//! 1. [`main`]: picks the command from the arguments.
//!    - [`read_fetch_arguments`]: `fetch-sample`'s sample and usernames to ask again.
//! 2. [`write_tables`] (`ingest-ig`, step 10b, offline): the raw answers → the tables
//!    `instagram/accounts` and `instagram/posts` ([`account_tables`]).
//!    - [`write_table`]: one table's rows → its Parquet file.
//!    - [`print_tables_summary`]: samples, accounts, visible accounts, posts.
//! 3. [`fetch_sample`] (`ingest-ig fetch-sample [--sample <name>] [--again <username>...]`, step
//!    10a, online): the usernames the sample's candidates declared to the TSE → Business
//!    Discovery ([`business_discovery`]) → raw answers under
//!    `data/raw/meta/instagram/<sample>/<username>/`.
//!    1. [`race_candidate_ids`]: the candidates of the sample's race.
//!    2. [`declared_usernames`]: their declared usernames, each asked once.
//!    3. [`check_declared`]: the usernames to ask again are among them.
//!    4. [`open_sample_part`]: a new, continued, or "ask again" `.part` folder.
//!    5. [`fetch_every_account`]: each username → its outcome, counted.
//!       - [`print_outcome`]: one line per account, and the outcome's label.
//!
//! `fetch-sample` needs `META_INSTAGRAM_TOKEN` (app `eleicoes-map-itgran`) and
//! `META_INSTAGRAM_ACCOUNT_ID` (`.env`); `just fetch-instagram-sample` asks for the token, then
//! also builds the tables. Samples: `president_2026_round_2` (the default), `governor_2026_round_2`
//! (step 11g), and one per office for step 14 (`senator_2026_round_1`...; see
//! `business_discovery::samples`): `just sample=governor_2026_round_1 fetch-instagram-sample`.

mod account_tables;
mod business_discovery;
mod calendar;
mod saved_files;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use tables::instagram::{InstagramAccount, InstagramPost};
use tables::tse::{Candidate, InstagramUsername};
use tables::{ParquetSink, Table};

use account_tables::AccountRows;
use business_discovery::{AccountOutcome, Credentials, Sample};

const ELECTION_YEAR: u16 = 2026;
const USAGE: &str = "usage: ingest-ig [fetch-sample [--sample <name>] [--again <username>...]]";

/// Username → the candidates who declared it (one request per username, even if two did).
type DeclaredUsernames = BTreeMap<String, BTreeSet<u64>>;

/// `ingest-ig` writes the tables; `ingest-ig fetch-sample [--sample <name>] [--again <username>...]`
/// fetches.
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
        ["fetch-sample", fetch_arguments @ ..] => {
            let (sample, again) = read_fetch_arguments(fetch_arguments)?;
            fetch_sample(&root, sample, &again)
        }
        _ => bail!(USAGE),
    }
}

/// `[--sample <name>] [--again <username>...]` → the sample (the president's by default) and
/// the usernames to ask again (lowercase).
fn read_fetch_arguments(arguments: &[&str]) -> Result<(&'static Sample, Vec<String>)> {
    let (sample_name, rest) = match arguments {
        ["--sample", name, rest @ ..] => (*name, rest),
        rest => (business_discovery::PRESIDENT_ROUND_2.name, rest),
    };
    let again = match rest {
        [] => Vec::new(),
        ["--again", usernames @ ..] if !usernames.is_empty() => {
            usernames.iter().map(|name| name.to_lowercase()).collect()
        }
        _ => bail!(USAGE),
    };
    Ok((business_discovery::sample_named(sample_name)?, again))
}

/// Step 10b: raw answers → `instagram/accounts` and `instagram/posts`.
fn write_tables(root: &Path) -> Result<()> {
    let samples = account_tables::sample_folders(root)?;
    if samples.is_empty() {
        println!("no answers in data/raw/meta/instagram/ yet (just fetch-instagram-sample): nothing written");
        return Ok(());
    }
    let rows = account_tables::read_samples(&samples)?;
    write_table::<InstagramAccount>(root, &rows.accounts)?;
    write_table::<InstagramPost>(root, &rows.posts)?;
    print_tables_summary(samples.len(), &rows);
    Ok(())
}

/// Writes `rows` as the table `Row` of [`ELECTION_YEAR`].
fn write_table<Row: Table>(root: &Path, rows: &[Row]) -> Result<()> {
    let mut sink = ParquetSink::<Row>::for_table(root, ELECTION_YEAR)?;
    for row in rows {
        sink.push(row)?;
    }
    sink.finish()?;
    Ok(())
}

/// One line: samples, accounts (visible ones), posts (repeated ones).
fn print_tables_summary(sample_count: usize, rows: &AccountRows) {
    let visible = rows
        .accounts
        .iter()
        .filter(|account| account.instagram_user_id.is_some())
        .count();
    println!(
        "instagram: {sample_count} samples, {} accounts ({visible} visible), {} posts ({} repeated, kept once)",
        rows.accounts.len(),
        rows.posts.len(),
        rows.repeated_posts
    );
}

/// Step 10a: Business Discovery → raw answers. With `again` usernames, only those accounts are
/// asked again (from their first post); the others are kept from the finished fetch.
fn fetch_sample(root: &Path, sample: &Sample, again: &[String]) -> Result<()> {
    // Checked first, so a missing token stops the run before anything is deleted.
    let credentials = Credentials::from_environment()?;
    let race = race_candidate_ids(root, sample)?;
    let usernames = declared_usernames(root, &race)?;
    println!(
        "{}: {} candidates, {} declared usernames, posts since {}",
        sample.name,
        race.len(),
        usernames.len(),
        sample.posts_since
    );
    check_declared(again, &usernames, sample)?;
    let sample_part = open_sample_part(root, sample, again)?;
    let outcomes = fetch_every_account(root, sample, &sample_part, &credentials, &usernames)?;
    business_discovery::finish_sample(root, sample, &sample_part)?;
    println!("{outcomes:?}");
    Ok(())
}

/// The ids of the sample's candidates: its office, in its round, in every state.
fn race_candidate_ids(root: &Path, sample: &Sample) -> Result<BTreeSet<u64>> {
    Ok(tables::read_all::<Candidate>(root, ELECTION_YEAR)?
        .into_iter()
        .filter(|candidate| {
            candidate.office_code == sample.office_code && candidate.round_number == sample.round_number
        })
        .map(|candidate| candidate.candidate_id)
        .collect())
}

/// The usernames declared by the race's candidates, each with who declared it.
fn declared_usernames(root: &Path, race: &BTreeSet<u64>) -> Result<DeclaredUsernames> {
    let mut usernames = DeclaredUsernames::new();
    for declared in tables::read_all::<InstagramUsername>(root, ELECTION_YEAR)? {
        if race.contains(&declared.candidate_id) {
            usernames
                .entry(declared.username)
                .or_default()
                .insert(declared.candidate_id);
        }
    }
    Ok(usernames)
}

/// A username to ask again that the race's candidates never declared stops the run.
fn check_declared(again: &[String], usernames: &DeclaredUsernames, sample: &Sample) -> Result<()> {
    for username in again {
        if !usernames.contains_key(username) {
            bail!("{username} is not a username declared in {}", sample.name);
        }
    }
    Ok(())
}

/// The `.part` folder to fill: a copy without the accounts to ask `again`, or a new one, or the
/// one a stopped run left (said so in the terminal).
fn open_sample_part(root: &Path, sample: &Sample, again: &[String]) -> Result<PathBuf> {
    if !again.is_empty() {
        println!("asking again: {}", again.join(", "));
        return business_discovery::start_sample_again(root, sample, again);
    }
    let (sample_part, continued) = business_discovery::start_sample(root, sample)?;
    if continued {
        println!(
            "continuing the unfinished fetch in {} (delete it to start over)",
            sample_part.display()
        );
    }
    Ok(sample_part)
}

/// Fetches every username in turn; returns how many accounts had each outcome.
fn fetch_every_account(
    root: &Path,
    sample: &Sample,
    sample_part: &Path,
    credentials: &Credentials,
    usernames: &DeclaredUsernames,
) -> Result<BTreeMap<String, usize>> {
    let mut outcomes: BTreeMap<String, usize> = BTreeMap::new();
    for username in usernames.keys() {
        let outcome = business_discovery::fetch_account(root, sample, sample_part, credentials, username)?;
        let label = print_outcome(username, &outcome);
        *outcomes.entry(label.to_owned()).or_default() += 1;
    }
    Ok(outcomes)
}

/// Prints one line for the account and returns its outcome's label.
fn print_outcome(username: &str, outcome: &AccountOutcome) -> &'static str {
    match outcome {
        AccountOutcome::Fetched {
            posts,
            from_earlier_run: 0,
        } => {
            println!("  {username:<32} {posts} posts");
            "fetched"
        }
        AccountOutcome::Fetched {
            posts,
            from_earlier_run,
        } => {
            println!("  {username:<32} {posts} posts ({from_earlier_run} saved by an earlier run)");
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetch_arguments_pick_the_sample_and_the_usernames() {
        let (sample, again) = read_fetch_arguments(&[]).unwrap();
        assert_eq!((sample.name, again.len()), ("president_2026_round_2", 0));
        let (sample, again) =
            read_fetch_arguments(&["--sample", "governor_2026_round_2", "--again", "AllysonOficial"])
                .unwrap();
        assert_eq!((sample.office_code, sample.round_number), (3, 2));
        assert_eq!(again, ["allysonoficial"]);
        let (senators, _) = read_fetch_arguments(&["--sample", "senator_2026_round_1"]).unwrap();
        assert_eq!((senators.office_code, senators.round_number), (5, 1));
        assert!(read_fetch_arguments(&["--sample", "mayor_2026"]).is_err());
        assert!(read_fetch_arguments(&["--again"]).is_err());
    }
}
