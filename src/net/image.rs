//! Hardened download of one profile picture.
//!
//! The URL usually comes from a server's answer (Google's userinfo, People API
//! or a Gravatar lookup), so none of it is trusted: https only, a named host,
//! redirects only within that host, an image type that is not SVG, a size cap
//! enforced while reading and a magic-number check on the body.
//!
//! NOTE: requests carry no cookies, no referrer and no credentials.

use std::time::Duration;

use reqwest::Url;
use reqwest::redirect::{Attempt, Policy};

/// Photos are a few KiB; anything bigger is not a profile picture.
pub const MAX_BYTES: usize = 1024 * 1024;

const TIMEOUT: Duration = Duration::from_secs(15);

/// Redirects within the image host are followed this many times, then refused.
pub const MAX_HOPS: usize = 3;

/// Why a download produced no picture.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// The host answered 404: there is no picture for this address.
    NotFound,

    /// Anything else; worth retrying later.
    Other(String),
}

impl From<String> for Failure {
    fn from(e: String) -> Self {
        Self::Other(e)
    }
}

impl From<&str> for Failure {
    fn from(e: &str) -> Self {
        Self::Other(e.into())
    }
}

/// Downloads `url` and returns the verified image bytes.
pub async fn fetch(url: Url) -> Result<Vec<u8>, Failure> {
    let client = reqwest::Client::builder()
        .redirect(Policy::custom(follow_same_host))
        .timeout(TIMEOUT)
        .referer(false)
        .build()
        .map_err(|e| e.without_url().to_string())?;
    let mut res = client.get(url).send().await.map_err(|e| e.without_url().to_string())?;

    if res.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(Failure::NotFound);
    }
    if !res.status().is_success() {
        return Err(format!("the image host answered {}", res.status()).into());
    }

    let kind = res.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
    if !is_image_type(kind) {
        return Err(format!("not an image: {kind}").into());
    }
    if res.content_length().is_some_and(|n| n > MAX_BYTES as u64) {
        return Err("the photo is too large".into());
    }

    // WARN: the length header may be absent or wrong, so the cap is enforced while reading.
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|e| e.without_url().to_string())? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err("the photo is too large".into());
        }
        bytes.extend_from_slice(&chunk);
    }

    if !looks_like_image(&bytes) {
        return Err("the body is not a known image format".into());
    }

    Ok(bytes)
}

/// Accepts only plain `https://host/...` URLs: no credentials in the URL and
/// no IP literal, so the answer of the server cannot aim the request at a
/// local service.
pub fn checked_url(raw: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    let named_host = matches!(url.host(), Some(url::Host::Domain(_)));

    (url.scheme() == "https" && named_host && url.username().is_empty() && url.password().is_none()).then_some(url)
}

/// `image/*`, except SVG: it can carry markup and links, and a photo is a bitmap.
pub fn is_image_type(content_type: &str) -> bool {
    let kind = content_type.split(';').next().unwrap_or("").trim().to_ascii_lowercase();

    kind.starts_with("image/") && !kind.contains("svg")
}

/// Redirect policy: only to another https path of the same host.
fn follow_same_host(attempt: Attempt<'_>) -> reqwest::redirect::Action {
    let same = attempt.previous().last().is_some_and(|prev| allows_hop(prev, attempt.url(), attempt.previous().len()));
    if same { attempt.follow() } else { attempt.stop() }
}

/// Whether a redirect from `from` to `to` (after `hops` already) may be followed.
pub fn allows_hop(from: &Url, to: &Url, hops: usize) -> bool {
    hops <= MAX_HOPS && to.scheme() == "https" && from.host_str() == to.host_str() && to.port() == from.port()
}

/// Magic numbers of the formats Google and Gravatar serve (JPEG, PNG, GIF, WebP).
pub fn looks_like_image(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(b"GIF8")
        || (bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
}

#[cfg(test)]
#[path = "image_tests.rs"]
mod tests;
