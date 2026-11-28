// DUMMY
//! Compact account button for the sidebar headerbar.
//!
//! A flat button with a tiny avatar and the (truncated) address of the active account that opens a two-entry menu:
//! **Manage accounts** and **Add account**. Knows nothing about auth: it only
//! reports clicks through the `connect_*` callbacks.

use crate::ui::icons;
use relm4::adw;
use relm4::gtk;
use relm4::gtk::prelude::*;

use super::avatar;
use crate::auth::Account;

pub struct AccountSwitcher {
    /// Pack this into the headerbar next to the primary menu.
    pub root: gtk::MenuButton,
    popover: gtk::Popover,
    manage: gtk::Button,
    add: gtk::Button,
    avatar: adw::Avatar,
    email: gtk::Label,
}

/// Flat full-width button with a leading icon, used for the menu entries.
fn entry(icon: &str, title: &str) -> gtk::Button {
    let label = gtk::Label::new(Some(title));
    label.set_xalign(0.0);

    let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    content.append(&gtk::Image::from_icon_name(icon));
    content.append(&label);

    let button = gtk::Button::new();
    button.set_child(Some(&content));
    button.add_css_class("flat");
    button
}

impl AccountSwitcher {
    pub fn new() -> Self {
        // NOTE: tiny on purpose, so it fits the headerbar next to the menu button.
        let avatar = avatar::avatar("", avatar::TINY);

        let manage = entry(icons::account::ACCOUNTS, "Manage accounts");
        let add = entry(icons::account::ADD, "Add account");

        let body = gtk::Box::new(gtk::Orientation::Vertical, 2);
        body.append(&manage);
        body.append(&add);

        let popover = gtk::Popover::new();
        popover.set_child(Some(&body));

        let root = gtk::MenuButton::new();
        root.set_popover(Some(&popover));
        // Flat button: the avatar and the address, no background. The address
        // is truncated so a long one cannot push the headerbar apart.
        let email = gtk::Label::new(None);
        email.set_ellipsize(gtk::pango::EllipsizeMode::End);
        email.set_max_width_chars(16);
        email.add_css_class("caption");
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        content.append(&avatar);
        content.append(&email);
        root.set_child(Some(&content));
        root.add_css_class("flat");
        root.set_tooltip_text(Some("Manage accounts"));

        Self { root, popover, manage, add, avatar, email }
    }

    /// Shows the active account's initials; blank when signed out.
    pub fn set_active(&self, active: Option<&Account>) {
        let email = active.map_or("", |a| a.email.as_str());
        avatar::set_identity(&self.avatar, email);
        self.email.set_label(email);
        self.email.set_tooltip_text(Some(email));
    }

    pub fn connect_manage(&self, f: impl Fn() + 'static) {
        Self::wire(&self.manage, &self.popover, f);
    }

    pub fn connect_add(&self, f: impl Fn() + 'static) {
        Self::wire(&self.add, &self.popover, f);
    }

    /// Closes the popover first, so a dialog opened by `f` is not covered by it.
    fn wire(button: &gtk::Button, popover: &gtk::Popover, f: impl Fn() + 'static) {
        let popover = popover.clone();
        button.connect_clicked(move |_| {
            popover.popdown();
            f();
        });
    }
}
