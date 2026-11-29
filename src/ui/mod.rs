// DUMMY
//! Root component: owns the sign-in phase and the account list.

pub mod appearance;
mod components;
mod compose;
mod dialogs;
mod flow;
mod header;
pub mod icons;
mod message_list;
mod pages;
mod phase;
mod reader;
// NOTE: the text view's rich text, for platforms without WebKitGTK.
#[cfg(not(target_os = "linux"))]
mod richtext;
mod sidebar;

use std::sync::Arc;

use relm4::adw;
use relm4::gtk;
use relm4::adw::prelude::*;
use relm4::prelude::*;
use tokio_util::sync::CancellationToken;

use crate::auth::{self, Account, AuthError};
use crate::cache::{CacheHub, CachedSource};
use crate::mail::{ImapSource, MailSource, SampleSource};
use dialogs::settings;
use pages::mailbox::{self, Mailbox};
use pages::sign_in::{self, SignInPages};
use phase::{Cmd, Msg, Phase};

pub struct App {
    phase: Phase,
    accounts: Vec<Account>,
    active: Option<Account>,
    /// Set while a browser flow runs; cancelling frees the loopback port.
    cancel: Option<CancellationToken>,
    signin: Controller<SignInPages>,
    mailbox: Controller<Mailbox>,
    /// The saved-mail databases; wiped when an account is removed.
    hub: Arc<CacheHub>,
}

#[relm4::component(pub)]
impl Component for App {
    type Init = ();
    type Input = Msg;
    type Output = ();
    type CommandOutput = Cmd;

    view! {
        adw::ApplicationWindow {
            set_title: Some("Gears"),
            set_default_size: (1100, 700),

            gtk::Stack {
                #[watch]
                set_visible_child_name: model.phase.stack_page(),

                add_named[Some("signin")] = model.signin.widget(),
                add_named[Some("mailbox")] = model.mailbox.widget(),
            },
        }
    }

    fn init(_: (), root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        components::style::install();

        // Real Gmail (read-only) by default; generated mail for development.
        let sample = std::env::var("GEARS_SAMPLE_DATA").is_ok_and(|v| v == "1");
        // NOTE: the cache wraps the IMAP source only; generated mail has nothing to save.
        let hub = Arc::new(CacheHub::standard());
        let source: Arc<dyn MailSource> = if sample {
            Arc::new(SampleSource)
        } else {
            let imap = Arc::new(ImapSource::new());
            Arc::new(CachedSource::new(imap.clone(), imap, hub.clone()))
        };

        let signin = SignInPages::builder().launch(()).forward(sender.input_sender(), |o| match o {
            sign_in::Out::SignIn => Msg::SignIn,
            sign_in::Out::Cancel => Msg::Cancel,
            sign_in::Out::CopyLink => Msg::CopyLink,
            sign_in::Out::Back => Msg::Back,
        });
        let mailbox = Mailbox::builder().launch(source).forward(sender.input_sender(), Msg::Mailbox);

        let model = App {
            phase: Phase::Restoring,
            accounts: vec![],
            active: None,
            cancel: None,
            signin,
            mailbox,
            hub: hub.clone(),
        };
        let widgets = view_output!();

        let (mb, mb_compose) = (model.mailbox.sender().clone(), model.mailbox.sender().clone());
        let input = sender.input_sender().clone();
        header::install(&root, move || mb.emit(mailbox::Msg::FocusSearch), move || input.emit(Msg::OpenSettings), move || mb_compose.emit(mailbox::Msg::Compose));

        // Silent attempt; never opens a browser.
        sender.oneshot_command(async move {
            let restored = auth::restore().await;
            // Caches of accounts that are gone (an interrupted removal) are dropped.
            if let Ok(list) = &restored
                && let Err(e) = hub.sweep_orphans(list).await
            {
                tracing::warn!(error = %e, "could not sweep old caches");
            }
            Cmd::Restored(restored)
        });

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Msg, sender: ComponentSender<Self>, root: &Self::Root) {
        match msg {
            Msg::SignIn => self.start_sign_in(&sender),
            Msg::Cancel => {
                if let Some(c) = &self.cancel {
                    c.cancel();
                }
            }
            Msg::Back => self.leave_flow(),
            Msg::CopyLink => {
                if let (Some(url), Some(display)) = (self.phase.link(), gtk::gdk::Display::default()) {
                    display.clipboard().set_text(url);
                }
            }
            Msg::Mailbox(mailbox::Out::AddAccount) => self.start_sign_in(&sender),
            Msg::Mailbox(mailbox::Out::Switched(a)) => {
                auth::set_active(&a);
                self.active = Some(a);
            }
            Msg::OpenSettings => {
                let input = sender.input_sender().clone();
                settings::show(root, self.accounts.clone(), self.hub.size_on_disk(), move || input.emit(Msg::ClearCache));
            }
            Msg::ClearCache => {
                let hub = self.hub.clone();
                sender.oneshot_command(async move { Cmd::Cleared(hub.clear_all().await) });
            }
            Msg::Mailbox(mailbox::Out::Remove(a)) => self.remove_account(a, &sender),
        }
    }

    fn update_cmd(&mut self, cmd: Cmd, _sender: ComponentSender<Self>, _root: &Self::Root) {
        match cmd {
            Cmd::Restored(Ok(list)) => {
                self.active = auth::active().filter(|a| list.contains(a)).or_else(|| list.first().cloned());
                self.accounts = list;
                self.enter_mailbox();
            }
            Cmd::Restored(Err(e)) => self.set_phase(Phase::Failed(e.to_string())),

            Cmd::Event(auth::AuthEvent::BrowserOpened { url }) => {
                self.set_phase(Phase::Waiting { url: Some(url) });
            }

            Cmd::Done(res) => {
                self.cancel = None;
                match res {
                    Ok(a) => {
                        self.accounts.retain(|x| x.email != a.email);
                        self.accounts.push(a.clone());
                        self.active = Some(a);
                        self.enter_mailbox();
                    }
                    // Cancelling is a normal way out, not a failure.
                    Err(AuthError::Cancelled) => self.leave_flow(),
                    Err(e) => self.set_phase(Phase::Failed(e.to_string())),
                }
            }

            Cmd::Removed(a, Ok(())) => {
                self.accounts.retain(|x| x.email != a.email);
                self.active = auth::active().or_else(|| self.accounts.first().cloned());
                self.enter_mailbox();
            }
            Cmd::Removed(_, Err(e)) => self.set_phase(Phase::Failed(e.to_string())),
            Cmd::Cleared(res) => self.mailbox.emit(mailbox::Msg::CacheCleared(res.is_ok())),
        }
    }
}
