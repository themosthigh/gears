// DUMMY
//! Full-width account button for the sidebar headerbar.
//!
//! A flat button that fills the header: avatar, name over address, chevron. It
//! opens a two-entry menu: **Manage accounts** and **Add account**. Knows
//! nothing about auth: it only reports clicks through the `connect_*` callbacks.

use crate::ui::icons;
use relm4::adw;
use relm4::gtk;
use relm4::gtk::prelude::*;

use super::avatar;
use crate::auth::Account;

pub struct AccountSwitcher {
    /// Set as the headerbar's title widget so it takes all the room the menu button leaves.
    pub root: gtk::MenuButton,
    popover: gtk::Popover,
    manage: gtk::Button,
    add: gtk::Button,
    avatar: adw::Avatar,
    name: gtk::Label,
    email: gtk::Label,
}

/// The two lines of the button: the name (or the address when there is no
/// name) over the address (only when it adds something).
pub fn lines(active: Option<&Account>) -> (String, Option<String>) {
    match active {
        None => (String::new(), None),
        Some(a) => match a.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
            Some(name) => (name.to_string(), Some(a.email.clone())),
            None => (a.email.clone(), None),
        },
    }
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

/// A label that shrinks with its container and ends in an ellipsis instead of being clipped.
fn line(css: &[&str]) -> gtk::Label {
    let label = gtk::Label::new(None);
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    // NOTE: a tiny minimum width lets the header shrink; the natural width still asks for the full text.
    label.set_width_chars(1);
    for c in css {
        label.add_css_class(c);
    }
    label
}

impl AccountSwitcher {
    pub fn new() -> Self {
        let avatar = avatar::build("", avatar::Size::Header);

        let manage = entry(icons::account::ACCOUNTS, "Manage accounts");
        let add = entry(icons::account::ADD, "Add account");

        let body = gtk::Box::new(gtk::Orientation::Vertical, 2);
        body.append(&manage);
        body.append(&add);

        let popover = gtk::Popover::new();
        popover.set_child(Some(&body));

        let name = line(&["heading"]);
        let email = line(&["caption", "dim-label"]);
        let text = gtk::Box::new(gtk::Orientation::Vertical, 0);
        text.set_hexpand(true);
        text.set_valign(gtk::Align::Center);
        text.append(&name);
        text.append(&email);

        let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        content.set_hexpand(true);
        content.append(&avatar);
        content.append(&text);
        content.append(&gtk::Image::from_icon_name(icons::chrome::CHEVRON_OPEN));

        let root = gtk::MenuButton::new();
        root.set_popover(Some(&popover));
        root.set_child(Some(&content));
        root.set_hexpand(true);
        root.set_halign(gtk::Align::Fill);
        root.add_css_class("flat");
        root.add_css_class("account-switcher");
        root.set_tooltip_text(Some("Manage accounts"));

        Self { root, popover, manage, add, avatar, name, email }
    }

    /// Shows the active account; blank when signed out. The Google photo, if
    /// loaded, comes from the avatar resolver by address.
    pub fn set_active(&self, active: Option<&Account>) {
        avatar::retarget(&self.avatar, active.map_or("", |a| a.email.as_str()));

        let (first, second) = lines(active);
        self.name.set_label(&first);
        self.name.set_tooltip_text(Some(&first));
        self.email.set_label(second.as_deref().unwrap_or(""));
        // The address line takes no room when it repeats the first one.
        self.email.set_visible(second.is_some());
        self.email.set_tooltip_text(second.as_deref());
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A long address, so the tests also stand for the ellipsized case.
    fn generate_sample_account(name: Option<&str>) -> Account {
        use fake::{Fake, faker::internet::en::SafeEmail};
        let local: String = SafeEmail().fake();
        Account { email: format!("long.{local}.with.many.parts@example-company.org"), name: name.map(Into::into) }
    }

    #[test]
    fn name_over_address_when_there_is_a_name() {
        let (first, second) = lines(Some(&generate_sample_account(Some(" Ana Silva "))));
        assert_eq!(first, "Ana Silva");
        assert!(second.is_some_and(|e| e.ends_with("@example-company.org")));
    }

    #[test]
    fn address_alone_without_a_usable_name() {
        for name in [None, Some(""), Some("   ")] {
            let (first, second) = lines(Some(&generate_sample_account(name)));
            assert!(first.contains('@'));
            assert_eq!(second, None);
        }
        assert_eq!(lines(None), (String::new(), None));
    }
}
