//! Tests of [`super::DisclaimerMatcher`]: which disclaimers link to which candidate, and how.
//!
//! # What this file does, function by function
//!
//! 1. [`candidate`]: one candidate for the matcher.
//! 2. [`matcher`]: a matcher over a few candidates, homonyms included.
//! 3. [`linked`]: the match that links one candidate by one method.

use super::*;

fn candidate(candidate_id: u64, full_name: &str, office_code: u8, cnpj: Option<&str>) -> CampaignCandidate {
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
        matcher.match_disclaimer("FEDERAÇÃO CNPJ: 68.546.015/0001-93 ⋅ ELEICAO 2026 FLAVIO NANTES BOLSONARO"),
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
