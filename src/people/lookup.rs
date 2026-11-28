//! The lookup of one address across the sources, in order.

use std::path::PathBuf;

use super::gravatar;
use super::service::{load_index, now, state};
use super::source::{Source, plan};
use super::store;
use crate::auth::photo_cache;
use crate::net::image::{self, Failure};

/// Photo bytes from the saved copy while fresh, else downloaded and saved
/// (a stale copy still serves when the download fails).
async fn photo(dir: PathBuf, key: &str, url: reqwest::Url) -> Result<Vec<u8>, Failure> {
    let saved = photo_cache::read(&dir, key);
    if let Some(s) = saved.as_ref().filter(|s| s.fresh) {
        return Ok(s.bytes.clone());
    }

    match image::fetch(url).await {
        Ok(bytes) => {
            if let Err(e) = photo_cache::write(&dir, key, &bytes) {
                tracing::debug!(error = %e, "could not save a photo");
            }
            Ok(bytes)
        }
        Err(Failure::NotFound) => {
            photo_cache::remove(&dir, key);
            Err(Failure::NotFound)
        }
        Err(e) => saved.map(|s| s.bytes).ok_or(e),
    }
}

/// The photo of someone the user is not (an own account is resolved before
/// this is called): contacts first, then Gravatar if enabled. `None` keeps
/// the initials.
pub async fn lookup(address: &str) -> Option<Vec<u8>> {
    let address = address.trim().to_lowercase();
    let loaded = state().loaded;
    if !loaded {
        // NOTE: concurrent first lookups all wait here; the first one loads.
        static LOADING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let _turn = LOADING.lock().await;

        if !state().loaded {
            load_index().await;
        }
    }

    let (settings, contact, missed) = {
        let s = state();
        (s.settings, s.index.get(&address).cloned(), s.misses.is_missing(&address, now()))
    };
    let root = store::root();

    for source in plan(&settings, contact, missed) {
        match source {
            Source::Contacts { account, url } => {
                let Some(url) = image::checked_url(&url) else { continue };

                if let Ok(bytes) = photo(store::contact_photos(&root, &account), &address, url).await {
                    return Some(bytes);
                }
            }

            Source::Gravatar if gravatar::worth_asking(&address) => {
                match photo(store::gravatar_photos(&root), &address, gravatar::avatar_url(&address)).await {
                    Ok(bytes) => return Some(bytes),
                    Err(Failure::NotFound) => remember_miss(&root, &address),
                    Err(Failure::Other(e)) => tracing::debug!(error = %e, "gravatar lookup failed"),
                }
            }

            Source::Gravatar => {}
        }
    }

    None
}

/// A 404 from Gravatar: do not ask about this address again for a week.
fn remember_miss(root: &std::path::Path, address: &str) {
    let mut s = state();
    s.misses.record(address, now());

    let _ = store::write_misses(root, &s.misses);
}
