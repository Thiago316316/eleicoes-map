//! Linking a Report advertiser to a candidate from its disclaimer ("paid for by" text).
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

/// The year a 2026 campaign disclaimer must name. Also keeps out the 2022 campaigns
/// that the Report's "all dates" file still lists.
const ELECTION_YEAR_TEXT: &str = "2026";
/// Full names in the TSE file have at least two words. A one-word "name" would match
/// far too easily (`ELEICAO 2026 Camila [DEPUTADA]`).
const SHORTEST_NAME_WORDS: usize = 2;
const CNPJ_DIGITS: usize = 14;

/// Words that can come between `2026` and the name (`2026 ELEICAO ANA ...`).
const ELECTION_WORDS: &[&str] = &["ELEICAO", "ELEICOES"];

/// The office as campaigns write it after the name, and the TSE office code
/// (see `tables::tse::Candidate::office_code`). After [`normalize`], so no accents or hyphens.
const OFFICE_WORDS: &[(&str, u8)] = &[
    ("VICE PRESIDENTE", 2),
    ("PRESIDENTE", 1),
    ("VICE GOVERNADOR", 4),
    ("GOVERNADOR", 3),
    ("SENADOR", 5),
    ("DEPUTADO FEDERAL", 6),
    ("DEPUTADA FEDERAL", 6),
    ("DEPUTADO ESTADUAL", 7),
    ("DEPUTADA ESTADUAL", 7),
    ("DEPUTADO DISTRITAL", 8),
    ("DEPUTADA DISTRITAL", 8),
];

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

