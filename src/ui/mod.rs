//! Root relm4 component: maps the auth `Phase` onto stack pages.

mod sign_in;

use adw::prelude::*;
use relm4::adw;
use relm4::gtk;
use relm4::prelude::*;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::auth::{self, AuthError};
use sign_in::{Cmd, Msg, Phase};

pub struct App {
    phase: Phase,
    /// Set while a browser flow runs; cancelling frees the loopback port.
    cancel: Option<CancellationToken>,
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
            set_default_size: (420, 480),

            gtk::Stack {
                #[watch]
                set_visible_child_name: model.phase.page(),

                add_named[Some("restoring")] = &adw::StatusPage {
                    set_title: "Loading",
                    #[wrap(Some)]
                    set_child = &gtk::Spinner { set_spinning: true, set_height_request: 32 },
                },

                add_named[Some("signed_out")] = &adw::StatusPage {
                    set_icon_name: Some("mail-send-symbolic"),
                    set_title: "Welcome to Gears",
                    set_description: Some("Sign in to read your mail."),
                    #[wrap(Some)]
                    set_child = &gtk::Button {
                        set_label: "Sign in with Google",
                        set_halign: gtk::Align::Center,
                        add_css_class: "suggested-action",
                        add_css_class: "pill",
                        connect_clicked => Msg::SignIn,
                    },
                },

                add_named[Some("waiting")] = &adw::StatusPage {
                    set_title: "Waiting for the browser…",
                    set_description: Some("Finish signing in there, then come back."),
                    #[wrap(Some)]
                    set_child = &gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_spacing: 12,
                        gtk::Spinner { set_spinning: true, set_height_request: 32 },
                        gtk::Button {
                            set_label: "Copy link",
                            set_halign: gtk::Align::Center,
                            // Only offered once the browser was launched.
                            #[watch]
                            set_visible: model.phase.link().is_some(),
                            connect_clicked => Msg::CopyLink,
                        },
                        gtk::Button {
                            set_label: "Cancel",
                            set_halign: gtk::Align::Center,
                            connect_clicked => Msg::Cancel,
                        },
                    },
                },

                add_named[Some("signed_in")] = &adw::StatusPage {
                    set_icon_name: Some("avatar-default-symbolic"),
                    #[watch]
                    set_title: model.phase.email(),
                    #[watch]
                    set_description: Some(model.phase.name()),
                    #[wrap(Some)]
                    set_child = &gtk::Button {
                        set_label: "Sign out",
                        set_halign: gtk::Align::Center,
                        connect_clicked => Msg::SignOut,
                    },
                },

                add_named[Some("failed")] = &adw::StatusPage {
                    set_icon_name: Some("dialog-error-symbolic"),
                    set_title: "Something went wrong",
                    #[watch]
                    set_description: Some(model.phase.error()),
                    #[wrap(Some)]
                    set_child = &gtk::Button {
                        set_label: "Try again",
                        set_halign: gtk::Align::Center,
                        add_css_class: "suggested-action",
                        add_css_class: "pill",
                        connect_clicked => Msg::SignIn,
                    },
                },
            },
        }
    }

    fn init(_: (), root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let model = App { phase: Phase::Restoring, cancel: None };
        let widgets = view_output!();

        // Silent attempt; never opens a browser.
        sender.oneshot_command(async { Cmd::Restored(auth::restore().await) });

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Msg, sender: ComponentSender<Self>, _root: &Self::Root) {
        match msg {
            Msg::SignIn => {
                let cancel = CancellationToken::new();
                self.cancel = Some(cancel.clone());
                self.phase = Phase::Waiting { url: None };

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
            Msg::Cancel => {
                if let Some(c) = &self.cancel {
                    c.cancel();
                }
            }
            Msg::CopyLink => {
                if let (Some(url), Some(display)) = (self.phase.link(), gtk::gdk::Display::default()) {
                    display.clipboard().set_text(url);
                }
            }
            Msg::SignOut => {
                if let Phase::SignedIn(acct) = &self.phase {
                    let acct = acct.clone();
                    sender.oneshot_command(async move { Cmd::SignedOut(auth::sign_out(&acct).await) });
                }
            }
        }
    }

    fn update_cmd(&mut self, cmd: Cmd, _sender: ComponentSender<Self>, _root: &Self::Root) {
        match cmd {
            Cmd::Restored(Ok(Some(a))) => self.phase = Phase::SignedIn(a),
            Cmd::Restored(Ok(None)) => self.phase = Phase::SignedOut,
            Cmd::Restored(Err(e)) => self.phase = Phase::Failed(e.to_string()),

            Cmd::Event(auth::AuthEvent::BrowserOpened { url }) => {
                self.phase = Phase::Waiting { url: Some(url) };
            }

            Cmd::Done(res) => {
                self.cancel = None;
                self.phase = match res {
                    Ok(a) => Phase::SignedIn(a),
                    // Cancelling is a normal way out, not a failure.
                    Err(AuthError::Cancelled) => Phase::SignedOut,
                    Err(e) => Phase::Failed(e.to_string()),
                };
            }

            Cmd::SignedOut(Ok(())) => self.phase = Phase::SignedOut,
            Cmd::SignedOut(Err(e)) => self.phase = Phase::Failed(e.to_string()),
        }
    }
}
