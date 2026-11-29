// DUMMY
//! Sidebar: smart views, collapsible Folders, bottom account switcher.

mod counts;
mod refresh;
mod row;
mod state;
mod switch;

pub use state::{Cmd, Msg, Out, Sidebar};

use crate::ui::icons;
use std::collections::HashMap;
use std::sync::Arc;

use relm4::adw;
use relm4::gtk;
use relm4::adw::prelude::*;
use relm4::prelude::*;


use super::components::account_switcher::AccountSwitcher;
use super::components::section::Section;
use super::dialogs::manage_accounts;
use super::header;
use crate::mail::MailSource;

#[relm4::component(pub)]
impl Component for Sidebar {
    type Init = Arc<dyn MailSource>;
    type Input = Msg;
    type Output = Out;
    type CommandOutput = Cmd;

    view! {
        adw::ToolbarView {
            add_css_class: crate::ui::reader::palette::side::SIDEBAR_CLASS,

            // Row 1: only Refresh (far left) and the menu (far right).
            add_top_bar = &adw::HeaderBar {
                set_show_title: false,

                // The icon turns into a spinner while the list reloads.
                // NOTE: a plain flat button; no focus ring or checked look may stick after a click.
                pack_start = &gtk::Button {
                    add_css_class: "flat",
                    set_focus_on_click: false,
                    #[watch]
                    set_tooltip_text: Some(refresh::tip(model.spin.shown())),
                    connect_clicked => Msg::Refresh,

                    #[wrap(Some)]
                    set_child = &gtk::Stack {
                        #[watch]
                        set_visible_child_name: refresh::page(model.spin.shown()),
                        add_named[Some("idle")] = &gtk::Image { set_icon_name: Some(icons::chrome::REFRESH) },
                        // NOTE: `adw::Spinner` draws itself; `gtk::Spinner` needs the theme's
                        // `process-working-symbolic`, missing from Adwaita, and showed nothing.
                        add_named[Some("busy")] = &adw::Spinner {
                            set_size_request: (16, 16),
                            set_halign: gtk::Align::Center,
                            set_valign: gtk::Align::Center,
                        },
                    },
                },

                pack_end = &gtk::MenuButton {
                    add_css_class: "flat",
                    set_icon_name: icons::chrome::MENU,
                    set_primary: true,
                    set_menu_model: Some(&header::primary_menu()),
                },
            },

            // Row 2: the account switcher spans the full width on its own row.
            add_top_bar = &gtk::Box {
                set_margin_horizontal: 6,
                set_margin_bottom: 6,
                append: &model.switcher.root,
            },

            #[wrap(Some)]
            set_content = &gtk::ScrolledWindow {
                set_hscrollbar_policy: gtk::PolicyType::Never,

                #[name = "content"]
                gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,
                    set_spacing: 6,
                    set_margin_all: 6,

                    #[name = "smart_list"]
                    gtk::ListBox { add_css_class: "navigation-sidebar" },
                },
            },
        }
    }

    fn init(source: Self::Init, root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let model = Sidebar {
            source,
            accounts: vec![],
            active: None,
            folders: vec![],
            unread: HashMap::new(),
            selected: "inbox".into(),
            error: None,
            folders_section: Section::new("Folders", true),
            switcher: AccountSwitcher::new(),
            spin: Default::default(),
        };
        let widgets = view_output!();

        widgets.content.append(&model.folders_section.root);

        // Both navigation lists report the clicked view id.
        for list in [&widgets.smart_list, &model.folders_section.list] {
            let s = sender.clone();
            list.connect_row_activated(move |_, r| s.input(Msg::ViewActivated(r.widget_name().into())));
        }
        // The switcher closes its own popover before reporting.
        let s = sender.clone();
        model.switcher.connect_add(move || s.input(Msg::AddAccount));
        let s = sender.clone();
        model.switcher.connect_manage(move || s.input(Msg::ManageAccounts));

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
            Msg::SetAccounts { accounts, active } => {
                switch::forget_removed(&self.accounts, &accounts);
                self.accounts = accounts;
                self.active = active;
                switch::reset_nav(&mut self.folders, &mut self.selected, &mut self.error);
                self.spin.reset();
                self.load(&sender);
            }
            Msg::ViewActivated(id) => {
                self.selected = id.clone();
                let name = self.folders.iter().find(|f| f.id == id).map(|f| f.name.clone());
                let _ = sender.output(Out::ViewSelected { name: name.unwrap_or_else(|| id.clone()), id });
            }
            Msg::AccountActivated(email) => {
                let acct = self.accounts.iter().find(|a| a.email == email).cloned();
                if let Some(a) = acct.filter(|a| Some(a) != self.active.as_ref()) {
                    self.switch_to(a, &sender);
                }
            }
            Msg::AdjustUnread { view, delta } => state::adjust_unread(&mut self.folders, &view, delta),
            Msg::RefreshCounts => self.refresh_counts(&sender),
            Msg::SpinMin(epoch) => self.spin.min_elapsed(epoch),
            Msg::SpinGiveUp(epoch) => self.spin.give_up(epoch),
            Msg::SetRefreshing(on) => {
                if let Some(epoch) = self.spin.list(on) {
                    self.spin_timers(epoch, &sender);
                }
            }
            // NOTE: optimistic: the spinner shows before the list answers.
            Msg::Refresh => {
                let epoch = self.spin.start();
                self.spin_timers(epoch, &sender);
                let _ = sender.output(Out::Refresh);
            }
            Msg::AddAccount => {
                let _ = sender.output(Out::AddAccount);
            }
            Msg::ManageAccounts => {
                let (s_switch, s_remove) = (sender.clone(), sender.clone());
                manage_accounts::show(
                    root,
                    &self.accounts,
                    self.active.as_ref(),
                    &self.unread,
                    move |email| s_switch.input(Msg::AccountActivated(email)),
                    move |acct| s_remove.output_sender().emit(Out::RemoveAccount(acct)),
                );
            }
        }
        self.update_view(widgets, sender);
        self.rebuild(widgets);
    }

    fn update_cmd_with_view(
        &mut self,
        widgets: &mut Self::Widgets,
        cmd: Cmd,
        sender: ComponentSender<Self>,
        _root: &Self::Root,
    ) {
        // NOTE: the saved sidebar is nearly always still right; an answer that
        // changes nothing must not rebuild the lists (it would drop the selection).
        let before = (self.folders.clone(), self.error.clone(), self.unread.clone());
        match cmd {
            // A late answer for a previously active account is ignored.
            Cmd::Saved(email, f) if self.active.as_ref().is_some_and(|a| a.email == email) => {
                self.unread.insert(email, f.iter().find(|x| x.id == "all").map_or(0, |x| x.unread));
                self.folders = f;
            }
            Cmd::Saved(..) => {}
            Cmd::Folders(email, res) if self.active.as_ref().is_some_and(|a| a.email == email) => match res {
                Ok(mut f) => {
                    // The listing carries no counts: keep the badges already shown.
                    for new in f.iter_mut().filter(|n| n.unread == 0) {
                        new.unread = self.folders.iter().find(|o| o.id == new.id).map_or(0, |o| o.unread);
                    }
                    self.folders = f;
                    // The list shows first; the badges follow.
                    self.refresh_counts(&sender);
                }
                Err(e) => self.error = Some(e.to_string()),
            },
            Cmd::Folders(..) => {}
            Cmd::Counts(email, Ok(counts)) if self.active.as_ref().is_some_and(|a| a.email == email) => {
                for f in &mut self.folders {
                    if let Some(n) = counts.get(&f.id) {
                        f.unread = *n;
                    }
                }
                self.unread.insert(email, counts.get("all").copied().unwrap_or(0));
            }
            // Missing badges are not worth an error; the next load tries again.
            Cmd::Counts(..) => {}
            Cmd::Unread(email, n) => {
                self.unread.insert(email, n);
            }
            // Only avatars change: no list rebuild.
            Cmd::Photo(email, bytes) => switch::set_photo(&email, bytes),

        }
        self.update_view(widgets, sender);
        if before != (self.folders.clone(), self.error.clone(), self.unread.clone()) {
            self.rebuild(widgets);
        }
    }
}
