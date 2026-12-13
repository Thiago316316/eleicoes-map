//! Tests of [`super`]: word forms, the marks of a text, term matching and an item's rows.
//!
//! # What this file does, function by function
//!
//! 1. [`folded_forms`]: the forms of a written word, as a sorted list.
//! 2. [`theme_term`]: one term of a theme list.
//! 3. [`example_terms`]: the terms of the phrases test.
//! 4. [`expected_rows_of_example_terms`]: what that test must find.

use super::*;

/// The forms of `word` (folded first).
fn folded_forms(word: &str) -> Vec<String> {
    word_forms::forms_of(&word_forms::words_in(word)[0])
        .into_iter()
        .collect()
}

/// `term` in `themes`, with `bubble`.
fn theme_term(term: &str, themes: &[&str], bubble: &str) -> ThemeTerm {
    ThemeTerm {
        term: term.into(),
        themes: themes.iter().map(|theme| (*theme).to_owned()).collect(),
        bubble: bubble.into(),
        pattern: term_pattern(term),
    }
}

#[test]
fn a_word_matches_its_plural_and_feminine_whichever_form_was_written() {
    for form in ["EVANGELICO", "EVANGELICOS", "EVANGELICA", "EVANGELICAS"] {
        assert!(folded_forms("evangélico").contains(&form.to_owned()), "{form}");
    }
    for form in ["ACAO", "ACOES"] {
        assert!(folded_forms("ações").contains(&form.to_owned()), "{form}");
    }
    for form in ["TRABALHADOR", "TRABALHADORES", "TRABALHADORA", "TRABALHADORAS"] {
        assert!(folded_forms("trabalhadoras").contains(&form.to_owned()), "{form}");
    }
    for (word, form) in [
        ("valores", "VALOR"),
        ("papel", "PAPEIS"),
        ("fuzil", "FUZIS"),
        ("homem", "HOMENS"),
    ] {
        assert!(folded_forms(word).contains(&form.to_owned()), "{word} {form}");
    }
    for (word, form) in [
        ("luzes", "LUZ"),
        ("país", "PAISES"),
        ("cidadão", "CIDADA"),
        ("português", "PORTUGUESA"),
    ] {
        assert!(folded_forms(word).contains(&form.to_owned()), "{word} {form}");
    }
}

#[test]
fn no_derived_or_unrelated_word_is_a_form() {
    // No derived words, and no unrelated words from loose guesses.
    for (word, form) in [
        ("trabalhador", "TRABALHO"),
        ("milei", "MIL"),
        ("mães", "MAO"),
        ("mães", "MAS"),
    ] {
        assert!(!folded_forms(word).contains(&form.to_owned()), "{word} {form}");
    }
    assert!(!folded_forms("casa").contains(&"CASO".to_owned()));
    assert_eq!(folded_forms("8"), vec!["8"]);
}

#[test]
fn hashtags_accounts_and_emojis_are_read_apart_from_words() {
    let text = "Viva! #BrasilAcimaDeTudo #Fé_2026 com @LulaOficial. ana@site.com # @ 🙏🏽🇧🇷✝️ 👨‍👩‍👧 ok";
    assert_eq!(
        text_marks::hashtags_in(text),
        vec!["#brasilacimadetudo", "#fe2026"]
    );
    assert_eq!(text_marks::account_mentions_in(text), vec!["@lulaoficial"]);
    assert_eq!(
        text_marks::emojis_in(text),
        vec!["🙏", "🇧🇷", "✝", "👨\u{200D}👩\u{200D}👧"]
    );
    // A lone half of a flag, then a joiner with nothing after it.
    assert_eq!(text_marks::emojis_in("🇧 a 😀\u{200D}"), vec!["🇧", "😀"]);
    assert!(text_marks::account_mentions_in("@. @_x").contains(&"@_x".to_owned()));
}

