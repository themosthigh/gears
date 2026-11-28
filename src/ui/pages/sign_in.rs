// DUMMY
//! Sign-in pages: restoring, signed out, waiting for the browser, failed.

use crate::ui::icons;
use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

/// What the page should show; the root decides from its `Phase`.
#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Restoring,
    SignedOut,
    Waiting { has_link: bool },
    /// `can_go_back` is true when other accounts exist to return to.
    Failed { error: String, can_go_back: bool },
}

impl Page {
    fn name(&self) -> &'static str {
        match self {
            Page::Restoring => "restoring",
            Page::SignedOut => "signed_out",
            Page::Waiting { .. } => "waiting",
            Page::Failed { .. } => "failed",
        }
    }
}

pub struct SignInPages {
    page: Page,
}

#[derive(Debug)]
pub enum Msg {
    Show(Page),
    SignIn,
    Cancel,
    CopyLink,
    Back,
}

/// User intent, forwarded to the root which owns the auth flow.
#[derive(Debug)]
pub enum Out {
    SignIn,
    Cancel,
    CopyLink,
    Back,
}

#[relm4::component(pub)]
impl SimpleComponent for SignInPages {
    type Init = ();
    type Input = Msg;
    type Output = Out;

    view! {
        adw::ToolbarView {
            add_top_bar = &adw::HeaderBar {
                add_css_class: "flat",
                set_show_title: false,
            },

            #[wrap(Some)]
            set_content = &gtk::Stack {
                #[watch]
                set_visible_child_name: model.page.name(),

                add_named[Some("restoring")] = &adw::StatusPage {
                    set_title: "Loading",
                    #[wrap(Some)]
                    set_child = &gtk::Spinner { set_spinning: true, set_height_request: 32 },
                },

                add_named[Some("signed_out")] = &adw::StatusPage {
                    set_icon_name: Some(icons::account::APP),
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
                            set_visible: matches!(model.page, Page::Waiting { has_link: true }),
                            connect_clicked => Msg::CopyLink,
                        },
                        gtk::Button {
                            set_label: "Cancel",
                            set_halign: gtk::Align::Center,
                            connect_clicked => Msg::Cancel,
                        },
                    },
                },

                add_named[Some("failed")] = &adw::StatusPage {
                    set_icon_name: Some(icons::status::ERROR),
                    set_title: "Something went wrong",
                    #[watch]
                    set_description: Some(match &model.page {
                        Page::Failed { error, .. } => error.as_str(),
                        _ => "",
                    }),
                    #[wrap(Some)]
                    set_child = &gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_spacing: 12,
                        gtk::Button {
                            set_label: "Try again",
                            set_halign: gtk::Align::Center,
                            add_css_class: "suggested-action",
                            add_css_class: "pill",
                            connect_clicked => Msg::SignIn,
                        },
                        gtk::Button {
                            set_label: "Back to mail",
                            set_halign: gtk::Align::Center,
                            #[watch]
                            set_visible: matches!(model.page, Page::Failed { can_go_back: true, .. }),
                            connect_clicked => Msg::Back,
                        },
                    },
                },
            },
        }
    }

    fn init(_: (), root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let model = SignInPages { page: Page::Restoring };
        let widgets = view_output!();
        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Msg, sender: ComponentSender<Self>) {
        let out = match msg {
            Msg::Show(p) => {
                self.page = p;
                return;
            }
            Msg::SignIn => Out::SignIn,
            Msg::Cancel => Out::Cancel,
            Msg::CopyLink => Out::CopyLink,
            Msg::Back => Out::Back,
        };
        let _ = sender.output(out);
    }
}
