// DUMMY
//! Reader pane: star / unread toggles, reply and more menu, message body.

mod attachment_files;
mod attachments;
mod body;
mod body_view;
mod card;
mod card_header;
mod composer;
mod composer_attach;
mod composer_editor;
mod composer_flush;
mod composer_layout;
mod composer_parts;
mod composer_wire;
mod ctx;
#[cfg(test)]
mod gui_probe_tests;
#[cfg(test)]
mod gui_probe_width_tests;
mod images_banner;
mod page;
pub(crate) mod palette;
mod quote;
mod send;
mod sanitize;
mod state;
mod style;
mod thread;
mod update;
mod when;
mod web_env;
mod web_setup;

use crate::ui::icons;
use std::sync::Arc;

use relm4::adw;
use relm4::gtk;
use relm4::adw::prelude::*;
use relm4::prelude::*;

use super::components::status;
use crate::mail::MailSource;
pub use state::{Cmd, MessageView, Msg, Out};
use state::State;

#[relm4::component(pub)]
impl Component for MessageView {
    type Init = Arc<dyn MailSource>;
    type Input = Msg;
    type Output = Out;
    type CommandOutput = Cmd;

    view! {
        adw::ToolbarView {
            add_top_bar = &adw::HeaderBar {
                // The subject is the heading in the body, so the title stays empty.
                set_show_title: false,

                pack_start = &gtk::ToggleButton {
                    set_icon_name: icons::message::STARRED,
                    #[watch]
                    set_tooltip_text: Some(model.flag_tip("Star")),
                    #[watch]
                    set_sensitive: model.can_flag(),
                    #[watch]
                    set_active: model.current.as_ref().is_some_and(|c| c.starred),
                    connect_toggled[sender] => move |b| sender.input(Msg::StarToggled(b.is_active())),
                },
                pack_start = &gtk::ToggleButton {
                    set_icon_name: icons::message::UNREAD,
                    #[watch]
                    set_tooltip_text: Some(model.flag_tip("Mark as unread")),
                    #[watch]
                    set_sensitive: model.can_flag(),
                    #[watch]
                    set_active: model.current.as_ref().is_some_and(|c| c.unread),
                    connect_toggled[sender] => move |b| sender.input(Msg::UnreadToggled(b.is_active())),
                },

                // TODO: Reply, Labels, Forward, Archive, Spam and Trash need a
                // writable `MailSource`; the buttons are placeholders for now.
                pack_end = &gtk::MenuButton {
                    set_icon_name: icons::chrome::MORE,
                    #[watch]
                    set_tooltip_text: Some(model.tip("More")),
                    #[watch]
                    set_sensitive: model.can_write(),
                    #[wrap(Some)]
                    set_popover = &gtk::Popover {
                        #[wrap(Some)]
                        set_child = &gtk::Box {
                            set_orientation: gtk::Orientation::Vertical,
                            gtk::Button { set_label: "Forward", add_css_class: "flat" },
                            gtk::Button { set_label: "Archive", add_css_class: "flat" },
                            gtk::Button { set_label: "Spam", add_css_class: "flat" },
                            gtk::Button { set_label: "Trash", add_css_class: "flat" },
                        },
                    },
                },
                pack_end = &gtk::Button {
                    set_icon_name: icons::folder::LABEL,
                    #[watch]
                    set_tooltip_text: Some(model.tip("Labels")),
                    #[watch]
                    set_sensitive: model.can_write(),
                },
                pack_end = &gtk::Button {
                    set_icon_name: icons::message::REPLY,
                    set_tooltip_text: Some("Reply"),
                    #[watch]
                    set_sensitive: model.current.is_some(),
                    connect_clicked => Msg::FocusComposer,
                },
            },

            // Pinned under the thread, outside the scrolling area.
            add_bottom_bar = model.reply.widget(),

            #[wrap(Some)]
            set_content = &gtk::Stack {
                #[watch]
                set_visible_child_name: model.page(),

                add_named[Some("empty")] = &status::empty(icons::message::READ, "Select a message", None),
                add_named[Some("loading")] = &status::loading(),
                add_named[Some("error")] = &adw::StatusPage {
                    set_icon_name: Some(icons::status::ERROR),
                    set_title: "Could not open the message",
                    #[watch]
                    set_description: Some(model.error()),
                    #[wrap(Some)]
                    set_child = &gtk::Button {
                        set_label: "Try again",
                        set_halign: gtk::Align::Center,
                        add_css_class: "pill",
                        connect_clicked => Msg::Retry,
                    },
                },
                #[name = "scroller"]
                add_named[Some("message")] = &gtk::ScrolledWindow {
                    // NOTE: with Never, the child's minimum width is the scroller's;
                    // nothing inside may ask for more than the pane (see body_view).
                    set_hscrollbar_policy: gtk::PolicyType::Never,
                    set_propagate_natural_width: false,
                    // The page colour of a list view, so messages read on white
                    // (dark in dark mode) like Gmail.
                    add_css_class: "view",
                    #[name = "content"]
                    #[wrap(Some)]
                    set_child = &gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_spacing: 8,
                        set_margin_vertical: 12,
                        set_margin_horizontal: 4,

                        // The subject is shown once, above the cards.
                        #[name = "subject"]
                        gtk::Label {
                            set_wrap: true,
                            // WARN: without WordChar a long subject token sets the pane's minimum width.
                            set_wrap_mode: gtk::pango::WrapMode::WordChar,
                            set_hexpand: true,
                            set_xalign: 0.0,
                            set_selectable: true,
                            add_css_class: "thread-subject",
                        },
                        #[name = "thread_box"]
                        gtk::Box {
                            set_orientation: gtk::Orientation::Vertical,
                            set_spacing: 0,
                        },
                    },
                },
            },
        }
    }

    fn init(source: Self::Init, root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        style::install(&root);
        let s = sender.clone();
        let reply = composer::ReplyBox::new(move |text, mode, line| s.input(Msg::Send(text, mode.kind(), line)));
        let s = sender.clone();
        reply.set_popout(move |html, mode, line| s.input(Msg::PopOut(html, mode.kind(), line)));
        // NOTE: replies need `send`; the placeholder buttons (More, Labels)
        // wait for forward and drafts, so they follow `drafts` instead.
        let read_only = !source.capabilities().send;
        let placeholders = source.capabilities().drafts;
        let flags = source.capabilities().flags;
        reply.set_read_only(read_only);
        let model = MessageView {
            source,
            account: None,
            current: None,
            state: State::Empty,
            thread: vec![],
            reply,
            placeholders,
            draft: None,
            flags,
            pending_focus: false,
            shown: None,
        };
        let widgets = view_output!();
        model.reply.set_visible(false);
        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Msg, sender: ComponentSender<Self>, _root: &Self::Root) {
        self.handle(msg, &sender);
    }

    fn update_cmd_with_view(
        &mut self,
        widgets: &mut Self::Widgets,
        cmd: Cmd,
        sender: ComponentSender<Self>,
        _root: &Self::Root,
    ) {
        self.handle_cmd(widgets, cmd, sender);
    }
}
