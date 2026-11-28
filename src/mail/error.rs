// DUMMY
//! Errors a `MailSource` reports with a message fit for the UI.
//!
//! The trait returns `anyhow::Result`; a `MailError` travels inside it and is
//! recovered with [`MailError::of`] when the UI needs to react to the kind.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailError {
    /// The source never writes (see `MailSource::read_only`).
    #[allow(dead_code)]
    ReadOnly,
    /// The connection failed or dropped. Retrying may work.
    Network(String),
    /// The grant was revoked or the token was refused.
    AuthExpired,
    NotFound,
    /// The server did not answer in time; saved mail is what is on screen.
    /// Not fatal: the refresh goes on (or is retried) in the background.
    Stale,
    /// The server refused or garbled a request. Carries no mail content.
    Protocol(String),
    /// The source cannot do this (an action it has no capability for, or attachment bytes).
    Unsupported,
    /// The mailbox was renumbered (UIDVALIDITY changed) since the UI listed it;
    /// nothing was written.
    MailboxChanged,
    /// The message to send cannot be built (an address that does not parse, no
    /// recipient). Carries a fixed reason, never an address or any text.
    Invalid(&'static str),
}

impl MailError {
    /// The typed error inside an `anyhow::Error`, if there is one.
    pub fn of(e: &anyhow::Error) -> Option<&MailError> {
        e.downcast_ref::<MailError>()
    }

    pub fn is_read_only(e: &anyhow::Error) -> bool {
        matches!(Self::of(e), Some(MailError::ReadOnly))
    }

    /// Whether a fresh connection (and token) could fix it.
    pub fn is_retryable(&self) -> bool {
        matches!(self, MailError::Network(_) | MailError::AuthExpired)
    }
}

impl fmt::Display for MailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadOnly => write!(f, "Gears is read-only for now"),
            Self::Network(e) => write!(f, "Network problem: {e}"),
            Self::AuthExpired => write!(f, "Sign in again to keep reading this account"),
            Self::NotFound => write!(f, "That message or folder no longer exists"),
            Self::Stale => write!(f, "Couldn't refresh; showing saved mail"),
            Self::Protocol(e) => write!(f, "The mail server said no: {e}"),
            Self::MailboxChanged => write!(f, "This folder changed on the server; refresh it and try again"),
            Self::Invalid(why) => write!(f, "This message can't be sent: {why}"),
            Self::Unsupported => write!(f, "Gears cannot do that on this account yet"),
        }
    }
}

impl std::error::Error for MailError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_errors_survive_anyhow() {
        let e = anyhow::Error::new(MailError::ReadOnly);
        assert!(MailError::is_read_only(&e));
        assert_eq!(e.to_string(), "Gears is read-only for now");
        assert!(!MailError::is_read_only(&anyhow::anyhow!("other")));
    }

    #[test]
    fn only_connection_problems_are_retryable() {
        assert!(MailError::Network("x".into()).is_retryable());
        assert!(MailError::AuthExpired.is_retryable());
        assert!(!MailError::NotFound.is_retryable());
        assert!(!MailError::ReadOnly.is_retryable());
    }
}