#[test]
fn terms_are_words_hashtags_or_emojis() {
    assert_eq!(
        term_pattern("  Salário Mínimo "),
        TermPattern::Words(vec!["SALARIO".into(), "MINIMO".into()])
    );
    assert_eq!(
        term_pattern("#DeusAcimaDeTodos"),
        TermPattern::Hashtag("#deusacimadetodos".into())
    );
    assert_eq!(term_pattern("✝️"), TermPattern::Emoji("✝".into()));
    assert!(term_pattern("#").is_empty() && term_pattern("").is_empty());
    assert!(TermPattern::Words(Vec::new()).is_empty());
}

/// Terms of four themes: a word inside a phrase, two terms with shared forms, a hashtag, an emoji.
fn example_terms() -> Vec<ThemeTerm> {
    vec![
        theme_term("deus", &["religion"], "unlabeled"),
        theme_term("graças a deus", &["religion"], "ambiguous"),
        theme_term("trabalhador", &["workers"], "leftist"),
        theme_term("trabalhadora", &["women"], "leftist"),
        theme_term("salário mínimo", &["workers", "economy"], "populist"),
        theme_term("🙏", &["religion"], "unlabeled"),
        theme_term("#fé", &["religion"], "unlabeled"),
    ]
}

/// The rows [`example_terms`] give for the phrases test, as (kind, element, occurrences).
fn expected_rows_of_example_terms() -> Vec<(ElementKind, &'static str, u32)> {
    vec![
        (ElementKind::Term, "#fé", 1),
        (ElementKind::Term, "deus", 1),
        (ElementKind::Term, "graças a deus", 1),
        (ElementKind::Term, "salário mínimo", 1),
        (ElementKind::Term, "trabalhador", 1),
        (ElementKind::Term, "🙏", 1),
        (ElementKind::Theme, "economy", 1),
        (ElementKind::Theme, "religion", 1),
        (ElementKind::Theme, "workers", 1),
        (ElementKind::Hashtag, "#fe", 1),
        (ElementKind::Emoji, "🙏", 1),
    ]
}

#[test]
fn phrases_win_over_their_words_and_each_text_counts_once() {
    let terms = example_terms();
    let finder = ElementFinder::new(&terms);
    let texts = [
        "Graças a Deus! Deus abençoe as trabalhadoras 🙏🏽 #Fé salários".to_owned(),
        "Graças a Deus! Deus abençoe as trabalhadoras 🙏🏽 #Fé salários".to_owned(),
        "salário mínimo".to_owned(),
    ];
    let rows = finder.item_elements((ItemKind::PoliticalAd, 7), &texts, None);
    let summary: Vec<(ElementKind, &str, u32)> = rows
        .iter()
        .map(|row| (row.element_kind, row.element.as_str(), row.occurrences))
        .collect();
    // `trabalhadoras` matches both terms: the first in the list wins.
    assert_eq!(summary, expected_rows_of_example_terms());
    assert!(
        rows.iter()
            .all(|row| row.item_kind == ItemKind::PoliticalAd && row.item_id == 7)
    );
    let post = finder.item_elements((ItemKind::Post, 8), &[], Some("reel"));
    assert_eq!(post.len(), 1);
    assert_eq!(
        (post[0].element_kind, post[0].element.as_str()),
        (ElementKind::Format, "reel")
    );
}

#[test]
fn an_ignored_phrase_uses_its_words_up_and_counts_nothing() {
    let terms = [
        theme_term("fé", &["religion"], "unlabeled"),
        theme_term("fe brasil", &[], "ignored"),
    ];
    let finder = ElementFinder::new(&terms);
    let rows = finder.item_elements(
        (ItemKind::PoliticalAd, 1),
        &["Federação FE Brasil (PT/PCdoB/PV). Tenho fé!".to_owned()],
        None,
    );
    let summary: Vec<(ElementKind, &str, u32)> = rows
        .iter()
        .map(|row| (row.element_kind, row.element.as_str(), row.occurrences))
        .collect();
    assert_eq!(
        summary,
        vec![(ElementKind::Term, "fé", 1), (ElementKind::Theme, "religion", 1)]
    );
}
