//! Sending over Gmail SMTP. This directory (with `compose_build.rs`) is the
//! only place that may name SMTP or `lettre`; `write_isolation_tests` checks.
//!
//! NOTE: Gmail saves what it relays under Sent, so sending never APPENDs to
//! a mailbox. The IMAP side is not touched at all.

mod transport;

#[cfg(test)]
pub(crate) mod fakes;

use std::sync::Arc;

use secrecy::SecretString;

use super::attach;
use super::compose_build::build;
use super::{MailError, Outgoing, Sent};
use crate::auth::Account;
use transport::{AccountTokens, Gmail, Tokens, Wire};

/// Builds, authenticates and delivers one message at a time.
#[derive(Clone)]
pub struct Mailer {
    wire: Arc<dyn Wire>,
    tokens: Arc<dyn Tokens>,
}

impl Mailer {
    /// Gmail over SMTP with the signed-in account's tokens.
    pub fn gmail() -> Self {
        Self { wire: Arc::new(Gmail), tokens: Arc::new(AccountTokens) }
    }

    #[cfg(test)]
    pub(crate) fn with(wire: Arc<dyn Wire>, tokens: Arc<dyn Tokens>) -> Self {
        Self { wire, tokens }
    }

    /// Sends `out` as `acct`. An expired token is replaced once and the
    /// delivery tried again; anything else is reported as it is.
    // NOTE: the retry reuses the same bytes, so the Message-ID is the same
    // and a delivery that half-worked cannot become two different messages.
    pub async fn send(&self, acct: &Account, out: &Outgoing) -> Result<Sent, MailError> {
        // Attachments are read here, on a blocking thread, so the file that is
        // sent is the one on disk now. A file read once is not read again on the retry.
        let loaded;
        let out = if out.attachments.iter().any(|f| f.bytes.is_empty()) {
            loaded = attach::load(out).await?;
            &loaded
        } else {
            out
        };

        let built = build(out)?;
        let token: SecretString = self.tokens.token(acct).await?;

        let first = self.wire.deliver(&acct.email, &token, &built).await;
        let result = match first {
            Err(MailError::AuthExpired) => {
                tracing::info!(message = %out.message_id, "token refused, refreshing once");
                let fresh = self.tokens.token(acct).await?;
                self.wire.deliver(&acct.email, &fresh, &built).await
            }
            other => other,
        };

        // NOTE: ids only; addresses, subjects and bodies never reach a log.
        match &result {
            Ok(()) => tracing::info!(message = %out.message_id, "sent"),
            Err(e) => tracing::warn!(message = %out.message_id, error = ?std::mem::discriminant(e), "send failed"),
        }
        result.map(|()| Sent { message_id: out.message_id.clone() })
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
