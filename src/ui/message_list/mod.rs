// DUMMY
//! Message list pane: date-grouped rows, selection toolbar, paged loading.

mod actions;
mod auto_read;
mod undo;
mod bulk;
mod context_menu;
mod filter;
mod first_page;
mod menu_popover;
mod footer;
mod helpers;
mod live;
mod loading;
mod paging;
mod reconcile;
mod row;
mod row_actions;
mod scope;
mod search;
mod selection;
mod state;
mod toolbar;
mod update;
mod wiring;

use crate::ui::icons;
use std::sync::Arc;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use super::components::status;
use crate::mail::MailSource;
use filter::FilterSwitcher;
use state::Cmd;

pub use paging::OFFLINE_TOAST;
pub use state::{MessageList, Msg, Out};

#[relm4::component(pub)]
impl Component for MessageList {
    type Init = Arc<dyn MailSource>;
    type Input = Msg;
    type Output = Out;
    type CommandOutput = Cmd;

    view! {
        adw::ToolbarView {
            add_css_class: crate::ui::reader::palette::side::LIST_CLASS,

            // The header's whole content changes while rows are selected.
            add_top_bar = &gtk::Stack {
                set_transition_type: gtk::StackTransitionType::Crossfade,
                #[watch]
                set_visible_child_name: if model.selection.is_empty() { "normal" } else { "select" },

                add_named[Some("normal")] = &adw::HeaderBar {
                    pack_start = &gtk::Button {
                        add_css_class: "flat",
                        set_icon_name: icons::chrome::SIDEBAR,
                        set_tooltip_text: Some("Toggle sidebar"),
                        connect_clicked => Msg::ToggleSidebar,
                    },

                    // The search entry lives on its own row below this header.
                    #[wrap(Some)]
                    set_title_widget = &gtk::Label {
                        add_css_class: "title",
                        #[watch]
                        set_label: &model.view_name,
                    },

                    // NOTE: a plain button; the open search bar is the state, so no checked background.
                    pack_end = &gtk::Button {
                        add_css_class: "flat",
                        set_icon_name: icons::chrome::SEARCH,
                        set_tooltip_text: Some("Search (Ctrl+F)"),
                        connect_clicked => Msg::ToggleSearch,
                    },
                },
                add_named[Some("select")] = model.toolbar.widget(),
            },

            // Row 2: the search input, revealed by the header's search toggle.
            add_top_bar = &gtk::SearchBar {
                #[watch]
                set_search_mode: model.search_open,

                #[wrap(Some)]
                #[name = "search"]
                set_child = &gtk::SearchEntry {
                    set_hexpand: true,
                    #[watch]
                    set_placeholder_text: Some(&format!("Search {}", model.view_name)),
                    connect_search_changed[sender] => move |e| {
                        sender.input(Msg::SearchChanged(e.text().to_string()));
                    },
                    connect_stop_search => Msg::SearchToggled(false),
                },
            },

            #[wrap(Some)]
            set_content = &gtk::Stack {
                #[watch]
                set_visible_child_name: model.page(),

                add_named[Some("loading")] = &status::loading(),
                add_named[Some("empty")] = &status::empty(icons::message::UNREAD, "No messages", None),
                add_named[Some("error")] = &adw::StatusPage {
                    set_icon_name: Some(icons::status::ERROR),
                    set_title: "Could not load messages",
                    #[watch]
                    set_description: Some(model.error()),
                    #[wrap(Some)]
                    set_child = &gtk::Button {
                        set_label: "Try again",
                        set_halign: gtk::Align::Center,
                        add_css_class: "pill",
                        connect_clicked => Msg::Refresh,
                    },
                },
                #[name = "scroller"]
                add_named[Some("list")] = &gtk::ScrolledWindow {
                    set_hscrollbar_policy: gtk::PolicyType::Never,

                    #[name = "holder"]
                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,

                        #[name = "list_box"]
                        gtk::ListBox {
                            add_css_class: "navigation-sidebar",
                            connect_row_activated[sender] => move |_, r| {
                                sender.input(Msg::Activated(r.widget_name().into()));
                            },
                        },
                    },
                },
            },

            add_bottom_bar = model.switcher.widget(),
        }
    }

    fn init(source: Self::Init, root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let switcher = FilterSwitcher::builder().launch(()).forward(sender.input_sender(), Msg::FilterChanged);
        let model = MessageList::new(source, switcher, &sender);
        let widgets = view_output!();
        model.toolbar.set_caps(model.flags, !model.read_only);
        widgets.holder.append(model.footer.widget());

        wiring::date_headers(&widgets.list_box, model.days.clone());

        wiring::connect_scrolling(&widgets.scroller, &sender);
        wiring::install_shortcuts(&root, &widgets.scroller, model.selecting.clone(), &sender);

        ComponentParts { model, widgets }
    }

    fn update_with_view(
        &mut self,
        widgets: &mut Self::Widgets,
        msg: Msg,
        sender: ComponentSender<Self>,
        root: &Self::Root,
    ) {
        self.handle(widgets, msg, &sender, root);
        self.report_busy(&sender);
        self.update_view(widgets, sender.clone());
        self.sync_rows(widgets, &sender);
    }

    fn update_cmd_with_view(
        &mut self,
        widgets: &mut Self::Widgets,
        cmd: Cmd,
        sender: ComponentSender<Self>,
        _root: &Self::Root,
    ) {
        self.handle_cmd(cmd, &sender);
        self.report_busy(&sender);
        self.update_view(widgets, sender.clone());
        self.sync_rows(widgets, &sender);
    }
}
