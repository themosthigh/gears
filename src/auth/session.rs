// DUMMY
//! The multi-account API the UI calls: restore, sign in, token, sign out.

use secrecy::SecretString;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;
use yup_oauth2::storage::TokenStorage;

use super::accounts::Index;
use super::storage::{SecureStorage, data_dir};
use super::{Account, AuthError, AuthEvent, SCOPES, flow, profile};

const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";

/// Loads the index, applies `f`, and writes it back.
// NOTE: a failed write is not fatal: the grants stay valid and the index is
// rebuilt on the next sign-in, so the error is only logged.
fn with_index<R>(f: impl FnOnce(&mut Index) -> R) -> R {
    let dir = data_dir();
    let mut idx = Index::load_from(&dir);
    let out = f(&mut idx);
    if let Err(e) = idx.save_to(&dir) {
        tracing::warn!("could not save the account index: {e}");
    }
    out
}

/// Runs blocking keyring/file work off the async worker threads.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, AuthError> {
    tokio::task::spawn_blocking(f).await.map_err(|e| AuthError::Storage(e.to_string()))
}

/// Moves the single-account grant of the first build into its own namespace.
/// Does nothing once the legacy entry is gone, so it runs at most once.
async fn migrate_legacy() -> Result<(), AuthError> {
    let legacy = SecureStorage::new();
    if legacy.get(SCOPES).await.is_none() {
        return Ok(());
    }

    let auth = flow::build(legacy.clone(), None).await?;
    let account = match auth.token(SCOPES).await {
        Ok(t) => profile::fetch(t.token().unwrap_or_default()).await?,
        Err(e) => match AuthError::from(e) {
            // Offline: keep the grant and try again next start.
            AuthError::Network(m) => return Err(AuthError::Network(m)),
            // Revoked or unusable grant: drop it.
            _ => {
                blocking(move || legacy.wipe()).await?;
                return Ok(());
            }
        },
    };

    let dest = SecureStorage::for_account(&account.email);
    blocking(move || legacy.move_to(&dest)).await?.map_err(AuthError::Storage)?;
    with_index(|i| {
        i.upsert(account.clone());
        i.set_active(&account.email);
    });
    Ok(())
}

/// Silent startup check. Never opens a browser and never hits the network
/// (apart from the one-off legacy migration). An empty list means "show the
/// sign-in page".
// NOTE: a revoked grant is only noticed on the first `access_token`.
pub async fn restore() -> Result<Vec<Account>, AuthError> {
    migrate_legacy().await?;

    let index = with_index(|i| i.accounts.clone());
    let mut kept = Vec::new();
    for account in index {
        if SecureStorage::for_account(&account.email).get(SCOPES).await.is_some() {
            kept.push(account);
        } else {
            // The grant vanished (keyring cleared): forget the account too.
            with_index(|i| i.remove(&account.email));
        }
    }
    Ok(kept)
}

/// The account the mailbox should open on.
pub fn active() -> Option<Account> {
    with_index(|i| i.active_account())
}

pub fn set_active(account: &Account) {
    with_index(|i| i.set_active(&account.email));
}

/// Interactive sign-in that adds (or refreshes) one account. Dropping this
/// future (what `cancel` triggers) also drops yup-oauth2's loopback listener,
/// which frees the port.
pub async fn sign_in(
    events: UnboundedSender<AuthEvent>,
    cancel: CancellationToken,
) -> Result<Account, AuthError> {
    // The email is unknown until Google answers, so authenticate into a
    // scratch namespace first and move the grant afterwards.
    let pending = SecureStorage::pending();
    let scratch = pending.clone();
    blocking(move || scratch.wipe()).await?;

    let result = async {
        let auth = flow::build(pending.clone(), Some(events)).await?;
        let token = tokio::select! {
            _ = cancel.cancelled() => return Err(AuthError::Cancelled),
            t = auth.token(SCOPES) => t?,
        };
        profile::fetch(token.token().unwrap_or_default()).await
    }
    .await;

    let account = match result {
        Ok(a) => a,
        Err(e) => {
            blocking(move || pending.wipe()).await?;
            return Err(e);
        }
    };

    // An existing grant for the same email is replaced.
    let dest = SecureStorage::for_account(&account.email);
    blocking(move || pending.move_to(&dest)).await?.map_err(AuthError::Storage)?;
    with_index(|i| {
        i.upsert(account.clone());
        i.set_active(&account.email);
    });
    Ok(account)
}

/// A valid access token for one account, refreshed if about to expire.
// NOTE: silent: a missing or revoked grant is an error, never a browser window.
pub async fn access_token(account: &Account) -> Result<SecretString, AuthError> {
    let auth = flow::build(SecureStorage::for_account(&account.email), None).await?;
    let token = auth.token(SCOPES).await?;
    token
        .token()
        .map(|t| SecretString::from(t.to_string()))
        .ok_or_else(|| AuthError::Other("no access token returned".into()))
}

/// Revokes the grant at Google, then wipes this account (and only this one).
pub async fn sign_out(account: &Account) -> Result<(), AuthError> {
    let storage = SecureStorage::for_account(&account.email);

    if let Some(info) = storage.get(SCOPES).await {
        // Revoking the refresh token also kills its access tokens.
        if let Some(t) = info.refresh_token.or(info.access_token) {
            // NOTE: sent as a form body, not a query string, to keep it out of logs.
            let res = reqwest::Client::new().post(REVOKE_URL).form(&[("token", t)]).send().await;
            if let Err(e) = res {
                // Keep local tokens so the user can retry the revoke.
                return Err(AuthError::Network(e.without_url().to_string()));
            }
        }
    }

    // NOTE: the optional contacts grant is a separate token; best effort, as
    // the wipe below deletes it locally either way.
    super::contacts::revoke(&storage).await;

    blocking(move || storage.wipe()).await?;
    with_index(|i| i.remove(&account.email));
    Ok(())
}
