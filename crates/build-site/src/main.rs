//! build-site: makes `data/site/`, the folder the website is served from.
//!
//! Deployment rule #12: only this folder is ever deployed, never the repository.
//! So everything the page needs must be copied or generated into it, and nothing
//! else may be put there (no raw data, no `declared_url`, no personal data).
//!
//! Step 8a (now): the votes of one race per IBGE municipality, as JSON:
//! `data/site/results/president_2026_round_2.json`. The page joins it with the
//! map tiles on `ibge_municipality_code`.

mod race_results;

use anyhow::Result;
use files::safe_fs;
use tables::tse::{Candidate, MunicipalityCodes, VotesByMunicipalityZone};

use race_results::Race;

const ELECTION_YEAR: u16 = 2026;
const PRESIDENT_ROUND_2: Race = Race {
    office_code: 1,
    round_number: 2,
};

fn main() -> Result<()> {
    let root = files::data_root()?;
    let candidates: Vec<Candidate> = tables::read_all(&root, ELECTION_YEAR)?;
    let municipality_codes: Vec<MunicipalityCodes> = tables::read_all(&root, ELECTION_YEAR)?;
    let vote_batches = tables::read_batches::<VotesByMunicipalityZone>(&root, ELECTION_YEAR)?;

    let results =
        race_results::race_results(PRESIDENT_ROUND_2, &candidates, &municipality_codes, vote_batches)?;
    for candidate in &results.candidates {
        println!(
            "{} ({}): {} valid votes",
            candidate.ballot_name, candidate.party_abbreviation, candidate.valid_votes
        );
    }
    println!("{} municipalities", results.votes_by_municipality.len());

    let results_folder = root.join("site/results");
    safe_fs::create_dir_all(&root, &results_folder)?;
    let results_path = results_folder.join(format!("president_{ELECTION_YEAR}_round_2.json"));
    // serde_json escapes every text value, so names can't break the file.
    safe_fs::write_atomic(&root, &results_path, &serde_json::to_vec(&results)?)?;
    println!("wrote {}", results_path.display());
    Ok(())
}
