// DUMMY
//! Flat popover entries shared by the selection toolbar and context menus.

use relm4::gtk;
use relm4::gtk::prelude::*;

/// Icon, label and an optional accelerator hint, as one flat button.
pub fn item(icon: &str, label: &str, accel: Option<&str>) -> gtk::Button {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    row.append(&gtk::Image::from_icon_name(icon));

    let text = gtk::Label::new(Some(label));
    text.set_xalign(0.0);
    text.set_hexpand(true);
    row.append(&text);

    if let Some(a) = accel {
        let hint = gtk::Label::new(Some(a));
        hint.add_css_class("dim-label");
        row.append(&hint);
    }

    let b = gtk::Button::new();
    b.set_child(Some(&row));
    b.add_css_class("flat");
    b
}

/// Rewrites the label of a button made by [`item`] (and its icon).
pub fn relabel(b: &gtk::Button, icon: &str, label: &str) {
    let Some(row) = b.child().and_downcast::<gtk::Box>() else { return };
    if let Some(i) = row.first_child().and_downcast::<gtk::Image>() {
        i.set_icon_name(Some(icon));
    }
    if let Some(l) = row.first_child().and_then(|i| i.next_sibling()).and_downcast::<gtk::Label>() {
        l.set_label(label);
    }
}

/// Tooltip of everything a read-only source cannot do.
pub const READ_ONLY_TIP: &str = "Read-only for now";

/// Greys out a write action of a read-only source and says why.
pub fn lock(w: &impl IsA<gtk::Widget>) {
    w.set_sensitive(false);
    w.set_tooltip_text(Some(READ_ONLY_TIP));
}
