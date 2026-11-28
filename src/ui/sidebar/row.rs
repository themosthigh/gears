// DUMMY
//! Row builders for the sidebar lists.

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::ui::components::badge;

fn base(id: &str) -> (gtk::ListBoxRow, gtk::Box) {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&content));
    // NOTE: the id travels in the widget name so `row-activated` can read it
    // back without a side table.
    row.set_widget_name(id);
    (row, content)
}

fn label(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_hexpand(true);
    l.set_xalign(0.0);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l
}

/// Smart view or folder: icon, name, unread pill.
pub fn nav(id: &str, icon: &str, name: &str, unread: u32) -> gtk::ListBoxRow {
    let (row, content) = base(id);
    content.append(&gtk::Image::from_icon_name(icon));
    content.append(&label(name));
    content.append(&badge::badge(unread));
    row
}
