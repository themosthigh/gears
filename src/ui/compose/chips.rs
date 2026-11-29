//! The chip of one attached file (name, size, remove), shared by the inline
//! reply and the new-message window.

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::ui::icons;

/// A chip for `name` of `size` bytes; `on_remove` runs when its x is clicked.
pub fn chip(name: &str, size: u64, on_remove: impl Fn() + 'static) -> gtk::Box {
    let chip = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    chip.add_css_class("attachment-chip");

    let label = gtk::Label::new(Some(&format!("{name} ({})", gtk::glib::format_size(size))));
    label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    label.set_max_width_chars(28);

    let rm = gtk::Button::from_icon_name(icons::chrome::CLOSE);
    rm.add_css_class("flat");
    rm.add_css_class("circular");
    let tip = format!("Remove {name}");
    rm.set_tooltip_text(Some(&tip));
    rm.update_property(&[gtk::accessible::Property::Label(&tip)]);
    rm.connect_clicked(move |_| on_remove());

    chip.append(&label);
    chip.append(&rm);
    chip
}
