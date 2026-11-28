//! Process-wide state of the people photo sources and the lookup itself.
//!
//! The index of contact photos is loaded lazily by the first [`lookup`], so a
//! sender is never sent to Gravatar just because the contacts were not read yet.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use secrecy::ExposeSecret;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use super::gravatar::Misses;
use super::{Settings, contacts_api, settings as saved, store};
use crate::auth::{self, Account, AuthError, AuthEvent};

pub(super) struct State {
    pub(super) settings: Settings,
    accounts: Vec<Account>,

    /// Address -> (account email, photo URL), merged over all granted accounts.
    pub(super) index: HashMap<String, (String, String)>,

    /// False until the index was (re)built for the current accounts/settings.
    pub(super) loaded: bool,
    pub(super) misses: Misses,
}

pub(super) fn state() -> MutexGuard<'static, State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();

    STATE
        .get_or_init(|| {
            Mutex::new(State {
                settings: saved::load_from(&saved::path()),
                accounts: Vec::new(),
                index: HashMap::new(),
                loaded: false,
                misses: store::read_misses(&store::root()),
            })
        })
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub(super) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn settings() -> Settings {
    state().settings
}

fn update_settings(change: impl FnOnce(&mut Settings)) {
    let mut s = state();
    change(&mut s.settings);
    s.loaded = false;

    if let Err(e) = saved::save_to(&saved::path(), &s.settings) {
        tracing::warn!(error = %e, "could not save the settings");
    }
}

/// The signed-in accounts; the contact index is rebuilt when they change.
pub fn set_accounts(accounts: &[Account]) {
    let mut s = state();

    if s.accounts != accounts {
        s.accounts = accounts.to_vec();
        s.loaded = false;
    }
}

/// Removes everything saved about a removed account.
pub fn forget_account(account: &Account) {
    store::remove_account(&store::root(), &account.email);

    let mut s = state();
    s.index.retain(|_, (owner, _)| !owner.eq_ignore_ascii_case(&account.email));
    s.accounts.retain(|a| a != account);
}

/// Asks consent for the contact scopes, account by account (accounts that
/// already agreed are kept), and turns the setting on if at least one agreed.
/// Returns how many accounts can show contact photos.
pub async fn enable_contacts(
    accounts: &[Account],
    events: UnboundedSender<AuthEvent>,
    cancel: CancellationToken,
) -> Result<usize, AuthError> {
    let (mut granted, mut failure) = (0, None);

    for a in accounts {
        if auth::has_contacts_grant(a).await {
            granted += 1;
            continue;
        }

        match auth::grant_contacts(a, events.clone(), cancel.clone()).await {
            Ok(()) => granted += 1,

            // NOTE: one refusal ends the round instead of asking for the
            // remaining accounts too.
            Err(e) => {
                failure = Some(e);
                break;
            }
        }
    }

    match (granted, failure) {
        (0, Some(e)) => Err(e),
        (0, None) => Err(AuthError::Other("No account to ask".into())),
        (n, _) => {
            update_settings(|s| s.contact_photos = true);
            Ok(n)
        }
    }
}

/// Turns contact photos off: revokes and deletes the grants, the indexes and
/// the downloaded photos.
pub async fn disable_contacts(accounts: &[Account]) {
    update_settings(|s| s.contact_photos = false);

    for a in accounts {
        auth::forget_contacts(a).await;
        store::remove_account(&store::root(), &a.email);
    }

    state().index.clear();
}

pub fn set_gravatar(on: bool) {
    update_settings(|s| s.gravatar = on);

    if !on {
        store::remove_gravatar(&store::root());
        state().misses = Misses::default();
    }
}

/// Builds the merged index from the saved copies, downloading what is older
/// than a day (a stale copy still serves when the download fails).
pub(super) async fn load_index() {
    let (accounts, enabled) = {
        let s = state();
        (s.accounts.clone(), s.settings.contact_photos)
    };
    let (root, mut merged) = (store::root(), HashMap::new());

    for a in accounts.iter().filter(|_| enabled) {
        if !auth::has_contacts_grant(a).await {
            continue;
        }

        let saved = store::read_index(&root, &a.email);
        let index = match saved {
            Some(i) if i.fresh(now()) => i,
            stale => match download_index(a).await {
                Ok(i) => {
                    let _ = store::write_index(&root, &a.email, &i);
                    i
                }
                Err(e) => {
                    tracing::debug!(error = %e, "could not fetch the contact photos");
                    match stale {
                        Some(s) => s,
                        None => continue,
                    }
                }
            },
        };

        for (address, url) in index.photos {
            merged.entry(address).or_insert((a.email.clone(), url));
        }
    }

    let mut s = state();
    s.index = merged;
    s.loaded = true;
}

async fn download_index(account: &Account) -> Result<super::contacts::Index, String> {
    let token = auth::contacts_token(account).await.map_err(|e| e.to_string())?;

    contacts_api::download(token.expose_secret(), now()).await
}
