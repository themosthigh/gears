//! The account's own Google profile photo, for the account avatar.
//!
//! Privacy: the photo URL comes from the OpenID `userinfo` endpoint, asked
//! with the account's own access token. The picture itself is fetched from
//! Google's image host *without* the token. Nothing here talks to a third party.
//!
//! NOTE: needs no new scope. `userinfo` returns `picture` under the `profile`
//! scope that [`super::SCOPES`] already requests, so existing users do not have
//! to consent again. If a token predates `profile`, the field is simply absent
//! and the caller falls back to the initials avatar.

use secrecy::ExposeSecret;

use super::photo_cache as cache;
use super::{Account, access_token, profile};
use crate::net::image;

/// The photo of `account`: the saved copy while it is fresh, otherwise a new
/// download (the stale copy still serves when the network fails). `None` when
/// there is no photo; the UI then keeps the initials avatar.
pub async fn load(account: &Account) -> Option<Vec<u8>> {
    let dir = cache::dir();
    let saved = cache::read(&dir, &account.email);
    if let Some(saved) = saved.as_ref().filter(|s| s.fresh) {
        return Some(saved.bytes.clone());
    }

    match download(account).await {
        Ok(Some(bytes)) => {
            if let Err(e) = cache::write(&dir, &account.email, &bytes) {
                tracing::debug!(error = %e, "could not save the profile photo");
            }
            Some(bytes)
        }
        // The account has no photo (any more): drop the saved one too.
        Ok(None) => {
            cache::remove(&dir, &account.email);
            None
        }
        Err(e) => {
            tracing::debug!(error = %e, "could not fetch the profile photo");
            saved.map(|s| s.bytes)
        }
    }
}

/// Deletes the saved photo of a removed account.
pub fn forget(account: &Account) {
    cache::remove(&cache::dir(), &account.email);
}

async fn download(account: &Account) -> Result<Option<Vec<u8>>, String> {
    // NOTE: silent: a missing or revoked grant fails here instead of opening a browser.
    let token = access_token(account).await.map_err(|e| e.to_string())?;
    let Some(raw) = profile::picture_url(token.expose_secret()).await.map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let url = image::checked_url(&raw).ok_or("the photo URL is not a plain https URL")?;

    match image::fetch(url).await {
        Ok(bytes) => Ok(Some(bytes)),
        Err(image::Failure::NotFound) => Ok(None),
        Err(image::Failure::Other(e)) => Err(e),
    }
}

#[cfg(test)]
#[path = "photo_tests.rs"]
mod tests;
