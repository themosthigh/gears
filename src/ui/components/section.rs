// DUMMY
//! A heading with a chevron that shows or hides a list.

use crate::ui::icons;
use relm4::gtk;
use relm4::gtk::prelude::*;

pub struct Section {
    pub root: gtk::Box,
    pub list: gtk::ListBox,
}

const OPEN_ICON: &str = icons::chrome::CHEVRON_OPEN;
const CLOSED_ICON: &str = icons::chrome::CHEVRON_CLOSED;

impl Section {
    /// The open state lives in the widgets, so it survives list rebuilds for
    /// as long as the window does.
    pub fn new(title: &str, open: bool) -> Self {
        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");

        let revealer = gtk::Revealer::new();
        revealer.set_child(Some(&list));
        revealer.set_reveal_child(open);

        let label = gtk::Label::new(Some(title));
        label.add_css_class("heading");
        label.set_hexpand(true);
        label.set_xalign(0.0);

        let chevron = gtk::Image::from_icon_name(if open { OPEN_ICON } else { CLOSED_ICON });
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.append(&label);
        row.append(&chevron);

        let header = gtk::Button::new();
        header.set_child(Some(&row));
        header.add_css_class("flat");
        header.connect_clicked({
            let revealer = revealer.clone();
            move |_| {
                let open = !revealer.reveals_child();
                revealer.set_reveal_child(open);
                chevron.set_icon_name(Some(if open { OPEN_ICON } else { CLOSED_ICON }));
            }
        });

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&header);
        root.append(&revealer);
        Self { root, list }
    }
}
