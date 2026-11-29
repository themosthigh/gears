// DUMMY
//! The three-pane mailbox: sidebar, message list and reader.
//!
//! Panes only talk through their `Out` messages; this page is the one place
//! that connects them.

use std::sync::Arc;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::prelude::*;

use crate::auth::Account;
use crate::mail::MailSource;
use crate::ui::components::toast;
use super::pane_widths::{LIST_MAX, LIST_MIN, SIDEBAR_WIDTH};
use super::{breakpoints, cache_notice, pane_fit, pane_widths};
use crate::ui::dialogs::remove_account;
use crate::ui::message_list::{self, MessageList};
use crate::ui::reader::{self, MessageView};
use crate::ui::sidebar::{self, Sidebar};

pub struct Mailbox {
    pub(super) active: Option<Account>,
    pub(super) source: Arc<dyn MailSource>,
    pub(super) sidebar: Controller<Sidebar>,
    pub(super) list: Controller<MessageList>,
    pub(super) reader: Controller<MessageView>,
}

#[derive(Debug)]
pub enum Msg {
    /// Entering the mailbox, or the account set changed.
    Open { accounts: Vec<Account>, active: Account },
    FocusSearch,
    Compose,
    Sidebar(sidebar::Out),
    List(message_list::Out),
    Reader(reader::Out),
    RemoveConfirmed(Account),
    CacheCleared(bool),
}

#[derive(Debug)]
pub enum Out {
    AddAccount,
    Switched(Account),
    Remove(Account),
}

#[relm4::component(pub)]
impl Component for Mailbox {
    type Init = Arc<dyn MailSource>;
    type Input = Msg;
    type Output = Out;
    type CommandOutput = ();

    view! {
        // Breakpoints are relative to this widget, not the window.
        adw::BreakpointBin {
            set_width_request: 360,
            set_height_request: 294,

            #[wrap(Some)]
            #[name = "toasts"]
            set_child = &adw::ToastOverlay {
              #[wrap(Some)]
              #[name = "outer"]
              set_child = &adw::OverlaySplitView {
                set_min_sidebar_width: SIDEBAR_WIDTH,
                set_max_sidebar_width: SIDEBAR_WIDTH,
                set_sidebar: Some(model.sidebar.widget()),

                #[wrap(Some)]
                #[name = "inner"]
                set_content = &adw::NavigationSplitView {
                    set_min_sidebar_width: LIST_MIN,
                    set_max_sidebar_width: LIST_MAX,
                    // NOTE: the fraction is driven by `pane_fit` from the window width.
                    set_sidebar_width_fraction: 0.5,
                    #[wrap(Some)]
                    set_sidebar = &adw::NavigationPage {
                        set_title: "Messages",
                        set_child: Some(model.list.widget()),
                    },
                    #[wrap(Some)]
                    set_content = &adw::NavigationPage {
                        set_title: "Message",
                        set_child: Some(model.reader.widget()),
                    },
                },
              },
            },
        }
    }

    fn init(source: Self::Init, root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let sidebar = Sidebar::builder().launch(source.clone()).forward(sender.input_sender(), Msg::Sidebar);
        let list = MessageList::builder().launch(source.clone()).forward(sender.input_sender(), Msg::List);
        let reader = MessageView::builder().launch(source.clone()).forward(sender.input_sender(), Msg::Reader);

        let model = Mailbox { active: None, source, sidebar, list, reader };
        let widgets = view_output!();

        // Narrow windows: the sidebar becomes an overlay, then the list and
        // reader collapse into a stack with a back button.
        // Widths are `max-width`, inclusive: one sp less than the first wide width.
        let overlay = format!("{}sp", pane_widths::overlay_below() - 1.0);
        let stack = format!("{}sp", pane_widths::stack_below() - 1.0);
        breakpoints::add_collapse_breakpoint(&root, &overlay, &widgets.outer, None);
        breakpoints::add_collapse_breakpoint(&root, &stack, &widgets.outer, Some(&widgets.inner));
        pane_fit::track(&root, &widgets.inner);

        ComponentParts { model, widgets }
    }

