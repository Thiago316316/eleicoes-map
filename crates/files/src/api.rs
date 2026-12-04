//! Calling a JSON API over HTTPS, with an access token (Meta's Graph API) or without (IBGE).
//!
//! # What this file does, function by function
//!
//! 1. [`AccessToken::from_environment`]: reads a token from an environment variable and checks
//!    it looks like one. Its `Debug` prints `AccessToken(<hidden>)`.
//! 2. [`get_json`] (with a token) and [`get_public_json`] (without): `GET` one JSON answer.
//!    - [`request_json`]: the request shared by both.
//!      - [`download::check_url`], [`download::agent`]: the same host and client rules as downloads.
//!      - [`download::redirect_error`]: a redirect is refused, saying where it pointed.
//!      - [`read_usage_headers`]: Meta's rate-limit headers of the answer.
//!      - [`read_json_body`]: the body, at most [`MAX_RESPONSE_BYTES`], parsed as JSON.
//! 3. [`GraphError::in_answer`]: the Graph API error in an answer, if it is one.
//!    - [`GraphError::is_rate_limit`]: whether it means "wait and run again".
//! 4. [`refuse_tokens`]: the last check before saving an answer: no text carrying a token.
//! 5. [`encode_query_value`]: percent-encodes a value put in a URL.
//!
//! # Rules
//!
//! Same as [`crate::download`]: HTTPS only, one allowed host written in the code (#1, #2), no
//! redirects, timeouts and a size limit (#3, #4). And for the token (deployment rule 6):
//! - it travels in the `Authorization` header, **never in the URL**, so it can't end up
//!   in an error message, a log line or a saved file name;
//! - [`AccessToken`] is read only from an environment variable, and printing it with
//!   `{:?}` shows `AccessToken(<hidden>)`.

use std::env;
use std::fmt;

use anyhow::{Context, Result, bail, ensure};

use ureq::Body;
use ureq::http::Response;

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
    request_json(allowed_host, url, Some(token))
}

/// Same as [`get_json`] for a public API that needs no token (the IBGE's tables API), with
/// the same checks: that host only, HTTPS, no redirects, timeouts, [`MAX_RESPONSE_BYTES`].
pub fn get_public_json(allowed_host: &'static str, url: &str) -> Result<ApiResponse> {
    request_json(allowed_host, url, None)
}

/// `GET url` (with the token in the `Authorization` header, if there is one), answer parsed.
fn request_json(allowed_host: &'static str, url: &str, token: Option<&AccessToken>) -> Result<ApiResponse> {
    download::check_url(allowed_host, url)?;
    let mut request = download::agent().get(url);
    if let Some(token) = token {
        request = request.header("Authorization", &format!("Bearer {}", token.0));
    }
    let response = request
        .call()
        // The URL has no secret in it, so it's safe to show.
        .with_context(|| format!("GET {url}"))?;
    let status = response.status().as_u16();
    if (300..=399).contains(&status) {
        return Err(download::redirect_error(url, status, &response));
    }
    let usage = read_usage_headers(&response);
    let body = read_json_body(url, status, response)?;
    Ok(ApiResponse { status, body, usage })
}

/// The [`USAGE_HEADERS`] the answer has, with their text.
fn read_usage_headers(response: &Response<Body>) -> Vec<(&'static str, String)> {
    USAGE_HEADERS
        .iter()
        .filter_map(|name| Some((*name, download::header(response, name)?)))
        .collect()
}

/// The body (at most [`MAX_RESPONSE_BYTES`]) parsed as JSON; not JSON stops the run.
fn read_json_body(url: &str, status: u16, response: Response<Body>) -> Result<serde_json::Value> {
    let text = response
        .into_body()
        .into_with_config()
        .limit(MAX_RESPONSE_BYTES)
        .read_to_string()
        .with_context(|| format!("reading the answer to GET {url}"))?;
    serde_json::from_str(&text).with_context(|| format!("GET {url}: the answer (HTTP {status}) is not JSON"))
}

/// An error answer from the Graph API: `{"error": {"code": 10, "error_subcode": ..., "message": ...}}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphError {
    pub code: i64,
    pub subcode: i64,
    pub message: String,
}

impl GraphError {
    /// The error in an answer, if it is one.
    pub fn in_answer(body: &serde_json::Value) -> Option<Self> {
        let error = body.get("error")?;
        let number = |name: &str| {
            error
                .get(name)
                .and_then(serde_json::Value::as_i64)
                .unwrap_or_default()
        };
        Some(Self {
            code: number("code"),
            subcode: number("error_subcode"),
            message: error
                .get("message")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        })
    }

    /// A rate limit (codes 4, 17, 32, 613): wait and run again.
    pub fn is_rate_limit(&self) -> bool {
        matches!(self.code, 4 | 17 | 32 | 613)
    }
}

impl fmt::Display for GraphError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Graph API error code {}, subcode {}: {}",
            self.code, self.subcode, self.message
        )
    }
}

/// The last check before saving an answer: no text that looks like it carries a token
/// (a `paging.next` or `ad_snapshot_url` URL). Deployment rule 6.
pub fn refuse_tokens(text: &str) -> Result<()> {
    if text.contains("access_token") {
        bail!("an answer contains `access_token` (a URL with our token?); nothing saved");
    }
    Ok(())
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
    fn graph_errors_are_read_and_tokens_refused() {
        let body =
            serde_json::json!({"error": {"message": "(#10) no", "code": 10, "type": "OAuthException"}});
        let error = GraphError::in_answer(&body).unwrap();
        assert_eq!((error.code, error.subcode, error.is_rate_limit()), (10, 0, false));
        assert!(GraphError::in_answer(&serde_json::json!({"data": []})).is_none());
        assert!(refuse_tokens("https://x/?access_token=EAA").is_err());
        assert!(refuse_tokens(r#"{"data": []}"#).is_ok());
    }

    #[test]
    fn query_values_are_encoded() {
        assert_eq!(encode_query_value("['BR']"), "%5B%27BR%27%5D");
        assert_eq!(encode_query_value("a&b=c d"), "a%26b%3Dc%20d");
        assert_eq!(encode_query_value("QVFIUmx-ab_c.9~"), "QVFIUmx-ab_c.9~");
        assert_eq!(encode_query_value("ç"), "%C3%A7");
    }

    #[test]
    fn a_missing_token_says_how_to_set_it() {
        let error = AccessToken::from_environment("ELEICOES_MAP_TOKEN_NEVER_SET_IN_TESTS").unwrap_err();
        assert!(error.to_string().contains("read -rs"), "{error}");
    }

    #[test]
    fn usage_headers_and_json_bodies_are_read() {
        let answer = |headers: &[(&str, &str)], body: &str| {
            let mut builder = Response::builder().status(200);
            for (name, value) in headers {
                builder = builder.header(*name, *value);
            }
            builder
                .body(Body::builder().data(body.as_bytes().to_vec()))
                .unwrap()
        };
        let response = answer(&[("x-app-usage", r#"{"call_count":9}"#), ("etag", "x")], "{}");
        assert_eq!(
            read_usage_headers(&response),
            [("x-app-usage", r#"{"call_count":9}"#.to_owned())]
        );
        let url = "https://graph.facebook.com/v27.0/ads_archive";
        let body = read_json_body(url, 200, answer(&[], r#"{"data": [1]}"#)).unwrap();
        assert_eq!(body["data"][0], 1);
        assert!(read_json_body(url, 500, answer(&[], "<html>down</html>")).is_err());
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
        assert!(get_public_json("servicodados.ibge.gov.br", "http://servicodados.ibge.gov.br/x").is_err());
    }
}
