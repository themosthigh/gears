//! What the cards need besides the message itself: the mail source to ask
//! for attachment bytes, the account, and the remote-image allow list.

use std::cell::RefCell;
use std::sync::Arc;

use crate::auth::Account;
use crate::mail::{MailSource, RemoteImage, TrustedSenders, fetch_remote_image};

pub struct Ctx {
    pub source: Arc<dyn MailSource>,
    pub account: Account,
    // NOTE: only the web view (Linux) consults the trusted senders.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub trusted: RefCell<TrustedSenders>,
}

impl Ctx {
    pub fn new(source: Arc<dyn MailSource>, account: Account) -> Self {
        Self { source, account, trusted: RefCell::new(TrustedSenders::standard()) }
    }

    /// Fetches the bytes of an attachment off the UI thread; `done` runs back
    /// on it. `msg_id` is a `ThreadMessage::id`.
    pub fn fetch_part(&self, msg_id: String, part: String, done: impl FnOnce(anyhow::Result<Vec<u8>>) + 'static) {
        let (source, acct) = (self.source.clone(), self.account.clone());
        relm4::spawn_local(async move {
            let job = relm4::spawn(async move { source.attachment(&acct, &msg_id, &part).await });
            done(job.await.unwrap_or_else(|e| Err(anyhow::anyhow!(e))));
        });
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    /// Fetches one remote image (see `mail::remote_image` for the rules).
    /// Callers must have checked that the user allowed images first.
    pub fn fetch_remote(&self, url: String, done: impl FnOnce(Result<RemoteImage, String>) + 'static) {
        relm4::spawn_local(async move {
            let job = relm4::spawn(async move { fetch_remote_image(&url).await });
            done(job.await.unwrap_or_else(|e| Err(e.to_string())));
        });
    }
}