impl DisclaimerMatcher {
    pub fn new(candidates: impl IntoIterator<Item = CampaignCandidate>) -> Self {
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

    pub fn match_disclaimer(&self, disclaimer: &str) -> DisclaimerMatch {
        let normalized = normalize(disclaimer);
        let by_name = self
            .find_name(&normalized)
            .or_else(|| self.find_name_ignoring_spaces(&normalized))
            .map(|found| match found.candidates {
                [only] => DisclaimerMatch::Linked {
                    candidate_id: only.candidate_id,
                    method: if found.spaces_ignored {
                        AdvertiserLinkMethod::CandidateNameIgnoringSpaces
                    } else {
                        AdvertiserLinkMethod::CandidateName
                    },
                    name_points_elsewhere: false,
                },
                homonyms => {
                    let mut same_office = homonyms
                        .iter()
                        .filter(|candidate| Some(candidate.office_code) == found.office_code);
                    match (same_office.next(), same_office.next()) {
                        (Some(only), None) => DisclaimerMatch::Linked {
                            candidate_id: only.candidate_id,
                            method: AdvertiserLinkMethod::CandidateNameAndOffice,
                            name_points_elsewhere: false,
                        },
                        _ => DisclaimerMatch::Homonyms,
                    }
                }
            });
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

    /// Looks for a candidate's full name right after each `2026` in the text, whole words,
    /// longest name first (`ANA MARIA SILVA` before `ANA MARIA`).
    fn find_name(&self, normalized: &str) -> Option<NameFound<'_>> {
        for after in texts_after_election_year(normalized) {
            let word_ends: Vec<usize> = after
                .match_indices(' ')
                .map(|(space, _)| space)
                .chain([after.len()])
                .collect();
            let most_words = word_ends.len().min(self.longest_name_words);
            for word_count in (SHORTEST_NAME_WORDS..=most_words).rev() {
                let name_end = word_ends[word_count - 1];
                if let Some(candidates) = self.candidates_by_name.get(&after[..name_end]) {
                    return Some(NameFound {
                        candidates,
                        office_code: first_office_named(&after[name_end..]),
                        spaces_ignored: false,
                    });
                }
            }
        }
        None
    }

    /// The fallback for names typed with missing or extra spaces
    /// (`eleição2026RaulMarcelodesouzaDeputadoFederal`, `Abdel Aziz` for `ABDELAZIZ`):
    /// compare with every space removed. Without spaces a short name could be the start
    /// of a longer one (`MARIASILVA` in `MARIASILVASANTOS`), so here the name must be
    /// followed **directly by an office** or by the end of the text.
    fn find_name_ignoring_spaces(&self, normalized: &str) -> Option<NameFound<'_>> {
        for after in texts_after_election_year(normalized) {
            let after = after.replace(' ', "");
            // Normalized text is ASCII, so every byte position is a character boundary.
            for name_end in (1..=after.len().min(self.longest_name_without_spaces)).rev() {
                let Some(candidates) = self.candidates_by_name_without_spaces.get(&after[..name_end]) else {
                    continue;
                };
                let rest = &after[name_end..];
                let office_code = office_at_start(rest);
                if rest.is_empty() || office_code.is_some() {
                    return Some(NameFound {
                        candidates,
                        office_code,
                        spaces_ignored: true,
                    });
                }
            }
        }
        None
    }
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

/// The text after each `2026` that stands alone as the year (not inside a longer number),
/// skipping an election word that comes after it (`2026 ELEICAO ANA...`).
fn texts_after_election_year(normalized: &str) -> impl Iterator<Item = &str> {
    normalized
        .match_indices(ELECTION_YEAR_TEXT)
        .filter_map(|(position, _)| {
            let before = &normalized[..position];
            let after = &normalized[position + ELECTION_YEAR_TEXT.len()..];
            // Part of a longer number (a CNPJ, a phone), not the year.
            if before.ends_with(|character: char| character.is_ascii_digit())
                || after.starts_with(|character: char| character.is_ascii_digit())
            {
                return None;
            }
            // `ELEICAO2026MARCIO` normalizes to one word: the name may start right after.
            let mut after = after.trim_start();
            // Skip the word, but not the start of a name like `ELEICAOS`.
            for election_word in ELECTION_WORDS {
                if let Some(rest) = after.strip_prefix(election_word)
                    && (rest.is_empty() || rest.starts_with(' '))
                {
                    after = rest.trim_start();
                }
            }
            Some(after)
        })
}

/// Uppercase, accents and Cyrillic look-alikes folded to plain Latin letters, and every
/// run of other characters (spaces, `–`, `|`, `'`...) turned into one space.
/// `"Eleição 2026 – D'Ávila"` -> `"ELEICAO 2026 D AVILA"`.
pub fn normalize(text: &str) -> String {
    let mut normalized = String::with_capacity(text.len());
    let mut separator_pending = false;
    for character in text.chars().flat_map(char::to_uppercase).map(fold_letter) {
        if character.is_ascii_alphanumeric() {
            if separator_pending && !normalized.is_empty() {
                normalized.push(' ');
            }
            separator_pending = false;
            normalized.push(character);
        } else {
            separator_pending = true;
        }
    }
    normalized
}

/// An uppercase letter to its plain Latin form. Only the letters seen in Portuguese
/// names, plus the Cyrillic capitals drawn the same as a Latin one.
fn fold_letter(character: char) -> char {
    match character {
        'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
        'Ç' => 'C',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'Ñ' => 'N',
        'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'Ý' => 'Y',
        // Cyrillic: А В Е Ѕ І Ј К М Н О Р С Т Х У.
        'А' => 'A',
        'В' => 'B',
        'Е' => 'E',
        'Ѕ' => 'S',
        'І' => 'I',
        'Ј' => 'J',
        'К' => 'K',
        'М' => 'M',
        'Н' => 'H',
        'О' => 'O',
        'Р' => 'P',
        'С' => 'C',
        'Т' => 'T',
        'Х' => 'X',
        'У' => 'Y',
        other => other,
    }
}

/// Every 14-digit number in the text, reading through the `.`, `/` and `-` of a
/// formatted CNPJ (`68.599.459/0001-97` -> `68599459000197`).
fn cnpjs_in(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut digits = String::new();
    // A trailing space ends the last number.
    for character in text.chars().chain([' ']) {
        if character.is_ascii_digit() {
            digits.push(character);
        } else if matches!(character, '.' | '/' | '-') && !digits.is_empty() {
            continue;
        } else {
            if digits.len() == CNPJ_DIGITS {
                found.push(digits.clone());
            }
            digits.clear();
        }
    }
    found
}

/// The office named first in the text, as a TSE office code.
fn first_office_named(normalized_text: &str) -> Option<u8> {
    let padded = format!(" {normalized_text} ");
    OFFICE_WORDS
        .iter()
        .filter_map(|(words, office_code)| {
            // Whole words only, but `SENADOR` also finds `SENADORA`.
            padded
                .find(&format!(" {words}"))
                .map(|position| (position, *office_code))
        })
        .min_by_key(|(position, _)| *position)
        .map(|(_, office_code)| office_code)
}

/// The office at the very start of a text without spaces (`DEPUTADOFEDERAL...`).
fn office_at_start(text_without_spaces: &str) -> Option<u8> {
    OFFICE_WORDS
        .iter()
        .find(|(words, _)| text_without_spaces.starts_with(&words.replace(' ', "")))
        .map(|(_, office_code)| *office_code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(
        candidate_id: u64,
        full_name: &str,
        office_code: u8,
        cnpj: Option<&str>,
    ) -> CampaignCandidate {
        CampaignCandidate {
            candidate_id,
            full_name: full_name.into(),
            office_code,
            campaign_cnpj: cnpj.map(Into::into),
        }
    }

    fn matcher() -> DisclaimerMatcher {
        DisclaimerMatcher::new([
            candidate(1, "FLÁVIO NANTES BOLSONARO", 1, Some("68236976000100")),
            // The same candidate again (2nd round): not a homonym.
            candidate(1, "FLÁVIO NANTES BOLSONARO", 1, Some("68236976000100")),
            candidate(2, "MARIA DA SILVA", 6, None),
            candidate(3, "MARIA DA SILVA", 7, None),
            candidate(4, "MARIA DA SILVA", 7, None),
            candidate(5, "MARIA DA SILVA SANTOS", 3, None),
            candidate(6, "RICARDO DE REZENDE FERRACO", 3, Some("68599459000197")),
            candidate(7, "JOÃO D'ÁVILA", 5, None),
            candidate(8, "OMAR JOSE ABDELAZIZ", 3, None),
            candidate(9, "RAUL MARCELO DE SOUZA", 6, None),
        ])
    }

    fn linked(candidate_id: u64, method: AdvertiserLinkMethod) -> DisclaimerMatch {
        DisclaimerMatch::Linked {
            candidate_id,
            method,
            name_points_elsewhere: false,
        }
    }

    #[test]
    fn normalize_folds_accents_cyrillic_and_separators() {
        assert_eq!(
            normalize("Eleição 2026 – D'Ávila | CNPJ"),
            "ELEICAO 2026 D AVILA CNPJ"
        );
        // Cyrillic А (U+0410) and О (U+041E) in "ELEICАО".
        assert_eq!(normalize("ELEIC\u{410}\u{41E} 2026"), "ELEICAO 2026");
        assert_eq!(normalize("  [DEPUTADO]  "), "DEPUTADO");
    }

    #[test]
    fn the_full_name_after_2026_links_the_candidate() {
        let matcher = matcher();
        let by_name = linked(1, AdvertiserLinkMethod::CandidateName);
        for disclaimer in [
            "ELEIÇÃO 2026 FLAVIO NANTES BOLSONARO PRESIDENTE",
            "Eleicao 2026 Flávio Nantes Bolsonaro",
            "ELEICOES 2026 FLAVIO NANTES BOLSONARO PRESIDENTE",
            "ELEICAO2026FLAVIO NANTES BOLSONARO",
            "2026 ELEICAO FLAVIO NANTES BOLSONARO",
            "Propaganda Eleitoral — ELEICAO 2026 FLAVIO NANTES BOLSONARO [PRESIDENTE]",
        ] {
            assert_eq!(matcher.match_disclaimer(disclaimer), by_name, "{disclaimer}");
        }
        assert_eq!(
            matcher.match_disclaimer("ELEICAO 2026 JOAO D'AVILA SENADOR"),
            linked(7, AdvertiserLinkMethod::CandidateName)
        );
    }

    #[test]
    fn not_linked_without_2026_or_with_a_partial_name() {
        let matcher = matcher();
        for disclaimer in [
            "FLAVIO NANTES BOLSONARO",
            "ELEICAO 2022 FLAVIO NANTES BOLSONARO SENADOR",
            "ELEICAO 2026 FLAVIO BOLSONARO PRESIDENTE",
            "ELEICAO 2026 FLAVIO NANTES BOLSONAROS",
            "Governo do Brasil",
        ] {
            assert_eq!(
                matcher.match_disclaimer(disclaimer),
                DisclaimerMatch::NotLinked,
                "{disclaimer}"
            );
        }
    }

    #[test]
    fn the_longest_name_wins() {
        assert_eq!(
            matcher().match_disclaimer("ELEICAO 2026 MARIA DA SILVA SANTOS GOVERNADOR"),
            linked(5, AdvertiserLinkMethod::CandidateName)
        );
    }

    #[test]
    fn homonyms_are_separated_by_office_or_left_out() {
        let matcher = matcher();
        assert_eq!(
            matcher.match_disclaimer("ELEICAO 2026 MARIA DA SILVA DEPUTADA FEDERAL"),
            linked(2, AdvertiserLinkMethod::CandidateNameAndOffice)
        );
        // Two state deputies with the same name, and one with no office written.
        assert_eq!(
            matcher.match_disclaimer("ELEICAO 2026 MARIA DA SILVA DEPUTADO ESTADUAL"),
            DisclaimerMatch::Homonyms
        );
        assert_eq!(
            matcher.match_disclaimer("ELEICAO 2026 MARIA DA SILVA"),
            DisclaimerMatch::Homonyms
        );
    }

    #[test]
    fn names_with_missing_or_extra_spaces_need_an_office_right_after() {
        let matcher = matcher();
        let ignoring_spaces =
            |candidate_id| linked(candidate_id, AdvertiserLinkMethod::CandidateNameIgnoringSpaces);
        assert_eq!(
            matcher.match_disclaimer("Eleição 2026 Omar Jose Abdel Aziz Governador"),
            ignoring_spaces(8)
        );
        assert_eq!(
            matcher.match_disclaimer("eleição2026RaulMarcelodesouzaDeputadoFederal"),
            ignoring_spaces(9)
        );
        assert_eq!(
            matcher.match_disclaimer("ELEICAO 2026 OMAR JOSE ABDEL AZIZ"),
            ignoring_spaces(8)
        );
        // Not an office after the name: could be a longer name we don't know.
        assert_eq!(
            matcher.match_disclaimer("ELEICAO 2026 OMAR JOSE ABDEL AZIZ FILHO GOVERNADOR"),
            DisclaimerMatch::NotLinked
        );
        // Homonyms without spaces: the office decides, as with spaces.
        assert_eq!(
            matcher.match_disclaimer("ELEICAO 2026 MARIADASILVA DEPUTADA FEDERAL"),
            linked(2, AdvertiserLinkMethod::CandidateNameAndOffice)
        );
    }

    #[test]
    fn the_campaign_cnpj_links_even_without_the_name() {
        let matcher = matcher();
        let by_cnpj = linked(6, AdvertiserLinkMethod::CampaignCnpj);
        for disclaimer in [
            "ELEICAO 2026 RICARDO DE REZENDE FERRACO GOVERNADOR CNPJ Nº 68.599.459/0001-97",
            "CNPJ 68.599.459/0001-97 - RICARDO FERRACO",
            "68599459000197",
        ] {
            assert_eq!(matcher.match_disclaimer(disclaimer), by_cnpj, "{disclaimer}");
        }
        // A CNPJ we don't know (a party's) leaves the name rule to decide.
        assert_eq!(
            matcher.match_disclaimer(
                "FEDERAÇÃO CNPJ: 68.546.015/0001-93 ⋅ ELEICAO 2026 FLAVIO NANTES BOLSONARO"
            ),
            linked(1, AdvertiserLinkMethod::CandidateName)
        );
    }

    #[test]
    fn when_cnpj_and_name_disagree_the_cnpj_wins() {
        assert_eq!(
            matcher().match_disclaimer("ELEICAO 2026 FLAVIO NANTES BOLSONARO PRESIDENTE 68.599.459/0001-97"),
            DisclaimerMatch::Linked {
                candidate_id: 6,
                method: AdvertiserLinkMethod::CampaignCnpj,
                name_points_elsewhere: true,
            }
        );
    }

    #[test]
    fn cnpjs_are_read_through_their_punctuation() {
        assert_eq!(cnpjs_in("CNPJ:68.552.869/0001-82 x"), vec!["68552869000182"]);
        // 13 and 15 digits are not CNPJs; "- 68..." starts a new number.
        assert_eq!(cnpjs_in("6855286900018 685528690001820"), Vec::<String>::new());
        assert_eq!(cnpjs_in("SENADOR - 68.306.266/0001-09"), vec!["68306266000109"]);
    }
}
