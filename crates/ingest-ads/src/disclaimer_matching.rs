//! Linking a Report advertiser to a candidate from its disclaimer ("paid for by" text).
//!
//! # What this file does, function by function
//!
//! 1. [`DisclaimerMatcher::new`]: indexes every candidate.
//!    - [`index_candidates`]: by campaign CNPJ, by name, and by name without spaces.
//!      - [`add_once`]: a 2nd-round candidate is not their own homonym.
//! 2. [`DisclaimerMatcher::match_disclaimer`]: one disclaimer → linked, homonyms, or not linked.
//!    - [`disclaimer_text::cnpjs_in`]: the CNPJs in it (rule 1).
//!    - [`DisclaimerMatcher::match_by_name`]: rules 2 and 3.
//!      1. [`DisclaimerMatcher::find_name`]: a full name right after `2026` (rule 2).
//!         - [`DisclaimerMatcher::name_at_start`]: the longest name a text starts with.
//!      2. [`DisclaimerMatcher::find_name_ignoring_spaces`]: the same without spaces (rule 3).
//!         - [`DisclaimerMatcher::name_without_spaces_at_start`]: a name followed by an office.
//!      3. [`link_found_name`]: one candidate with the name, or homonyms.
//!         - [`separate_homonyms_by_office`]: the office written after the name decides.
//! 3. [`disclaimer_text`]: normalizing the text and finding the year, CNPJs and offices in it.
//!
//! # The rules
//!
//! Campaigns write the disclaimer the way the TSE names them, so most look like
//! `ELEICAO 2026 <candidate's full name> <office>`, sometimes with the campaign CNPJ.
//! The rules, tried in this order:
//!
//! 1. **CNPJ**: the disclaimer contains a campaign CNPJ from the TSE finance data
//!    (`68.599.459/0001-97`). Each campaign has its own, so this is the surest link.
//! 2. **Name**: right after `2026` comes the full name of exactly one candidate. When
//!    several candidates share that name, the office written after it can decide.
//! 3. **Name without spaces**: the same, comparing with the spaces removed, for names
//!    typed together or split (`Abdel Aziz` for `ABDELAZIZ`). Stricter: an office must
//!    come right after the name.
//!
//! Spelling differences (`SOUZA` for `SOUSA`, a missing middle name) are not guessed:
//! a wrong link would credit a candidate with someone else's ads.
//!
//! What the data looked like (Report of 2026-11-17), and so what [`normalize`] handles:
//! accents and case (`Eleição`, `ELEIÇÃO`, `ELEICAO`), separators (`–`, `•`, `|`, `[ ]`),
//! spellings of the first word (`ELEICOES`, `ELEICA`, `ELECAO`, `ELEICAO2026`), and
//! Cyrillic letters that look like Latin ones (`ELEICАО` with a Cyrillic А and О).

use std::collections::HashMap;

use tables::meta::AdvertiserLinkMethod;

use disclaimer_text::{cnpjs_in, first_office_named, office_at_start, texts_after_election_year};
use tables::name_text::normalize;

mod disclaimer_text;

/// Full names in the TSE file have at least two words. A one-word "name" would match
/// far too easily (`ELEICAO 2026 Camila [DEPUTADA]`).
const SHORTEST_NAME_WORDS: usize = 2;

/// What the matcher needs to know about each candidate.
#[derive(Debug, Clone)]
pub struct CampaignCandidate {
    pub candidate_id: u64,
    /// `candidate_name` from the TSE (the full legal name).
    pub full_name: String,
    pub office_code: u8,
    /// From the finance data; `None` when the campaign declared no expenses.
    pub campaign_cnpj: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisclaimerMatch {
    Linked {
        candidate_id: u64,
        method: AdvertiserLinkMethod,
        /// The CNPJ links one candidate but the name another (a joint ad?). The CNPJ wins,
        /// since it is who paid; counted so we can look at those rows.
        name_points_elsewhere: bool,
    },
    /// The name belongs to several candidates and the office doesn't separate them.
    Homonyms,
    NotLinked,
}

/// A name found after `2026`: who has it, and the office written right after it.
struct NameFound<'matcher> {
    candidates: &'matcher [NamedCandidate],
    office_code: Option<u8>,
    /// Found only once the spaces were removed (see [`DisclaimerMatcher::find_name_ignoring_spaces`]).
    spaces_ignored: bool,
}

