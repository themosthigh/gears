//! Google sign-in, independent of any UI.
//!
//! The UI only sees [`Account`], [`AuthEvent`] and [`AuthError`]; tokens stay
//! inside this module and are handed out as `SecretString` on demand.

mod crypto;
mod flow;
mod profile;
mod storage;

use std::fmt;

use secrecy::SecretString;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;
use yup_oauth2::error::AuthErrorCode;
use yup_oauth2::storage::TokenStorage;

use storage::SecureStorage;

/// `mail.google.com` grants IMAP; the rest identify the user.
pub const SCOPES: &[&str] = &["https://mail.google.com/", "openid", "email", "profile"];

const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";

#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub email: String,
    pub name: Option<String>,
}

/// Progress notifications for the UI while a sign-in is in flight.
#[derive(Debug)]
pub enum AuthEvent {
    /// The browser was launched; `url` is offered as a "Copy link" fallback.
    BrowserOpened { url: String },
}

#[derive(Debug)]
pub enum AuthError {
    /// The caller cancelled; not an error worth showing.
    Cancelled,
    /// The user refused consent in the browser.
    Denied,
    Network(String),
    Storage(String),
    Other(String),
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => write!(f, "Sign-in was cancelled"),
            Self::Denied => write!(f, "Access was denied"),
            Self::Network(e) => write!(f, "Network problem: {e}"),
            Self::Storage(e) => write!(f, "Could not store credentials: {e}"),
            Self::Other(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for AuthError {}

impl From<yup_oauth2::Error> for AuthError {
    fn from(e: yup_oauth2::Error) -> Self {
        use yup_oauth2::Error as E;
        match e {
            E::AuthError(a) if a.error == AuthErrorCode::AccessDenied => Self::Denied,
            // The loopback redirect reports `?error=access_denied` as a user error.
            E::UserError(m) if m.contains("access_denied") => Self::Denied,
            E::HttpError(_) | E::HttpClientError(_) => Self::Network(e.to_string()),
            E::OtherError(_) => Self::Storage(e.to_string()),
            other => Self::Other(other.to_string()),
        }
    }
}

/// Silent startup check. Never opens a browser.
/// `Ok(None)` means "show the sign-in page".
pub async fn restore() -> Result<Option<Account>, AuthError> {
    // Without a stored grant a token request would start the browser flow.
    if SecureStorage::new().get(SCOPES).await.is_none() {
        return Ok(None);
    }

    let auth = flow::build(None).await?;
    match auth.token(SCOPES).await {
        Ok(t) => Ok(Some(profile::fetch(t.token().unwrap_or_default()).await?)),
        Err(e) => match AuthError::from(e) {
            // Offline at startup: keep the grant, surface the problem.
            AuthError::Network(m) => Err(AuthError::Network(m)),
            // Revoked or unusable grant: fall back to signed out.
            _ => Ok(None),
        },
    }
}

/// Interactive sign-in. Dropping this future (what `cancel` triggers) also
/// drops yup-oauth2's loopback listener, which frees the port.
pub async fn sign_in(
    events: UnboundedSender<AuthEvent>,
    cancel: CancellationToken,
) -> Result<Account, AuthError> {
    let auth = flow::build(Some(events)).await?;

    let token = tokio::select! {
        _ = cancel.cancelled() => return Err(AuthError::Cancelled),
        t = auth.token(SCOPES) => t?,
    };

    profile::fetch(token.token().unwrap_or_default()).await
}

/// A valid access token, refreshed if it is about to expire.
// NOTE: unused until the mailbox view calls `mail::fetch_inbox`.
#[allow(dead_code)]
pub async fn access_token(_account: &Account) -> Result<SecretString, AuthError> {
    let auth = flow::build(None).await?;
    let token = auth.token(SCOPES).await?;
    token
        .token()
        .map(|t| SecretString::from(t.to_string()))
        .ok_or_else(|| AuthError::Other("no access token returned".into()))
}

/// Revokes the grant at Google, then wipes every local copy.
pub async fn sign_out(_account: &Account) -> Result<(), AuthError> {
    let storage = SecureStorage::new();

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

    tokio::task::spawn_blocking(move || storage.wipe())
        .await
        .map_err(|e| AuthError::Storage(e.to_string()))
}
