//! Extracting Instagram usernames from the free text in `DS_URL` (step 4).
//!
//! Candidates type this field by hand, so it contains profile links, post links,
//! tracking parameters, typos (`instagran.com`), text like `INSTAGRAM: @handle`,
//! and bare `@handle` values. We return only **validated usernames**, never the
//! raw text (rule from risk #11 in docs/security_risc_to_evaluate.md).
//!
//! Three ways a username is found, from most to least certain ([`UsernameSource`]):
//! 1. `Link`:  `instagram.com/<user>` and variants, e.g. `instagram/<user>`.
//! 2. `Text`:  the word Instagram plus one handle, e.g. `INSTAGRAM: @user`, `user - INSTAGRAM`.
//! 3. `BareAt`: the whole value is just `@user`, with no network named. Probably
//!    Instagram, but it could be TikTok or X. To be confirmed with the API later.

use std::sync::LazyLock;

use regex::Regex;

// `UsernameSource` is part of the usernames table, so it lives in the `tables` crate.
pub use tables::tse::UsernameSource;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handle {
    /// Lowercase: Instagram usernames are case-insensitive.
    pub username: String,
    pub source: UsernameSource,
}

/// The result for one `DS_URL` value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Extraction {
    /// One or more usernames (usually one; duplicates removed).
    Found(Vec<Handle>),
    /// Nothing points to Instagram (Facebook, Linktree, a phone number...).
    NotInstagram,
    /// A link to a post or reel (`/p/<id>`, `/reel/<id>`): no username in it.
    PostLink,
    /// An Instagram link that isn't a profile (`l.instagram.com` redirects,
    /// `ig.me/j/` channel invites, `/explore`, `/accounts`...).
    NotProfile,
    /// Instagram is mentioned but no single handle can be picked out
    /// (`INSTAGRAM`, `INSTAGRAM ALEX BIQUINE`).
    NoHandle,
    /// Something in the place of a username that breaks Instagram's rules,
    /// e.g. accents or hyphens (`gabrielgonçalvesoficial`, `raquel-bps`).
    /// Kept so we can count and review them; never used as a username.
    Invalid(String),
}

impl Extraction {
    /// Short label stored in Parquet and used in the summary.
    pub fn label(&self) -> &'static str {
        match self {
            Extraction::Found(_) => "found",
            Extraction::NotInstagram => "not_instagram",
            Extraction::PostLink => "post_link",
            Extraction::NotProfile => "not_profile",
            Extraction::NoHandle => "no_handle",
            Extraction::Invalid(_) => "invalid",
        }
    }
}

/// `[sub.]instagram[.com[.br]]/<path>`, including the typos seen in the data
/// (`instagran`, `instaram`, `instagram.com./`, `instagram. com/`).
/// Works on lowercase text. The path stops at `?` (tracking params), `#`, a space,
/// or `:` (so a second pasted `https://` link starts a new match).
static INSTAGRAM_LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?:\b([a-z0-9-]+)\.)?\b(?:instagram|instagran|instaram)(?:\.\s*com(?:\.br)?)?\.?/+\s*([^?#\s:]*)",
    )
    .unwrap()
});

/// `ig.me/...` short links: in this data they are channel invites, not profiles.
static INSTAGRAM_SHORT_LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\big\.me/").unwrap());

/// The word Instagram (or `insta`), possibly with `www.` and `.com`, used in text forms.
static INSTAGRAM_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:www\.)?\binsta(?:gram|gran|ram)?\b(?:\.com(?:\.br)?)?").unwrap());

/// Other networks. A bare `@handle` next to one of these isn't Instagram.
static OTHER_NETWORK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"tik\s*tok|tic\s*toc|facebook|youtube|yutube|kwai|threads|twitter|\bx\.com|linkedin|whatsapp")
        .unwrap()
});

/// `https://`, `http:`, `ttps://`, with or without slashes.
static URL_SCHEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"h?t?tps?:/*").unwrap());

/// Instagram's rules: 1–30 characters, letters, digits, `.` and `_` only.
static VALID_USERNAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9._]{1,30}$").unwrap());

/// First path segments that are Instagram pages, not usernames.
const NOT_PROFILE_PATHS: &[&str] = &[
    "explore",
    "accounts",
    "direct",
    "share",
    "s",
    "invites",
    "about",
    "legal",
    "developer",
    "web",
    "challenge",
    "api",
    // instagram.com/channel/<id>: a broadcast channel, not a profile.
    "channel",
];
const POST_PATHS: &[&str] = &["p", "reel", "reels", "tv"];

/// Words that can be left over in text forms but are never a username.
const NOT_USERNAMES: &[&str] = &["instagram", "insta", "https", "http", "www", "com"];

