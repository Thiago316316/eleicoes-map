//! Calling a JSON API over HTTPS with an access token (Meta's Graph API).
//!
//! Same rules as [`crate::download`]: HTTPS only, one allowed host written in the code
//! (#1, #2), no redirects, timeouts and a size limit (#3, #4). And for the token
//! (deployment rule 6):
//! - it travels in the `Authorization` header, **never in the URL**, so it can't end up
//!   in an error message, a log line or a saved file name;
//! - [`AccessToken`] is read only from an environment variable, and printing it with
//!   `{:?}` shows `AccessToken(<hidden>)`.

use std::env;
use std::fmt;

use anyhow::{Context, Result, bail, ensure};

use crate::download;

/// Largest API answer we accept. A Graph API page of 100 ads is well under 1 MB.
pub const MAX_RESPONSE_BYTES: u64 = 50 * 1024 * 1024;

/// A secret token. Only [`AccessToken::from_environment`] makes one, and only
/// [`get_json`] reads its text.
pub struct AccessToken(String);

impl AccessToken {
    /// Reads the token from the environment variable `name`, e.g. set with
    /// `read -rs META_ACCESS_TOKEN && export META_ACCESS_TOKEN` (no echo, not in the history).
    pub fn from_environment(name: &'static str) -> Result<Self> {
        let token = env::var(name).with_context(|| {
            format!("{name} is not set. Run: read -rs {name} && export {name}   (then after running paste the token)")
        })?;
        let token = token.trim().to_owned();
        // Graph API tokens are letters and digits. Anything else (a space, a newline, a
        // quote) means a bad paste, and could also break the header.
        ensure!(
            !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_alphanumeric()),
            "{name} doesn't look like an access token (only letters and digits expected)"
        );
        Ok(Self(token))
    }
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AccessToken(<hidden>)")
    }
}

/// An API answer: the HTTP status, the parsed JSON, and the rate-limit headers.
#[derive(Debug)]
pub struct ApiResponse {
    pub status: u16,
    pub body: serde_json::Value,
    /// Meta's usage headers (`x-app-usage`, `x-business-use-case-usage`): how close we
    /// are to the rate limit, as JSON text. They hold percentages, no secrets.
    pub usage: Vec<(&'static str, String)>,
}

/// Meta's rate-limit headers.
const USAGE_HEADERS: [&str; 3] = ["x-app-usage", "x-business-use-case-usage", "x-ad-account-usage"];

/// `GET url` with the token in the header, and the answer parsed as JSON. Error answers
/// (4xx, 5xx) are returned too, since their JSON says what went wrong; only answers
/// that aren't JSON, redirects and network failures are errors here.
pub fn get_json(allowed_host: &'static str, url: &str, token: &AccessToken) -> Result<ApiResponse> {
    download::check_url(allowed_host, url)?;
    let response = download::agent()
        .get(url)
        .header("Authorization", &format!("Bearer {}", token.0))
        .call()
        // The URL has no secret in it, so it's safe to show.
        .with_context(|| format!("GET {url}"))?;
    let status = response.status().as_u16();
    if (300..=399).contains(&status) {
        let location = download::header(&response, "location").unwrap_or_default();
        bail!("GET {url}: server answered {status} redirect to {location:?}; refusing to follow it");
    }
    let usage = USAGE_HEADERS
        .iter()
        .filter_map(|name| Some((*name, download::header(&response, name)?)))
        .collect();
    let text = response
        .into_body()
        .into_with_config()
        .limit(MAX_RESPONSE_BYTES)
        .read_to_string()
        .with_context(|| format!("reading the answer to GET {url}"))?;
    let body = serde_json::from_str(&text)
        .with_context(|| format!("GET {url}: the answer (HTTP {status}) is not JSON"))?;
    Ok(ApiResponse { status, body, usage })
}

/// Percent-encodes a query parameter value: every byte except `A–Z a–z 0–9 - . _ ~`.
/// Used for everything we put in a URL, including the paging cursor that comes back
/// from the API, so no value can add a parameter or change the path.
pub fn encode_query_value(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_never_shows_when_printed() {
        let token = AccessToken("EAAsecret123".into());
        assert_eq!(format!("{token:?}"), "AccessToken(<hidden>)");
    }

    #[test]
    fn query_values_are_encoded() {
        assert_eq!(encode_query_value("['BR']"), "%5B%27BR%27%5D");
        assert_eq!(encode_query_value("a&b=c d"), "a%26b%3Dc%20d");
        assert_eq!(encode_query_value("QVFIUmx-ab_c.9~"), "QVFIUmx-ab_c.9~");
        assert_eq!(encode_query_value("ç"), "%C3%A7");
    }

    #[test]
    fn other_hosts_and_plain_http_are_refused() {
        let token = AccessToken("abc".into());
        for url in [
            "http://graph.facebook.com/v27.0/ads_archive",
            "https://evil.example/v27.0/ads_archive",
            "https://graph.facebook.com:8443/v27.0/ads_archive",
        ] {
            assert!(get_json("graph.facebook.com", url, &token).is_err(), "{url}");
        }
    }
}
