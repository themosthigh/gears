//! Downloads the contact photo index from the People API.
//!
//! Endpoints (both `GET`, `pageSize=1000`, followed through `nextPageToken`):
//! - `https://people.googleapis.com/v1/people/me/connections?personFields=emailAddresses,photos`
//!   needs `contacts.readonly`: the contacts the user saved.
//! - `https://people.googleapis.com/v1/otherContacts?readMask=emailAddresses,photos`
//!   needs `contacts.other.readonly`: people the user mailed but never saved.
//!
//! NOTE: a full list is fetched at most daily. `syncToken` would only save
//! bandwidth, at the cost of tracking deletions, so it is not used.

use std::time::Duration;

use reqwest::Url;

use super::contacts::{Index, parse_page};

const BASE: &str = "https://people.googleapis.com/v1/";
const PAGE_SIZE: &str = "1000";

/// 40 pages of 1000 contacts; a bound so a misbehaving server cannot keep us looping.
const MAX_PAGES: usize = 40;

/// Builds one page request; `mask` is the field-mask parameter's name, which
/// differs between the two endpoints.
fn page_url(path: &str, mask: &str, page: Option<&str>) -> Url {
    let mut url = Url::parse(BASE).and_then(|b| b.join(path)).expect("a constant URL");
    {
        let mut q = url.query_pairs_mut();
        q.append_pair(mask, "emailAddresses,photos").append_pair("pageSize", PAGE_SIZE);

        if let Some(token) = page {
            q.append_pair("pageToken", token);
        }
    }

    url
}

/// Lists one endpoint completely.
async fn list(client: &reqwest::Client, token: &str, path: &str, mask: &str) -> Result<Vec<(String, String)>, String> {
    let (mut all, mut page) = (Vec::new(), None::<String>);

    for _ in 0..MAX_PAGES {
        let res = client
            .get(page_url(path, mask, page.as_deref()))
            .bearer_auth(token)
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| e.without_url().to_string())?;
        let body = res.text().await.map_err(|e| e.without_url().to_string())?;

        let parsed = parse_page(&body)?;
        all.extend(parsed.photos);

        match parsed.next_page {
            Some(next) => page = Some(next),
            None => break,
        }
    }

    Ok(all)
}

/// Builds the index of one account. One endpoint failing (the user may have
/// ticked only one box on the consent screen) is fine; both failing is not.
pub async fn download(token: &str, now: u64) -> Result<Index, String> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(30)).build().map_err(|e| e.to_string())?;

    let saved = list(&client, token, "people/me/connections", "personFields").await;
    let other = list(&client, token, "otherContacts", "readMask").await;

    if let (Err(a), Err(b)) = (&saved, &other) {
        return Err(format!("{a}; {b}"));
    }

    // Saved contacts first so they win over "other contacts".
    let mut index = Index { fetched_at: now, ..Default::default() };
    index.absorb(saved.unwrap_or_default());
    index.absorb(other.unwrap_or_default());

    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_use_the_documented_parameters() {
        let first = page_url("people/me/connections", "personFields", None);
        assert_eq!(first.host_str(), Some("people.googleapis.com"));
        assert_eq!(first.path(), "/v1/people/me/connections");
        assert_eq!(first.query(), Some("personFields=emailAddresses%2Cphotos&pageSize=1000"));

        let next = page_url("otherContacts", "readMask", Some("a b"));
        assert_eq!(next.path(), "/v1/otherContacts");
        assert_eq!(next.query(), Some("readMask=emailAddresses%2Cphotos&pageSize=1000&pageToken=a+b"));
    }
}