#[derive(Debug, Clone, Copy)]
struct NamedCandidate {
    candidate_id: u64,
    office_code: u8,
}

pub struct DisclaimerMatcher {
    candidate_by_cnpj: HashMap<String, u64>,
    /// Normalized full name -> every candidate with it (a homonym has several).
    candidates_by_name: HashMap<String, Vec<NamedCandidate>>,
    /// The same names with the spaces removed (`OMARJOSEABDELAZIZ`).
    candidates_by_name_without_spaces: HashMap<String, Vec<NamedCandidate>>,
    longest_name_words: usize,
    longest_name_without_spaces: usize,
}

/// Candidates indexed by campaign CNPJ, by normalized name, and by that name without spaces.
type CandidateIndexes = (
    HashMap<String, u64>,
    HashMap<String, Vec<NamedCandidate>>,
    HashMap<String, Vec<NamedCandidate>>,
);

impl DisclaimerMatcher {
    /// Indexes every candidate by campaign CNPJ and by name (with and without spaces).
    pub fn new(candidates: impl IntoIterator<Item = CampaignCandidate>) -> Self {
        let (candidate_by_cnpj, candidates_by_name, candidates_by_name_without_spaces) =
            index_candidates(candidates);
        let longest_name_words = candidates_by_name
            .keys()
            .map(|name| name.split(' ').count())
            .max()
            .unwrap_or(0);
        let longest_name_without_spaces = candidates_by_name_without_spaces
            .keys()
            .map(String::len)
            .max()
            .unwrap_or(0);
        Self {
            candidate_by_cnpj,
            candidates_by_name,
            candidates_by_name_without_spaces,
            longest_name_words,
            longest_name_without_spaces,
        }
    }

    /// The candidate a disclaimer names: by campaign CNPJ first, else by name (see the rules
    /// at the top of this file).
    pub fn match_disclaimer(&self, disclaimer: &str) -> DisclaimerMatch {
        let by_name = self.match_by_name(&normalize(disclaimer));
        let by_cnpj = cnpjs_in(disclaimer)
            .into_iter()
            .find_map(|cnpj| self.candidate_by_cnpj.get(&cnpj).copied());
        match (by_cnpj, by_name) {
            (Some(candidate_id), name_match) => DisclaimerMatch::Linked {
                candidate_id,
                method: AdvertiserLinkMethod::CampaignCnpj,
                name_points_elsewhere: matches!(
                    name_match,
                    Some(DisclaimerMatch::Linked { candidate_id: named, .. }) if named != candidate_id
                ),
            },
            (None, Some(name_match)) => name_match,
            (None, None) => DisclaimerMatch::NotLinked,
        }
    }

    /// The match by name: with spaces first, else without; `None` if no name is found.
    fn match_by_name(&self, normalized: &str) -> Option<DisclaimerMatch> {
        self.find_name(normalized)
            .or_else(|| self.find_name_ignoring_spaces(normalized))
            .map(|found| link_found_name(&found))
    }

