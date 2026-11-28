// DUMMY
//! Maps transport, protocol and sign-in failures to [`MailError`].
//!
//! NOTE: server texts are passed on only for `Protocol`; they describe a
//! command failure, never message content, and are not logged.

use crate::auth::AuthError;
use crate::mail::MailError;

/// Failure of one IMAP command or of the connection itself.
pub fn from_imap(e: async_imap::error::Error) -> MailError {
    use async_imap::error::Error as E;
    match e {
        E::Io(e) => MailError::Network(e.to_string()),
        E::ConnectionLost => MailError::Network("the connection was lost".into()),
        E::No(t) | E::Bad(t) => from_server_text(&t),
        other => MailError::Protocol(other.to_string()),
    }
}

/// Interprets the human readable text of a NO / BAD answer.
pub fn from_server_text(text: &str) -> MailError {
    let t = text.to_ascii_lowercase();
    if t.contains("authenticationfailed") || t.contains("invalid credentials") || t.contains("auth") && t.contains("fail") {
        MailError::AuthExpired
    } else if t.contains("nonexistent") || t.contains("doesn't exist") || t.contains("unknown mailbox") {
        MailError::NotFound
    } else {
        MailError::Protocol(text.trim().to_string())
    }
}

/// Failure to get an access token.
pub fn from_auth(e: AuthError) -> MailError {
    match e {
        AuthError::Network(m) => MailError::Network(m),
        // A refused or revoked grant (or lost keyring entry) needs a new sign-in.
        _ => MailError::AuthExpired,
    }
}

#[cfg(test)]
#[path = "errors_tests.rs"]
mod tests;
