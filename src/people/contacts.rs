//! What the Google People API says about contact photos, and the address ->
//! photo URL index built from it. Pure data handling: no network, no disk.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::net::image::checked_url;

/// One page of `people.connections.list` or `otherContacts.list`; only the
/// fields we asked for (`emailAddresses`, `photos`) matter.
#[derive(Deserialize, Default)]
struct Page {
    #[serde(default)]
    connections: Vec<Person>,

    #[serde(default, rename = "otherContacts")]
    other_contacts: Vec<Person>,

    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Deserialize, Default)]
struct Person {
    #[serde(default, rename = "emailAddresses")]
    emails: Vec<Email>,

    #[serde(default)]
    photos: Vec<Photo>,
}

#[derive(Deserialize)]
struct Email {
    value: Option<String>,
}

#[derive(Deserialize)]
struct Photo {
    url: Option<String>,

    /// `true` for the generic silhouette Google shows when there is no photo.
    #[serde(default)]
    default: bool,
}

/// `(address, photo url)` pairs of one page, plus the token of the next one.
pub struct Parsed {
    pub photos: Vec<(String, String)>,
    pub next_page: Option<String>,
}

pub fn parse_page(json: &str) -> Result<Parsed, String> {
    let page: Page = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let mut photos = Vec::new();

    for person in page.connections.iter().chain(&page.other_contacts) {
        // NOTE: default silhouettes and non-https URLs are skipped; the
        // initials avatar is the better fallback.
        let Some(url) = person.photos.iter().filter(|p| !p.default).filter_map(|p| p.url.as_deref()).find(|u| checked_url(u).is_some())
        else {
            continue;
        };

        for email in person.emails.iter().filter_map(|e| e.value.as_deref()) {
            let address = email.trim().to_lowercase();
            if address.contains('@') {
                photos.push((address, url.to_string()));
            }
        }
    }

    Ok(Parsed { photos, next_page: page.next_page_token.filter(|t| !t.is_empty()) })
}

/// Address -> photo URL for one account, as saved on disk.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Index {
    /// Unix seconds of the download.
    pub fetched_at: u64,
    pub photos: HashMap<String, String>,
}

/// The index is downloaded again when older than this.
pub const REFRESH_AFTER_SECS: u64 = 24 * 60 * 60;

impl Index {
    pub fn fresh(&self, now: u64) -> bool {
        // A timestamp in the future counts as stale.
        now.checked_sub(self.fetched_at).is_some_and(|age| age < REFRESH_AFTER_SECS)
    }

    /// Adds pairs without replacing what is there: feed saved contacts first
    /// so they win over "other contacts".
    pub fn absorb(&mut self, pairs: Vec<(String, String)>) {
        for (address, url) in pairs {
            self.photos.entry(address).or_insert(url);
        }
    }
}

#[cfg(test)]
#[path = "contacts_tests.rs"]
mod tests;
