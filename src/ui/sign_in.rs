//! State for the sign-in window: what phase we are in and what can happen.

use crate::auth::{Account, AuthError, AuthEvent};

/// Which page the window shows. The UI never sees tokens, only this.
pub enum Phase {
    /// Silent `auth::restore()` running at startup.
    Restoring,
    SignedOut,
    /// Browser flow in progress; `url` arrives once the browser was launched.
    Waiting { url: Option<String> },
    SignedIn(Account),
    Failed(String),
}

impl Phase {
    /// Name of the `gtk::Stack` child to show.
    pub fn page(&self) -> &'static str {
        match self {
            Phase::Restoring => "restoring",
            Phase::SignedOut => "signed_out",
            Phase::Waiting { .. } => "waiting",
            Phase::SignedIn(_) => "signed_in",
            Phase::Failed(_) => "failed",
        }
    }

    pub fn link(&self) -> Option<&str> {
        match self {
            Phase::Waiting { url } => url.as_deref(),
            _ => None,
        }
    }

    pub fn email(&self) -> &str {
        match self {
            Phase::SignedIn(a) => &a.email,
            _ => "",
        }
    }

    /// Display name, or a neutral line when Google did not provide one.
    pub fn name(&self) -> &str {
        match self {
            Phase::SignedIn(a) => a.name.as_deref().unwrap_or("Signed in"),
            _ => "",
        }
    }

    pub fn error(&self) -> &str {
        match self {
            Phase::Failed(e) => e,
            _ => "",
        }
    }
}

/// User actions.
#[derive(Debug)]
pub enum Msg {
    SignIn,
    Cancel,
    CopyLink,
    SignOut,
}

/// Results coming back from background auth work.
#[derive(Debug)]
pub enum Cmd {
    Restored(Result<Option<Account>, AuthError>),
    Event(AuthEvent),
    Done(Result<Account, AuthError>),
    SignedOut(Result<(), AuthError>),
}
