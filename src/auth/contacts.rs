//! Optional second grant: read-only access to the user's Google contacts, so
//! the people they write to can show their photos.
//!
//! NOTE: deliberately *not* part of [`super::SCOPES`]. Tokens are keyed by the
//! scope set, so adding scopes there would sign every user out and could cost
//! Gmail access. This grant lives under its own key in the same per-account
//! namespace, is requested only when the user turns "Show contact photos" on,
//! and a refused or missing grant changes nothing else.

use secrecy::SecretString;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;
use yup_oauth2::storage::TokenStorage;

use super::storage::SecureStorage;
use super::{Account, AuthError, AuthEvent, flow, profile};

const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";

/// `contacts.readonly` serves `people.connections.list` (saved contacts),
/// `contacts.other.readonly` serves `otherContacts.list` (people mailed
/// before). `openid email` only let us check which Google account consented.
pub const CONTACT_SCOPES: &[&str] = &[
    "openid",
    "email",
    "https://www.googleapis.com/auth/contacts.other.readonly",
    "https://www.googleapis.com/auth/contacts.readonly",
];

/// Whether this account already granted contact access. Never prompts.
pub async fn has_contacts_grant(account: &Account) -> bool {
    SecureStorage::for_account(&account.email).get(CONTACT_SCOPES).await.is_some()
}

/// Runs the browser consent for the contact scopes and stores the grant.
/// Refusing in the browser gives `AuthError::Denied`; nothing is stored then.
pub async fn grant_contacts(
    account: &Account,
    events: UnboundedSender<AuthEvent>,
    cancel: CancellationToken,
) -> Result<(), AuthError> {
    let storage = SecureStorage::for_account(&account.email);
    let auth = flow::build(storage.clone(), Some(events)).await?;

    let token = tokio::select! {
        _ = cancel.cancelled() => return Err(AuthError::Cancelled),
        t = auth.token(CONTACT_SCOPES) => t?,
    };

    // WARN: the browser may be signed in to another Google account than the
    // one being served; its contacts must not end up in this account's index.
    let who = profile::fetch(token.token().unwrap_or_default()).await?;
    if !who.email.eq_ignore_ascii_case(&account.email) {
        let _ = tokio::task::spawn_blocking(move || storage.forget(CONTACT_SCOPES)).await;
        return Err(AuthError::Other(format!("Allowed with {}, not {}", who.email, account.email)));
    }

    Ok(())
}

/// A contacts access token, refreshed silently. Errors when not granted.
pub async fn contacts_token(account: &Account) -> Result<SecretString, AuthError> {
    let auth = flow::build(SecureStorage::for_account(&account.email), None).await?;
    let token = auth.token(CONTACT_SCOPES).await?;

    token
        .token()
        .map(|t| SecretString::from(t.to_string()))
        .ok_or_else(|| AuthError::Other("no access token returned".into()))
}

/// Revokes (best effort) and deletes the contacts grant of one account.
pub async fn forget_contacts(account: &Account) {
    let storage = SecureStorage::for_account(&account.email);
    revoke(&storage).await;

    let _ = tokio::task::spawn_blocking(move || storage.forget(CONTACT_SCOPES)).await;
}

/// Tells Google to drop the contacts grant. Failures are ignored: the local
/// copy is deleted regardless and the user can revoke in their Google account.
pub(super) async fn revoke(storage: &SecureStorage) {
    let Some(info) = storage.get(CONTACT_SCOPES).await else { return };

    if let Some(t) = info.refresh_token.or(info.access_token) {
        // NOTE: form body, not a query string, to keep it out of logs.
        let _ = reqwest::Client::new().post(REVOKE_URL).form(&[("token", t)]).send().await;
    }
}
