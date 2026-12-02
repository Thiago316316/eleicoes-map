//! Tests of [`super::extract`]: every input is a real 2026 `DS_URL` value (some shortened).
//!
//! # What this file does, function by function
//!
//! 1. [`found_one`]: the extraction of exactly one username, from one source.

use super::*;
use Extraction::*;

fn found_one(username: &str, source: UsernameSource) -> Extraction {
    Found(vec![Handle {
        username: username.into(),
        source,
    }])
}

/// Every input below is a real 2026 `DS_URL` value (some shortened).
#[test]
fn profile_links() {
    let link = |username| found_one(username, UsernameSource::Link);
    assert_eq!(
        extract("HTTPS://WWW.INSTAGRAM.COM/BOLSONARODOMT/#"),
        link("bolsonarodomt")
    );
    assert_eq!(
        extract("https://www.instagram.com/stories/leaosargentopm"),
        link("leaosargentopm")
    );
    assert_eq!(
        extract("HTTPS://WWW.INSTAGRAM.COM/STORIES/ROGERIORAMOS007/3876846400281856936?UT"),
        link("rogerioramos007")
    );
    assert_eq!(
        extract("HTTPS://WWW.INSTAGRAM.COM/WILLIAMVIEIRAPT/REELS/"),
        link("williamvieirapt")
    );
}

/// Links with tracking parameters, a `.com.br`, an `@` in the path, a broken scheme.
#[test]
fn profile_links_with_extras() {
    let link = |username| found_one(username, UsernameSource::Link);
    assert_eq!(
        extract("HTTPS://WWW.INSTAGRAM.COM/PAULOGAYA_/P/DWGOINHJYRO/"),
        link("paulogaya_")
    );
    assert_eq!(
        extract("INSTA - HTTPS://WWW.INSTAGRAM.COM/CLEITONXAVIERPC?IGSH=MTA4M2NWDXDMD3IXCQ=="),
        link("cleitonxavierpc")
    );
    assert_eq!(
        extract("WWW.INSTAGRAM.COM.BR/@ARSILVARODRIGUES.OFICIAL"),
        link("arsilvarodrigues.oficial")
    );
    assert_eq!(
        extract("TTPS://WWW.INSTAGRAM.COM/ANA_SILVA?igsh=abc"),
        link("ana_silva")
    );
    assert_eq!(extract("HTTPS:WWW.INSTAGRAM.COM/ANA_SILVA"), link("ana_silva"));
}

#[test]
fn typo_hosts_and_text_paths() {
    let link = |username| found_one(username, UsernameSource::Link);
    assert_eq!(
        extract("HTTPS://WWW.INSTAGRAN.COM/RONALDOFERNANDEZ8"),
        link("ronaldofernandez8")
    );
    assert_eq!(
        extract("https://www.instaram.com/ribeiroodilon.ms"),
        link("ribeiroodilon.ms")
    );
    assert_eq!(extract("WWW.INSTAGRAN/EVALDOLOBATODF"), link("evaldolobatodf"));
    assert_eq!(extract("INSTAGRAM/SUZANACARVALHO10"), link("suzanacarvalho10"));
    assert_eq!(
        extract("INSTAGRAM/ RLUCIANOMARQUESROSA"),
        link("rlucianomarquesrosa")
    );
    assert_eq!(
        extract("https://www.instagram.com./chicovieiramg/"),
        link("chicovieiramg")
    );
    assert_eq!(
        extract("HTTPS://WWW.INSTAGRAM. COM/PROFTEREZINHAPT/"),
        link("profterezinhapt")
    );
}

#[test]
fn several_links_in_one_value() {
    // The same profile pasted twice counts once.
    assert_eq!(
        extract("HTTPS://WWW.INSTAGRAM.COM/ANA//WWW.INSTAGRAM.COM/ANA?IGSH=X"),
        found_one("ana", UsernameSource::Link)
    );
    assert_eq!(
        extract("HTTPS://WWW.INSTAGRAM.COM/TOMEMEUAMIGO/ HTTPS://WWW.FACEBOOK.COM/SHARE/1BS9H9RLB"),
        found_one("tomemeuamigo", UsernameSource::Link)
    );
    // A first broken link followed by a good one.
    assert_eq!(
        extract("HTTPS://WWW.INSTAGRAM.COM/HTTPS://WWW.INSTAGRAM.COM/KLEBER"),
        found_one("kleber", UsernameSource::Link)
    );
}

#[test]
fn text_forms() {
    let text = |username| found_one(username, UsernameSource::Text);
    assert_eq!(extract("INSTAGRAM: @DRALUCILENEDF"), text("dralucilenedf"));
    assert_eq!(extract("enfermeirabazan17@instagram"), text("enfermeirabazan17"));
    assert_eq!(extract("INSTAGRAM@LILIABATISTANAILS"), text("liliabatistanails"));
    assert_eq!(extract("@NINA_IMPORT  -  INSTAGRAM"), text("nina_import"));
    assert_eq!(
        extract("RENATOCOELHOCUNHA13 - INSTAGRAM"),
        text("renatocoelhocunha13")
    );
    assert_eq!(extract("INSTAGRAM: ADAO_PEREIRA55/"), text("adao_pereira55"));
    assert_eq!(
        extract("INSTAGRAM E FACEBOOK:  @DAVIDAVINOFILHO"),
        text("davidavinofilho")
    );
    assert_eq!(
        extract("instagram:HTTPS:// @marceloheringer"),
        text("marceloheringer")
    );
}

