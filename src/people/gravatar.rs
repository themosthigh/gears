//! Gravatar lookups: the URL for an address and the cache of misses.
//!
//! Privacy: the only thing sent is the SHA-256 of the address (never the
//! address itself), with no cookies and no referrer. It still tells that
//! server which senders the user reads, which is why the switch is opt-in.

use std::collections::HashMap;

use reqwest::Url;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Edge length requested; enough for a 32px avatar on a 2x display.
const PIXELS: u32 = 96;

/// A "no photo" answer is trusted for a week.
pub const MISS_TTL_SECS: u64 = 7 * 24 * 60 * 60;

/// Lowercase hex SHA-256 of the trimmed, lowercased address (Gravatar's
/// current hash; no MD5).
pub fn address_hash(address: &str) -> String {
    Sha256::digest(address.trim().to_lowercase().as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// `d=404` makes Gravatar answer 404 for unknown addresses instead of serving
/// its own placeholder, so the initials avatar stays in charge.
pub fn avatar_url(address: &str) -> Url {
    let mut url = Url::parse("https://gravatar.com/avatar/").expect("a constant URL");
    url.path_segments_mut().expect("https has segments").pop_if_empty().push(&address_hash(address));
    url.query_pairs_mut().append_pair("s", &PIXELS.to_string()).append_pair("d", "404");

    url
}

/// Only things that look like a mailbox are worth a request.
pub fn worth_asking(address: &str) -> bool {
    let (local, domain) = address.split_once('@').unwrap_or(("", ""));

    !local.is_empty() && domain.contains('.') && address.len() <= 254 && !address.contains(char::is_whitespace)
}

/// Hash -> unix seconds of the 404, kept on disk so each address is asked
/// about once a week at most. Keyed by the hash so no address is stored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Misses {
    entries: HashMap<String, u64>,
}

impl Misses {
    pub fn is_missing(&self, address: &str, now: u64) -> bool {
        self.entries.get(&address_hash(address)).is_some_and(|at| now.saturating_sub(*at) < MISS_TTL_SECS)
    }

    pub fn record(&mut self, address: &str, now: u64) {
        self.entries.insert(address_hash(address), now);
        self.entries.retain(|_, at| now.saturating_sub(*at) < MISS_TTL_SECS);
    }
}

#[cfg(test)]
#[path = "gravatar_tests.rs"]
mod tests;