    fn update_with_view(
        &mut self,
        widgets: &mut Self::Widgets,
        msg: Msg,
        sender: ComponentSender<Self>,
        root: &Self::Root,
    ) {
        match msg {
            Msg::Open { accounts, active } => {
                self.active = Some(active.clone());
                self.sidebar.emit(sidebar::Msg::SetAccounts { accounts, active: Some(active) });
                self.show_view("inbox", "Inbox");
            }
            Msg::FocusSearch => self.list.emit(message_list::Msg::OpenSearch),
            Msg::Compose | Msg::Sidebar(sidebar::Out::Compose) => self.compose(root, &widgets.toasts),
            Msg::CacheCleared(ok) => cache_notice::show(&widgets.toasts, &self.list, ok),

            Msg::Sidebar(sidebar::Out::ViewSelected { id, name }) => {
                self.show_view(&id, &name);
                // On narrow windows the sidebar is an overlay: get out of the way.
                if widgets.outer.is_collapsed() {
                    widgets.outer.set_show_sidebar(false);
                }
                widgets.inner.set_show_content(false);
            }
            Msg::Sidebar(sidebar::Out::AccountSwitched(a)) => {
                // NOTE: the sidebar already reloaded itself; the list and the reader still show the old account.
                self.switch_account(&a);
                widgets.inner.set_show_content(false);
                let _ = sender.output(Out::Switched(a));
            }
            Msg::Sidebar(sidebar::Out::Refresh) => self.list.emit(message_list::Msg::Refresh),
            Msg::Sidebar(sidebar::Out::AddAccount) => drop(sender.output(Out::AddAccount)),
            Msg::Sidebar(sidebar::Out::RemoveAccount(a)) => {
                let (s, acct) = (sender.clone(), a.clone());
                remove_account::confirm(root, &a.email, move || s.input(Msg::RemoveConfirmed(acct.clone())));
            }
            Msg::RemoveConfirmed(a) => drop(sender.output(Out::Remove(a))),

            Msg::List(message_list::Out::ToggleSidebar) => {
                widgets.outer.set_show_sidebar(!widgets.outer.shows_sidebar());
            }
            Msg::List(message_list::Out::Selected(summary)) => {
                if let Some(account) = self.active.clone() {
                    self.reader.emit(reader::Msg::Show { account, summary });
                    widgets.inner.set_show_content(true);
                }
            }

            Msg::List(message_list::Out::Cleared) => {
                self.reader.emit(reader::Msg::Clear);
                widgets.inner.set_show_content(false);
            }
            Msg::List(message_list::Out::Updated(s)) => self.reader.emit(reader::Msg::Sync(s)),
            Msg::List(message_list::Out::Reply) => self.reader.emit(reader::Msg::FocusComposer),
            Msg::List(message_list::Out::UnreadDelta { view, delta }) => {
                self.sidebar.emit(sidebar::Msg::AdjustUnread { view, delta });
            }
            Msg::List(message_list::Out::Busy(b)) => self.sidebar.emit(sidebar::Msg::SetRefreshing(b)),
            Msg::List(message_list::Out::NewMail) => self.sidebar.emit(sidebar::Msg::RefreshCounts),
            Msg::List(message_list::Out::Toast { text, undo }) => {
                let t = match undo {
                    Some(op) => {
                        let list = self.list.sender().clone();
                        toast::undo(&text, move || list.emit(message_list::Msg::Undo(op)))
                    }
                    None => toast::info(&text),
                };
                widgets.toasts.add_toast(t);
            }
            Msg::Reader(reader::Out::Toast(text)) => widgets.toasts.add_toast(toast::info(&text)),

            Msg::Reader(reader::Out::StarChanged(id, v)) => self.list.emit(message_list::Msg::SetStar(id, v)),
            Msg::Reader(reader::Out::UnreadChanged(id, v)) => self.list.emit(message_list::Msg::SetUnread(id, v)),
        }
    }
}
