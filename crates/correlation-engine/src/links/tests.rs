//! Tests of [`super`]: own ads by disclaimer and by page, and which name search hits are mentions.
//!
//! # What this file does, function by function
//!
//! 1. [`ad_on_page`]: one ad's link facts.
//! 2. [`hit`]: one name search hit.
//! 3. [`words`]: a text as the normalized words [`VisibleAdText`] holds.
//! 4. [`page`], [`owned`] and [`summary_of`]: a page link, an own ad, and a mention in short.
//! 5. [`own_ads_of_lula_deputy_and_cadu`]: the own ads the mention test starts from.
//! 6. [`visible_texts_of_ads_2_to_5`]: what can be read of the mention test's ads.

use super::*;

const LULA: u64 = 1;
const CADU_DE_LULA: u64 = 2;
const DEPUTY: u64 = 3;

/// An ad on `page_id`, linked by its disclaimer to `disclaimer_candidate` if given.
fn ad_on_page(ad_id: u64, page_id: u64, disclaimer_candidate: Option<u64>) -> AdLinkFacts {
    AdLinkFacts {
        ad_id,
        page_id,
        disclaimer_link: disclaimer_candidate
            .map(|candidate_id| (candidate_id, AdvertiserLinkMethod::CandidateName)),
    }
}

/// `ad_id` found by searching `search_terms`, the name of `candidate_id`.
fn hit(ad_id: u64, candidate_id: u64, search_terms: &str) -> AdNameSearchResult {
    AdNameSearchResult {
        ad_id,
        candidate_id,
        search_terms: search_terms.into(),
    }
}

/// The text's normalized words.
fn words(text: &str) -> Vec<String> {
    tables::name_text::normalize(text)
        .split(' ')
        .map(str::to_owned)
        .collect()
}

/// `page_id` linked by the Report to `candidate_id`.
const fn page(page_id: u64, candidate_id: u64) -> AdvertiserPage {
    AdvertiserPage {
        page_id,
        candidate_id,
    }
}

/// `ad_id` is `candidate_id`'s own, linked by `link_method`.
const fn owned(ad_id: u64, candidate_id: u64, link_method: OwnAdLinkMethod) -> CandidateOwnAd {
    CandidateOwnAd {
        ad_id,
        candidate_id,
        link_method,
    }
}

/// A mention's ad, candidate, other candidate and whether the name is in the text.
const fn summary_of(found_mention: &CandidateMention) -> (u64, u64, Option<u64>, bool) {
    (
        found_mention.ad_id,
        found_mention.candidate_id,
        found_mention.by_candidate_id,
        found_mention.name_in_text,
    )
}

#[test]
fn the_disclaimer_links_first_then_a_page_of_one_candidate() {
    let pages = [
        page(10, LULA),
        page(10, LULA),
        // Page 20 is shared by two candidates.
        page(20, LULA),
        page(20, DEPUTY),
    ];
    let ads = [
        ad_on_page(3, 20, Some(DEPUTY)),
        ad_on_page(1, 10, None),
        ad_on_page(2, 20, None),
        ad_on_page(4, 99, None),
        ad_on_page(1, 10, None),
    ];
    let found_own_ads = own_ads(&ads, &pages);
    assert_eq!(
        found_own_ads,
        vec![
            owned(1, LULA, OwnAdLinkMethod::OwnPage),
            owned(3, DEPUTY, OwnAdLinkMethod::CandidateName),
        ]
    );
}

/// Ad 1 is Lula's, 2 a deputy's, 3 Cadu's.
fn own_ads_of_lula_deputy_and_cadu() -> [CandidateOwnAd; 3] {
    [
        owned(1, LULA, OwnAdLinkMethod::CampaignCnpj),
        owned(2, DEPUTY, OwnAdLinkMethod::OwnPage),
        owned(3, CADU_DE_LULA, OwnAdLinkMethod::CandidateName),
    ]
}

/// 2 names Lula; 3 only Cadu de Lula; 4 both; 5 shows no name.
fn visible_texts_of_ads_2_to_5() -> HashMap<u64, VisibleAdText> {
    HashMap::from([
        (
            2,
            VisibleAdText::new(&["Vote com Lula!".into()], "Deputado", None),
        ),
        (
            3,
            VisibleAdText::new(
                &["Cadu de Lula 13".into()],
                "Cadu",
                Some("ELEICAO 2026 CADU DE LULA"),
            ),
        ),
        (
            4,
            VisibleAdText::new(&["Cadu de Lula e Lula juntos".into()], "Página", None),
        ),
        (5, VisibleAdText::new(&[], "Página", None)),
    ])
}

#[test]
fn a_hit_is_a_mention_unless_own_or_only_inside_another_name() {
    let ballot_names = ["LULA", "CADU DE LULA", "Lula da Fonte", "ANA"].map(String::from);
    let own = own_ads_of_lula_deputy_and_cadu();
    let visible_texts = visible_texts_of_ads_2_to_5();
    let hits = [
        hit(4, LULA, "LULA"),
        hit(1, LULA, "LULA"),
        hit(2, LULA, "LULA"),
        hit(3, LULA, "LULA"),
        hit(3, CADU_DE_LULA, "CADU DE LULA"),
        hit(5, LULA, "LULA"),
        hit(6, LULA, "LULA"),
    ];
    let found = mentions(&hits, &own, &visible_texts, &ballot_names);
    let summary: Vec<(u64, u64, Option<u64>, bool)> = found.iter().map(summary_of).collect();
    // 1: Lula's own ad. 3: Cadu's own ad, and for LULA the name shows only inside CADU DE LULA.
    // 5 and 6: the name shows nowhere (image, video; 6 has no row in `ads`): kept, not in text.
    assert_eq!(
        summary,
        vec![
            (2, LULA, Some(DEPUTY), true),
            (4, LULA, None, true),
            (5, LULA, None, false),
            (6, LULA, None, false),
        ]
    );
    assert_eq!(found[0].search_terms, "LULA");
}

#[test]
fn names_are_whole_words_with_accents_and_case_folded() {
    let ballot_names = ["LULA", "LULA DA FONTE", "LULAÇO", "CARLOS LULA", "lula"].map(String::from);
    assert_eq!(
        name_sighting::longer_ballot_names("LULA", &ballot_names),
        vec![words("CARLOS LULA"), words("LULA DA FONTE")]
    );
    let longer = name_sighting::longer_ballot_names("LULA", &ballot_names);
    let in_page_name = VisibleAdText::new(&["Lulaço na praça".into()], "Amigos de Lula", None);
    let sighting = name_sighting::name_sighting("LULA", &longer, &in_page_name);
    assert!(sighting.anywhere && !sighting.in_texts && sighting.in_page_names);
    // Each text on its own: "CARLOS" ends one text and "LULA" starts the next.
    let split = VisibleAdText::new(&["Carlos".into(), "Lula da Fonte".into()], "Página", None);
    assert!(!name_sighting::name_sighting("CARLOS LULA", &[], &split).anywhere);
    assert!(name_sighting::name_sighting("LULA", &longer, &split).only_inside_longer_names());
    assert!(!name_sighting::name_sighting("", &longer, &split).anywhere);
}
