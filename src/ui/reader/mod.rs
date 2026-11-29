// DUMMY
//! Reader pane: star / unread toggles, message body and the reply bar.

mod attachment_files;
mod attachments;
mod body;
// NOTE: Linux renders HTML mail in a WebKitGTK view; other platforms have no
// WebKitGTK, so `body_native` stands in under the same module name.
#[cfg(target_os = "linux")]
mod body_view;
#[cfg(not(target_os = "linux"))]
#[path = "body_native.rs"]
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
#[cfg(all(test, target_os = "linux"))]
mod gui_probe_tests;
#[cfg(all(test, target_os = "linux"))]
mod gui_probe_width_tests;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod images_banner;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod page;
pub(crate) mod palette;
mod quote;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod sanitize;
mod send;
mod state;
mod style;
mod thread;
mod update;
mod when;
#[cfg(target_os = "linux")]
mod web_env;
#[cfg(target_os = "linux")]
mod web_setup;

use crate::ui::icons;
use std::sync::Arc;
use relm4::{adw, gtk};
use relm4::adw::prelude::*;
use relm4::prelude::*;

use super::components::status;
use crate::mail::MailSource;
pub use state::{Cmd, MessageView, Msg, Out};
use state::{State, star_icon, star_tip, unread_icon, unread_tip};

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

                // NOTE: plain buttons, not toggles: the state lives in the model and shows
                // only as the icon, so no checked background can stick.
                pack_start = &gtk::Button {
                    add_css_class: "flat",
                    #[watch]
                    set_icon_name: star_icon(model.is_starred()),
                    #[watch]
                    set_tooltip_text: Some(model.flag_tip(star_tip(model.is_starred()))),
                    #[watch]
                    set_sensitive: model.can_flag(),
                    connect_clicked => Msg::ToggleStar,
                },
                pack_start = &gtk::Button {
                    add_css_class: "flat",
                    #[watch]
                    set_icon_name: unread_icon(model.is_unread()),
                    #[watch]
                    set_tooltip_text: Some(model.flag_tip(unread_tip(model.is_unread()))),
                    #[watch]
                    set_sensitive: model.can_flag(),
                    connect_clicked => Msg::ToggleUnread,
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
                #[name = "overlay"]
                add_named[Some("message")] = &gtk::Overlay {
                    #[name = "scroller"]
                    #[wrap(Some)]
                    set_child = &gtk::ScrolledWindow {
                        // NOTE: with Never the child's minimum width is the pane's (see body_view).
                        set_hscrollbar_policy: gtk::PolicyType::Never,
                        set_propagate_natural_width: false,
                        // The page colour of a list view: messages read on white, like Gmail.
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
            },
        }
    }

    fn init(source: Self::Init, root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        style::install(&root);
        let s = sender.clone();
        let reply = composer::ReplyBox::new(move |text, mode, line, files| s.input(Msg::Send(text, mode.kind(), line, files)));
        let read_only = !source.capabilities().send;
        let flags = source.capabilities().flags;
        reply.set_read_only(read_only);
        let model = MessageView {
            source,
            account: None,
            current: None,
            state: State::Empty,
            thread: vec![],
            reply,
            draft: None,
            flags,
            pending_focus: false,
            shown: None,
            pins: Default::default(),
        };
        let widgets = view_output!();
        model.pins.attach(&widgets.overlay, &widgets.scroller);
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
