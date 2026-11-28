// DUMMY
//! Phase transitions of the root component (kept apart from its view code).

use relm4::prelude::*;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::pages::mailbox;
use super::pages::sign_in;
use super::phase::{Cmd, Phase};
use super::App;
use crate::{auth, people};

impl App {
    /// Changes the phase and keeps the sign-in pages in sync.
    pub(super) fn set_phase(&mut self, phase: Phase) {
        let page = phase.sign_in_page(!self.accounts.is_empty());
        self.phase = phase;
        if let Some(p) = page {
            self.signin.emit(sign_in::Msg::Show(p));
        }
    }

    /// Opens the mailbox on the active account, or falls back to sign-in.
    pub(super) fn enter_mailbox(&mut self) {
        // The people photo lookup needs the accounts to find their contact grants.
        people::set_accounts(&self.accounts);

        match self.active.clone() {
            Some(active) => {
                let accounts = self.accounts.clone();
                self.mailbox.emit(mailbox::Msg::Open { accounts, active });
                self.set_phase(Phase::Mailbox);
            }
            None => self.set_phase(Phase::SignedOut),
        }
    }

    /// Leaves a sign-in flow without a new account.
    pub(super) fn leave_flow(&mut self) {
        if self.accounts.is_empty() {
            self.set_phase(Phase::SignedOut);
        } else {
            self.set_phase(Phase::Mailbox);
        }
    }

    pub(super) fn start_sign_in(&mut self, sender: &ComponentSender<Self>) {
        let cancel = CancellationToken::new();
        self.cancel = Some(cancel.clone());
        self.set_phase(Phase::Waiting { url: None });

        sender.command(move |out, _shutdown| async move {
            let (tx, mut rx) = mpsc::unbounded_channel();

            // Forwards progress events (e.g. the fallback link) to the UI.
            let events = out.clone();
            tokio::spawn(async move {
                while let Some(ev) = rx.recv().await {
                    events.emit(Cmd::Event(ev));
                }
            });

            out.emit(Cmd::Done(auth::sign_in(tx, cancel).await));
        });
    }

    /// Wipes the saved mail and the photo, then signs the account out.
    pub(super) fn remove_account(&mut self, account: auth::Account, sender: &ComponentSender<Self>) {
        let hub = self.hub.clone();
        sender.oneshot_command(async move {
            // The saved data goes first and even when revoking the grant fails.
            if let Err(e) = hub.wipe(&account).await {
                tracing::warn!(error = %e, "could not wipe the saved mail");
            }
            auth::forget_photo(&account);
            people::forget_account(&account);
            let res = auth::sign_out(&account).await;
            Cmd::Removed(account, res)
        });
    }
}
