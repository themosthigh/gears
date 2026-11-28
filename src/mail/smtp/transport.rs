//! The two things sending needs from outside: a token and a wire. Both sit
//! behind traits so the tests run without a network or a keyring.

use async_trait::async_trait;
use lettre::transport::smtp::authentication::{Credentials, Mechanism};
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use secrecy::{ExposeSecret, SecretString};

use crate::auth::{self, Account, AuthError};
use crate::mail::MailError;
use crate::mail::compose_build::Built;

/// Gmail's implicit-TLS submission endpoint (lettre's `relay` is port 465).
const HOST: &str = "smtp.gmail.com";

/// Where access tokens come from.
#[async_trait]
pub trait Tokens: Send + Sync {
    /// A token valid now; refreshed when about to expire.
    async fn token(&self, acct: &Account) -> Result<SecretString, MailError>;
}

/// One delivery over an authenticated connection.
#[async_trait]
pub trait Wire: Send + Sync {
    /// Hands `built` to the server as `user`. An expired token must come
    /// back as [`MailError::AuthExpired`] so the caller can try once more.
    async fn deliver(&self, user: &str, token: &SecretString, built: &Built) -> Result<(), MailError>;
}

/// Tokens of the signed-in accounts.
pub struct AccountTokens;

#[async_trait]
impl Tokens for AccountTokens {
    async fn token(&self, acct: &Account) -> Result<SecretString, MailError> {
        auth::access_token(acct).await.map_err(|e| match e {
            AuthError::Network(m) => MailError::Network(m),
            // A refused or revoked grant (or a lost keyring entry) needs a new sign-in.
            _ => MailError::AuthExpired,
        })
    }
}

/// smtp.gmail.com:465 with XOAUTH2.
pub struct Gmail;

#[async_trait]
impl Wire for Gmail {
    async fn deliver(&self, user: &str, token: &SecretString, built: &Built) -> Result<(), MailError> {
        let creds = Credentials::new(user.to_string(), token.expose_secret().to_string());
        let mailer = AsyncSmtpTransport::<Tokio1Executor>::relay(HOST)
            .map_err(|_| MailError::Network("could not set up the connection".into()))?
            .credentials(creds)
            .authentication(vec![Mechanism::Xoauth2])
            .build();

        // NOTE: Gmail files what it accepts under Sent by itself, so nothing else is written.
        mailer
            .send_raw(&built.envelope, &built.raw)
            .await
            .map(|_| ())
            .map_err(|e| classify(e.status().map(|c| c.to_string()).as_deref(), e.is_permanent(), e.is_transient()))
    }
}

/// Maps a failed delivery to a [`MailError`] from its status code alone.
// WARN: the server's text is dropped on purpose: it can quote a recipient address.
pub fn classify(code: Option<&str>, permanent: bool, transient: bool) -> MailError {
    match code {
        // 530 / 534 / 535: authentication needed, refused or too weak (Gmail: bad token).
        Some("530" | "534" | "535") => MailError::AuthExpired,
        Some(c) if permanent => MailError::Protocol(format!("the server refused the message ({c})")),
        Some(c) if transient => MailError::Network(format!("the server could not take it now ({c})")),
        _ => MailError::Network("could not reach the mail server".into()),
    }
}

#[cfg(test)]
#[path = "transport_tests.rs"]
mod tests;
