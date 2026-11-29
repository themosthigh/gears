//! The Compose button at the top of the sidebar's content.

use relm4::adw;
use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::state::{Out, Sidebar};
use crate::ui::icons;

/// A full-width pill button (pencil and "Compose") that asks the mailbox to
/// open the new-message window.
// NOTE: only the standard `suggested-action` and `pill` classes; the sidebar's
// fixed grey palette paints its own layers and leaves buttons to the theme.
// It stays insensitive until an account is active (see `Sidebar::rebuild`).
pub(super) fn build(sender: &ComponentSender<Sidebar>) -> gtk::Button {
    let content = adw::ButtonContent::builder().icon_name(icons::compose::COMPOSE).label("Compose").build();
    let b = gtk::Button::new();
    b.set_child(Some(&content));
    b.add_css_class("suggested-action");
    b.add_css_class("pill");
    b.set_halign(gtk::Align::Fill);
    b.set_hexpand(true);
    b.set_margin_bottom(6);
    b.set_tooltip_text(Some("Compose a new message (Ctrl+N)"));
    b.update_property(&[gtk::accessible::Property::Label("Compose")]);
    b.set_sensitive(false);

    let out = sender.output_sender().clone();
    b.connect_clicked(move |_| out.emit(Out::Compose));
    b
}

#[cfg(test)]
#[path = "gui_probe_compose_tests.rs"]
mod gui_probe;