#[test]
fn text_forms_with_short_words_and_other_networks() {
    let text = |username| found_one(username, UsernameSource::Text);
    assert_eq!(extract("INSTA: @MICHELSCHLEMPER"), text("michelschlemper"));
    assert_eq!(
        extract("@ELAINEMARINSOFICIAL (INSTA)"),
        text("elainemarinsoficial")
    );
    assert_eq!(
        extract("HTTPS://.INSTAGRAM.@LUCINHAGARCIAF"),
        text("lucinhagarciaf")
    );
    // Found with DuckDB: these gave the "username" `facebook`.
    assert_eq!(extract("INSTAGRAM/FACEBOOK @BETO.LELIS"), text("beto.lelis"));
    assert_eq!(
        extract("@CYROGARCIA16/INSTAGRAN/FACEBOOK/TIKTOK"),
        text("cyrogarcia16")
    );
    assert_eq!(extract("INSTAGRAM/FACEBOOK: LACERDA ARRAIAL"), NoHandle);
}

#[test]
fn bare_at_handles() {
    assert_eq!(
        extract("@GRACI.FAUNASILVESTRE"),
        found_one("graci.faunasilvestre", UsernameSource::BareAt)
    );
    assert_eq!(
        extract("HTTPS://@GAROTINHO_OFICIAL"),
        found_one("garotinho_oficial", UsernameSource::BareAt)
    );
    assert_eq!(extract("@VAGNERGASTAO/TIKTOK"), NotInstagram);
    assert_eq!(extract("@FMCAJU/FACEBOOK"), NotInstagram);
    assert_eq!(extract("HTTPS://WWW.TIKTOK.COM/@ERIKSILVA1703"), NotInstagram);
    assert_eq!(
        extract("HTTPS://WWW.THREADS.COM/@GABRIELROSSI1?XMT=AQG0B"),
        NotInstagram
    );
    // Another network is named: not Instagram.
    assert_eq!(extract("@_ADELINORIBEIRO - TIKTOK"), NotInstagram);
    // A name with a space, no network: can't tell.
    assert_eq!(extract("@ANDREY DO POVO"), NotInstagram);
}

#[test]
fn links_without_a_username() {
    assert_eq!(extract("HTTPS://WWW.INSTAGRAM.COM/P/DXZJQ3RIKXU/"), PostLink);
    assert_eq!(
        extract("https://www.instagram.com/reel/Db8MqTgAH6t/?igsh=c2Z"),
        PostLink
    );
    assert_eq!(
        extract("https://l.instagram.com/?u=https%3A%2F%2Flinktr.ee%2Ftenentemelo"),
        NotProfile
    );
    assert_eq!(extract("https://ig.me/j/Aba3ICkB5cb-62Fl/"), NotProfile);
    // Found with DuckDB: 32 candidates had the "username" `channel`.
    assert_eq!(
        extract("https://www.instagram.com/channel/AbYtWFVC8MdyWEzN/"),
        NotProfile
    );
    assert_eq!(extract("INSTAGRAM"), NoHandle);
    assert_eq!(extract("INSTAGRAM ALEX BIQUINE"), NoHandle);
    assert_eq!(extract("INSTAGRAM - GATTO DE BOTAS DO SAMU"), NoHandle);
}

#[test]
fn invalid_usernames_are_reported_not_guessed() {
    assert_eq!(
        extract("INSTAGRAM:  ALINEBORGESSERTÃO"),
        Invalid("alineborgessertão".into())
    );
    assert_eq!(
        extract("https://www.instagram.com/raquel-bps"),
        Invalid("raquel-bps".into())
    );
    assert_eq!(
        extract("https://www.instagram.com/adv,sidney"),
        Invalid("adv,sidney".into())
    );
}

#[test]
fn trailing_punctuation_is_removed() {
    assert_eq!(
        extract("https://www.instagram.com/alexisfonteyne30,"),
        found_one("alexisfonteyne30", UsernameSource::Link)
    );
    assert_eq!(
        extract("https://www.instagram.com/policialleticiaassis)"),
        found_one("policialleticiaassis", UsernameSource::Link)
    );
    assert_eq!(
        extract("https://www.instagram.com/gedeon.gomes."),
        found_one("gedeon.gomes", UsernameSource::Link)
    );
    assert_eq!(
        extract("* INSTAGRAM: @CORONELFERNANDAMT     * INSTAGRAM.COM/CORONELFERNANDAMT¿"),
        found_one("coronelfernandamt", UsernameSource::Link)
    );
}

#[test]
fn other_sites_are_not_instagram() {
    // `utm_source=ig` is a tracking tag on links *from* Instagram to other sites.
    assert_eq!(
        extract("HTTPS://LINKTR.EE/RICARDO_BARROS?UTM_SOURCE=IG&UTM_MEDIUM=SOCIAL"),
        NotInstagram
    );
    assert_eq!(extract("HTTPS://WWW.FACEBOOK.COM/CHARLESSANTOSMG"), NotInstagram);
    assert_eq!(extract("NÃO POSSUI"), NotInstagram);
    assert_eq!(extract("WHATSAPP 01 ¿ (44) 99131-5100"), NotInstagram);
}
