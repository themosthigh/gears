// DUMMY
//! Root state: which phase the window is in and what can happen to it.

use super::pages::mailbox;
use super::pages::sign_in::Page;
use crate::auth::{Account, AuthError, AuthEvent};

pub enum Phase {
    /// Silent `auth::restore()` running at startup.
    Restoring,
    SignedOut,
    /// Browser flow in progress; `url` arrives once the browser was launched.
    Waiting { url: Option<String> },
    Mailbox,
    Failed(String),
}

impl Phase {
    /// Which top-level stack child to show.
    pub fn stack_page(&self) -> &'static str {
        match self {
            Phase::Mailbox => "mailbox",
            _ => "signin",
        }
    }

    /// What the sign-in pages should display; `None` while the mailbox shows.
    pub fn sign_in_page(&self, has_accounts: bool) -> Option<Page> {
        Some(match self {
            Phase::Restoring => Page::Restoring,
            Phase::SignedOut => Page::SignedOut,
            Phase::Waiting { url } => Page::Waiting { has_link: url.is_some() },
            Phase::Failed(e) => Page::Failed { error: e.clone(), can_go_back: has_accounts },
            Phase::Mailbox => return None,
        })
    }

    pub fn link(&self) -> Option<&str> {
        match self {
            Phase::Waiting { url } => url.as_deref(),
            _ => None,
        }
    }
}

/// User actions.
#[derive(Debug)]
pub enum Msg {
    SignIn,
    Cancel,
    CopyLink,
    /// Leave a failed sign-in and return to the mailbox.
    Back,
    Mailbox(mailbox::Out),
    /// "Settings" from the menu.
    OpenSettings,
    /// Confirmed in the Settings dialog: delete the saved mail.
    ClearCache,
}

/// Results coming back from background auth work.
#[derive(Debug)]
pub enum Cmd {
    Restored(Result<Vec<Account>, AuthError>),
    Event(AuthEvent),
    Done(Result<Account, AuthError>),
    Removed(Account, Result<(), AuthError>),
    Cleared(anyhow::Result<()>),
}
