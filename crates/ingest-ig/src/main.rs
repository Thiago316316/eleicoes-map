//! ingest-ig: candidates' Instagram accounts (roadmap step 10).
//!
//! # What this file does, function by function
//!
//! 1. [`main`]: picks the command from the arguments.
//!    - [`read_fetch_arguments`]: `fetch-sample`'s sample, `--refresh`, and usernames to ask again.
//! 2. [`write_tables`] (`ingest-ig`, step 10b, offline): the raw answers → the tables
//!    `instagram/accounts` and `instagram/posts` ([`account_tables`]).
//!    - [`write_table`]: one table's rows → its Parquet file.
//!    - [`print_tables_summary`]: samples, accounts, visible accounts, posts.
//! 3. [`fetch_sample`] (`ingest-ig fetch-sample [--sample <name>] [--refresh] [--again <username>...]`,
//!    step 10a, online; a finished sample is refused unless `--refresh`): the token, then
//!    [`fetch_sample_with`] asking Meta.
//! 4. [`fetch_sample_with`]: the usernames the sample's candidates declared to the TSE → Business
//!    Discovery ([`business_discovery`], or a test's answers) → raw answers under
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
//! (step 11g), and one per office for step 14 (`senator_2026_round_1_elected_and_runners_up`...;
//! see `business_discovery::samples`): `just sample=governor_2026_round_1 fetch-instagram-sample`.

mod account_tables;
mod business_discovery;
mod calendar;
mod saved_files;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use tables::instagram::{InstagramAccount, InstagramPost};
use tables::tse::InstagramUsername;
use tables::{ParquetSink, Table};

use account_tables::AccountRows;
use business_discovery::{AccountOutcome, Credentials, DiscoveryAsker, Sample};

const ELECTION_YEAR: u16 = 2026;
const USAGE: &str = "usage: ingest-ig [fetch-sample [--sample <name>] [--refresh] [--again <username>...]]";

/// What `fetch-sample` was asked: the sample, whether to fetch a finished one again, and the
/// usernames to ask again (lowercase; none asks the whole sample).
struct FetchArguments {
    sample: &'static Sample,
    refresh: bool,
    again: Vec<String>,
}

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
            fetch_sample(&root, &read_fetch_arguments(fetch_arguments)?)
        }
        _ => bail!(USAGE),
    }
}

/// `[--sample <name>] [--refresh] [--again <username>...]` → the sample (the president's by
/// default), whether to fetch it again if finished, and the usernames to ask again (lowercase).
fn read_fetch_arguments(arguments: &[&str]) -> Result<FetchArguments> {
    let (sample_name, rest) = match arguments {
        ["--sample", name, rest @ ..] => (*name, rest),
        rest => (business_discovery::PRESIDENT_ROUND_2.name, rest),
    };
    let (refresh, rest) = match rest {
        ["--refresh", rest @ ..] => (true, rest),
        rest => (false, rest),
    };
    let again = match rest {
        [] => Vec::new(),
        ["--again", usernames @ ..] if !usernames.is_empty() => {
            usernames.iter().map(|name| name.to_lowercase()).collect()
        }
        _ => bail!(USAGE),
    };
    Ok(FetchArguments {
        sample: business_discovery::sample_named(sample_name)?,
        refresh,
        again,
    })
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

/// Step 10a: Business Discovery → raw answers, asked with the token of the environment.
fn fetch_sample(root: &Path, arguments: &FetchArguments) -> Result<()> {
    if arguments.again.is_empty() {
        let folder = root.join("raw/meta/instagram").join(arguments.sample.name);
        files::safe_fs::check_fetch_may_start(&folder, arguments.refresh)?;
    }
    // Checked first, so a missing token stops the run before anything is deleted.
    let credentials = Credentials::from_environment()?;
    let mut ask_meta = |url: &str| credentials.ask_meta(url);
    fetch_sample_with(root, arguments, &mut credentials.asker(&mut ask_meta))
}

/// Every declared username of the sample, asked with `asker`. With `again` usernames, only those
/// accounts are asked again (from their first post); the others are kept from the finished fetch.
fn fetch_sample_with(root: &Path, arguments: &FetchArguments, asker: &mut DiscoveryAsker) -> Result<()> {
    let (sample, again) = (arguments.sample, arguments.again.as_slice());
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
    let outcomes = fetch_every_account(root, sample, &sample_part, asker, &usernames)?;
    business_discovery::finish_sample(root, sample, &sample_part)?;
    println!("{outcomes:?}");
    Ok(())
}

/// The ids of the sample's candidates: its office, in its round, in every state, kept by its
/// selection (everyone, or the elected and the runners-up: `tables::race_selection`).
fn race_candidate_ids(root: &Path, sample: &Sample) -> Result<BTreeSet<u64>> {
    let candidates = tables::race_selection::race_candidates(
        root,
        ELECTION_YEAR,
        sample.office_code,
        sample.round_number,
        sample.selection,
    )?;
    Ok(candidates
        .into_iter()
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
    asker: &mut DiscoveryAsker,
    usernames: &DeclaredUsernames,
) -> Result<BTreeMap<String, usize>> {
    let mut outcomes: BTreeMap<String, usize> = BTreeMap::new();
    for username in usernames.keys() {
        let outcome = business_discovery::fetch_account(root, sample, sample_part, asker, username)?;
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
mod tests;
