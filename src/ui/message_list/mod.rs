// DUMMY
//! Message list pane: date-grouped rows, selection toolbar, paged loading.

mod actions;
mod bulk;
mod context_menu;
mod filter;
mod menu_popover;
mod footer;
mod paging;
mod reconcile;
mod row;
mod selection;
mod state;
mod toolbar;
mod update;
mod wiring;

use std::rc::Rc;
use std::sync::Arc;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use super::components::status;
use crate::mail::MailSource;
use filter::{Filter, FilterSwitcher};
use state::{Cmd, Load};

pub use state::{MessageList, Msg, Out};

#[relm4::component(pub)]
impl Component for MessageList {
    type Init = Arc<dyn MailSource>;
    type Input = Msg;
    type Output = Out;
    type CommandOutput = Cmd;

    view! {
        adw::ToolbarView {
            // The header's whole content changes while rows are selected.
            add_top_bar = &gtk::Stack {
                set_transition_type: gtk::StackTransitionType::Crossfade,
                #[watch]
                set_visible_child_name: if model.selection.is_empty() { "normal" } else { "select" },

                add_named[Some("normal")] = &adw::HeaderBar {
                    pack_start = &gtk::Button {
                        set_icon_name: "sidebar-show-symbolic",
                        set_tooltip_text: Some("Toggle sidebar"),
                        connect_clicked => Msg::ToggleSidebar,
                    },
                    pack_start = &gtk::Button {
                        set_icon_name: "view-refresh-symbolic",
                        set_tooltip_text: Some("Refresh"),
                        connect_clicked => Msg::Refresh,
                    },

                    // The search entry takes the slot where a title would be.
                    #[wrap(Some)]
                    set_title_widget = &gtk::Stack {
                        #[watch]
                        set_visible_child_name: if model.search_open { "search" } else { "title" },

                        add_named[Some("title")] = &gtk::Label {
                            add_css_class: "title",
                            #[watch]
                            set_label: &model.view_name,
                        },
                        #[name = "search"]
                        add_named[Some("search")] = &gtk::SearchEntry {
                            set_hexpand: true,
                            #[watch]
                            set_placeholder_text: Some(&format!("Search {}", model.view_name)),
                            connect_search_changed[sender] => move |e| {
                                sender.input(Msg::SearchChanged(e.text().to_string()));
                            },
                            connect_stop_search => Msg::SearchToggled(false),
                        },
                    },

                    pack_end = &gtk::ToggleButton {
                        set_icon_name: "system-search-symbolic",
                        set_tooltip_text: Some("Search (Ctrl+F)"),
                        #[watch]
                        set_active: model.search_open,
                        connect_toggled[sender] => move |b| sender.input(Msg::SearchToggled(b.is_active())),
                    },
                },
                add_named[Some("select")] = model.toolbar.widget(),
            },

            #[wrap(Some)]
            set_content = &gtk::Stack {
                #[watch]
                set_visible_child_name: model.page(),

                add_named[Some("loading")] = &status::loading(),
                add_named[Some("empty")] = &status::empty("mail-unread-symbolic", "No messages", None),
                add_named[Some("error")] = &adw::StatusPage {
                    set_icon_name: Some("dialog-error-symbolic"),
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

        let model = MessageList {
            source,
            account: None,
            view: "inbox".into(),
            view_name: "Inbox".into(),
            all: vec![],
            filter: Filter::All,
            query: String::new(),
            search_open: false,
            selected: None,
            selection: Default::default(),
            selecting: Rc::default(),
            folders: vec![],
            load: Load::Loading,
            pager: Default::default(),
            ops: Default::default(),
            next_op: 0,
            days: Rc::default(),
            rows: vec![],
            dirty: false,
            switcher,
            toolbar: toolbar::SelectionToolbar::new(&sender),
            footer: footer::Footer::new(&sender),
        };
        let widgets = view_output!();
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
        self.update_view(widgets, sender.clone());
        self.sync_rows(widgets, &sender);
    }
}
