//! Extracting Instagram usernames from the free text in `DS_URL` (step 4).
//!
//! # What this file does, function by function
//!
//! 1. [`extract`]: one declared value → the usernames in it, or why there are none. Three rules,
//!    from most to least certain; the first that applies decides:
//!    1. [`extract_from_links`]: `instagram.com/<user>` and its variants.
//!       - [`is_a_list_of_networks`]: `INSTAGRAM/FACEBOOK @user` is no link to "facebook".
//!       - [`from_link`]: the path after `instagram.com/` → a username, or why not.
//!    2. [`from_text`]: the word Instagram plus one handle (`INSTAGRAM: @user`).
//!       - [`text_tokens`]: the words left once Instagram and `https://` are removed.
//!       - [`candidate_tokens`]: the `@words`, or the only word left.
//!    3. [`extract_bare_at`]: the whole value is just `@user`.
//!    - [`usernames`]: gathering the usernames found once each, and checking each one
//!      (`gather_usernames`, `clean`).
//! 2. [`Extraction::label`]: the short name of each outcome, for the table and the summary.
//!
//! # The data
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

use usernames::{clean, gather_usernames};

mod usernames;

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

/// The usernames in one declared value, or why there are none.
pub fn extract(declared_value: &str) -> Extraction {
    let lowercase = declared_value.trim().to_lowercase();
    // 1. Links. If any link-like form is present, its verdict is final.
    if let Some(verdict) = extract_from_links(&lowercase) {
        return verdict;
    }
    // 2. Text that names Instagram.
    if INSTAGRAM_WORD.is_match(&lowercase) {
        return from_text(&lowercase);
    }
    // 3. A bare `@handle`.
    extract_bare_at(&lowercase)
}

/// The verdict of the links in the value: the usernames found, else the first rejection,
/// else `NotProfile` for an `ig.me` link. `None`: there is no Instagram link.
fn extract_from_links(lowercase: &str) -> Option<Extraction> {
    let paths = INSTAGRAM_LINK
        .captures_iter(lowercase)
        .filter(|link_match| !is_a_list_of_networks(&link_match[2]))
        .map(|link_match| {
            let subdomain = link_match.get(1).map_or("", |subdomain| subdomain.as_str());
            from_link(subdomain, &link_match[2])
        });
    let (found, rejection) = gather_usernames(paths, UsernameSource::Link);
    if !found.is_empty() {
        return Some(Extraction::Found(found));
    }
    if rejection.is_some() {
        return rejection;
    }
    INSTAGRAM_SHORT_LINK
        .is_match(lowercase)
        .then_some(Extraction::NotProfile)
}

/// "INSTAGRAM/FACEBOOK @user" lists networks; it isn't a link to the profile "facebook".
/// Such a match is skipped, and the text rules read the rest.
fn is_a_list_of_networks(path: &str) -> bool {
    OTHER_NETWORK.is_match(path.split('/').next().unwrap_or(""))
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
    let tokens = text_tokens(lowercase);
    let Some(candidates) = candidate_tokens(&tokens) else {
        return Extraction::NoHandle;
    };
    let (found, invalid) = gather_usernames(candidates.into_iter().map(clean), UsernameSource::Text);
    if found.is_empty() {
        invalid.unwrap_or(Extraction::NoHandle)
    } else {
        Extraction::Found(found)
    }
}

/// The words left once the word Instagram and any `https://` are removed, split at spaces
/// and punctuation.
fn text_tokens(lowercase: &str) -> Vec<String> {
    let without_instagram = INSTAGRAM_WORD.replace_all(lowercase, " ");
    let without_scheme = URL_SCHEME.replace_all(&without_instagram, " ");
    without_scheme
        .split(|character: char| character.is_whitespace() || ":-–—(),;|/*".contains(character))
        // `https://.instagram.@user` leaves `.@user`: trim stray dots and quotes.
        .map(|token| token.trim_start_matches(['.', '\'', '"']))
        .filter(|token| !token.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The `@tokens` if there are any, else the only token; `None` if several words and no `@`.
fn candidate_tokens(tokens: &[String]) -> Option<Vec<&str>> {
    let at_tokens: Vec<&str> = tokens
        .iter()
        .map(String::as_str)
        .filter(|token| token.starts_with('@'))
        .collect();
    if !at_tokens.is_empty() {
        Some(at_tokens)
    } else if let [only_token] = tokens {
        Some(vec![only_token.as_str()])
    } else {
        None
    }
}

/// The whole value is a single `@handle` (also `https://@handle`), and no other network
/// is named (`@user/TIKTOK`).
fn extract_bare_at(lowercase: &str) -> Extraction {
    if OTHER_NETWORK.is_match(lowercase) {
        return Extraction::NotInstagram;
    }
    let without_scheme = URL_SCHEME.replace(lowercase, "");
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

#[cfg(test)]
mod tests;
