// DUMMY
//! Google sign-in, independent of any UI.
//!
//! The UI only sees [`Account`], [`AuthEvent`] and [`AuthError`]; tokens stay
//! inside this module and are handed out as `SecretString` on demand.

mod accounts;
mod crypto;
mod embedded;
mod flow;
mod photo;
pub(crate) mod photo_cache;
mod profile;
mod session;
mod storage;
mod storage_scoped;
mod contacts;

use std::fmt;

use serde::{Deserialize, Serialize};
use yup_oauth2::error::AuthErrorCode;

// NOTE: the cache module names its per-account files the same way tokens are
// named, and creates its directories with the same permissions.
pub(crate) use crypto::{ensure_private_dir, write_private};
pub(crate) use storage::{data_dir, file_tag};

pub use photo::{forget as forget_photo, load as load_photo};
pub use contacts::{contacts_token, forget_contacts, grant_contacts, has_contacts_grant};
pub use session::access_token;
pub use session::{ active, restore, set_active, sign_in, sign_out};

/// `mail.google.com` grants IMAP; the rest identify the user.
pub const SCOPES: &[&str] = &["https://mail.google.com/", "openid", "email", "profile"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
