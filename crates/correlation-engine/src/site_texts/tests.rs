//! Tests of `site_texts.rs`: each private part removed, what must stay, the spaces, the cut.

use super::*;

#[test]
fn links_e_mails_and_mentions_are_removed() {
    let text = "Veja https://x.com/a?b=1 e www.lula.com.br, bit.ly/abc, lula.com.br/doe. \
                Escreva para contato@lula.com.br ou fale com @joao.silva_2.";
    assert_eq!(
        site_text(text).unwrap(),
        "Veja e , , . Escreva para ou fale com ."
    );
}

#[test]
fn phone_numbers_are_removed() {
    for phone in [
        "(11) 98765-4321",
        "(61)3333-4444",
        "(81) 9.8722-0100",
        "11 9 8765-4321",
        "+55 11 98765-4321",
        "+5511987654321",
        "11 98765-4321",
        "98765-4321",
        "3333-4444",
        "0800 123 4567",
        "11987654321",
    ] {
        assert_eq!(
            site_text(&format!("Ligue {phone} hoje")).unwrap(),
            "Ligue hoje",
            "{phone}"
        );
    }
}

#[test]
fn years_money_and_short_numbers_stay() {
    let text =
        "Mandato 2023-2026: R$ 1.500.000 para 40 mil famílias em 2026, lei 14.133, CNPJ 12.345.678/0001-90";
    assert_eq!(site_text(text).unwrap(), text);
}

#[test]
fn spaces_are_tidied_and_an_empty_text_is_none() {
    assert_eq!(
        site_text("  Oi   @ana \n\n\n\n  tudo\tbem? \n").unwrap(),
        "Oi\n\ntudo bem?"
    );
    assert_eq!(site_text(" @ana https://x.com "), None);
}

#[test]
fn a_long_text_is_cut_at_a_space_with_an_ellipsis() {
    let text = "palavra ".repeat(50);
    let cut = site_text(&text).unwrap();
    assert!(cut.chars().count() <= CUT_LENGTH, "{}", cut.chars().count());
    assert!(cut.ends_with("palavra…"), "{cut}");
    let without_spaces = "á".repeat(400);
    assert_eq!(
        cut_text(&without_spaces),
        format!("{}…", "á".repeat(CUT_LENGTH - 1))
    );
    assert_eq!(cut_text(&"b".repeat(CUT_LENGTH)), "b".repeat(CUT_LENGTH));
}