pub fn extract(declared_value: &str) -> Extraction {
    let lowercase = declared_value.trim().to_lowercase();

    // 1. Links. If any link-like form is present, its verdict is final.
    let mut found = Vec::new();
    let mut rejection = None;
    for link_match in INSTAGRAM_LINK.captures_iter(&lowercase) {
        // "INSTAGRAM/FACEBOOK @user" lists networks; it isn't a link to the
        // profile "facebook". Skip it and let the text rules read the rest.
        if OTHER_NETWORK.is_match(link_match[2].split('/').next().unwrap_or("")) {
            continue;
        }
        let subdomain = link_match.get(1).map_or("", |subdomain| subdomain.as_str());
        match from_link(subdomain, &link_match[2]) {
            Ok(username) => push_unique(&mut found, username, UsernameSource::Link),
            Err(reason) => {
                rejection.get_or_insert(reason);
            }
        }
    }
    if !found.is_empty() {
        return Extraction::Found(found);
    }
    if let Some(reason) = rejection {
        return reason;
    }
    if INSTAGRAM_SHORT_LINK.is_match(&lowercase) {
        return Extraction::NotProfile;
    }

    // 2. Text that names Instagram.
    if INSTAGRAM_WORD.is_match(&lowercase) {
        return from_text(&lowercase);
    }

    // 3. The whole value is a single `@handle` (also `https://@handle`),
    //    and no other network is named (`@user/TIKTOK`).
    if OTHER_NETWORK.is_match(&lowercase) {
        return Extraction::NotInstagram;
    }
    let without_scheme = URL_SCHEME.replace(&lowercase, "");
    if let Some(rest) = without_scheme.strip_prefix('@')
        && !rest.contains(char::is_whitespace)
    {
        return match clean(rest) {
            Ok(username) => Extraction::Found(vec![Handle {
                username,
                source: UsernameSource::BareAt,
            }]),
            Err(reason) => reason,
        };
    }
    Extraction::NotInstagram
}

/// Interprets the path after `instagram.com/`.
fn from_link(subdomain: &str, path: &str) -> Result<String, Extraction> {
    // l.instagram.com/?u=... is Instagram's redirect to an outside site.
    if subdomain == "l" {
        return Err(Extraction::NotProfile);
    }
    let mut segments = path.split('/').filter(|segment| !segment.is_empty());
    let Some(first) = segments.next() else {
        return Err(Extraction::NoHandle);
    };
    if POST_PATHS.contains(&first) {
        return Err(Extraction::PostLink);
    }
    if NOT_PROFILE_PATHS.contains(&first) {
        return Err(Extraction::NotProfile);
    }
    // instagram.com/stories/<user>/<id>
    let candidate = if first == "stories" {
        segments.next().ok_or(Extraction::NoHandle)?
    } else {
        first
    };
    clean(candidate)
}

/// Text forms: `INSTAGRAM: @user`, `user - INSTAGRAM`, `user@instagram`,
/// `INSTAGRAM E FACEBOOK: @user`...
///
/// After removing the word Instagram and any `https://`, we take the `@tokens`
/// if there are any. Otherwise we take the text only if exactly one word is
/// left, because `INSTAGRAM ALEX BIQUINE` is a name, not a username.
fn from_text(lowercase: &str) -> Extraction {
    let without_instagram = INSTAGRAM_WORD.replace_all(lowercase, " ");
    let without_scheme = URL_SCHEME.replace_all(&without_instagram, " ");
    let tokens: Vec<&str> = without_scheme
        .split(|character: char| character.is_whitespace() || ":-–—(),;|/*".contains(character))
        // `https://.instagram.@user` leaves `.@user`: trim stray dots and quotes.
        .map(|token| token.trim_start_matches(['.', '\'', '"']))
        .filter(|token| !token.is_empty())
        .collect();

    let at_tokens: Vec<&str> = tokens
        .iter()
        .copied()
        .filter(|token| token.starts_with('@'))
        .collect();
    let candidates = if !at_tokens.is_empty() {
        at_tokens
    } else if tokens.len() == 1 {
        tokens
    } else {
        return Extraction::NoHandle;
    };

    let mut found = Vec::new();
    let mut invalid = None;
    for candidate in candidates {
        match clean(candidate) {
            Ok(username) => push_unique(&mut found, username, UsernameSource::Text),
            Err(reason) => {
                invalid.get_or_insert(reason);
            }
        }
    }
    if found.is_empty() {
        invalid.unwrap_or(Extraction::NoHandle)
    } else {
        Extraction::Found(found)
    }
}

/// Strips `@` and trailing punctuation, then checks Instagram's username rules.
fn clean(token: &str) -> Result<String, Extraction> {
    let cleaned = token
        .trim_start_matches('@')
        // Trailing `.`: Instagram usernames can't end with a period, so in
        // `arthurcostarioboo.` it's the end of a sentence. (To confirm with the API.)
        // `¿` is how the TSE's own conversion garbled some characters.
        .trim_end_matches(|character: char| ".,;:!)/@'\"*¿".contains(character));
    if cleaned.is_empty() || NOT_USERNAMES.contains(&cleaned) {
        return Err(Extraction::NoHandle);
    }
    if !VALID_USERNAME.is_match(cleaned) || cleaned.starts_with('.') || cleaned.contains("..") {
        return Err(Extraction::Invalid(cleaned.to_owned()));
    }
    Ok(cleaned.to_owned())
}

fn push_unique(found: &mut Vec<Handle>, username: String, source: UsernameSource) {
    if !found.iter().any(|handle| handle.username == username) {
        found.push(Handle { username, source });
    }
}

#[cfg(test)]
mod tests {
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
}