    /// Looks for a candidate's full name right after each `2026` in the text, whole words,
    /// longest name first (`ANA MARIA SILVA` before `ANA MARIA`).
    fn find_name(&self, normalized: &str) -> Option<NameFound<'_>> {
        texts_after_election_year(normalized).find_map(|after| self.name_at_start(after))
    }

    /// The longest candidate name `after` starts with (whole words), and the office after it.
    fn name_at_start<'matcher>(&'matcher self, after: &str) -> Option<NameFound<'matcher>> {
        let word_ends: Vec<usize> = after
            .match_indices(' ')
            .map(|(space, _)| space)
            .chain([after.len()])
            .collect();
        let most_words = word_ends.len().min(self.longest_name_words);
        (SHORTEST_NAME_WORDS..=most_words).rev().find_map(|word_count| {
            let name_end = word_ends[word_count - 1];
            self.candidates_by_name
                .get(&after[..name_end])
                .map(|candidates| NameFound {
                    candidates,
                    office_code: first_office_named(&after[name_end..]),
                    spaces_ignored: false,
                })
        })
    }

    /// The fallback for names typed with missing or extra spaces
    /// (`eleição2026RaulMarcelodesouzaDeputadoFederal`, `Abdel Aziz` for `ABDELAZIZ`):
    /// compare with every space removed. Without spaces a short name could be the start
    /// of a longer one (`MARIASILVA` in `MARIASILVASANTOS`), so here the name must be
    /// followed **directly by an office** or by the end of the text.
    fn find_name_ignoring_spaces(&self, normalized: &str) -> Option<NameFound<'_>> {
        texts_after_election_year(normalized)
            .find_map(|after| self.name_without_spaces_at_start(&after.replace(' ', "")))
    }

    /// The longest name (spaces removed) `after` starts with that is followed by an office or
    /// by nothing.
    fn name_without_spaces_at_start<'matcher>(&'matcher self, after: &str) -> Option<NameFound<'matcher>> {
        // Normalized text is ASCII, so every byte position is a character boundary.
        (1..=after.len().min(self.longest_name_without_spaces))
            .rev()
            .find_map(|name_end| {
                let candidates = self.candidates_by_name_without_spaces.get(&after[..name_end])?;
                let rest = &after[name_end..];
                let office_code = office_at_start(rest);
                (rest.is_empty() || office_code.is_some()).then_some(NameFound {
                    candidates,
                    office_code,
                    spaces_ignored: true,
                })
            })
    }
}

/// Indexes the candidates by campaign CNPJ and by normalized name, with and without spaces.
fn index_candidates(candidates: impl IntoIterator<Item = CampaignCandidate>) -> CandidateIndexes {
    let mut candidate_by_cnpj = HashMap::new();
    let mut candidates_by_name: HashMap<String, Vec<NamedCandidate>> = HashMap::new();
    let mut candidates_by_name_without_spaces: HashMap<String, Vec<NamedCandidate>> = HashMap::new();
    for candidate in candidates {
        if let Some(cnpj) = candidate.campaign_cnpj {
            candidate_by_cnpj.insert(cnpj, candidate.candidate_id);
        }
        let named = NamedCandidate {
            candidate_id: candidate.candidate_id,
            office_code: candidate.office_code,
        };
        let name = normalize(&candidate.full_name);
        add_once(
            candidates_by_name_without_spaces
                .entry(name.replace(' ', ""))
                .or_default(),
            named,
        );
        add_once(candidates_by_name.entry(name).or_default(), named);
    }
    (
        candidate_by_cnpj,
        candidates_by_name,
        candidates_by_name_without_spaces,
    )
}

/// Adds the candidate unless it is already there: a 2nd-round candidate is in the
/// candidates table twice, with the same id, and is not a homonym of themselves.
fn add_once(named: &mut Vec<NamedCandidate>, candidate: NamedCandidate) {
    if !named
        .iter()
        .any(|already| already.candidate_id == candidate.candidate_id)
    {
        named.push(candidate);
    }
}

/// One candidate with the name: linked. Several: linked only if exactly one has the office
/// written after the name; otherwise homonyms.
fn link_found_name(found: &NameFound<'_>) -> DisclaimerMatch {
    match found.candidates {
        [only] => DisclaimerMatch::Linked {
            candidate_id: only.candidate_id,
            method: if found.spaces_ignored {
                AdvertiserLinkMethod::CandidateNameIgnoringSpaces
            } else {
                AdvertiserLinkMethod::CandidateName
            },
            name_points_elsewhere: false,
        },
        homonyms => separate_homonyms_by_office(homonyms, found.office_code),
    }
}

/// The one homonym with the office written after the name, if exactly one has it.
fn separate_homonyms_by_office(homonyms: &[NamedCandidate], office_code: Option<u8>) -> DisclaimerMatch {
    let mut same_office = homonyms
        .iter()
        .filter(|candidate| Some(candidate.office_code) == office_code);
    match (same_office.next(), same_office.next()) {
        (Some(only), None) => DisclaimerMatch::Linked {
            candidate_id: only.candidate_id,
            method: AdvertiserLinkMethod::CandidateNameAndOffice,
            name_points_elsewhere: false,
        },
        _ => DisclaimerMatch::Homonyms,
    }
}

#[cfg(test)]
mod tests;
