// DUMMY
//! Widgets of the reply input, assembled but not yet wired.

use crate::ui::icons;
use relm4::gtk;
use relm4::gtk::prelude::*;

use super::composer_layout::Mode;

pub const MAX_HEIGHT: i32 = 160;

pub struct Parts {
    pub root: gtk::Box,
    pub trail: gtk::Box,
    pub bottom: gtk::Box,
    pub bottom_end: gtk::Box,
    pub mode_btn: gtk::MenuButton,
    pub send: gtk::Button,
    pub expand: gtk::Button,
    pub scroll: gtk::ScrolledWindow,
    pub view: gtk::TextView,
    pub hint: gtk::Label,
    /// Holds the Reply / Reply all entries; filled by the wiring.
    pub menu: gtk::Box,
    pub pop: gtk::Popover,
}

fn round_button(icon: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icon);
    b.add_css_class("circular");
    b.set_tooltip_text(Some(tip));
    b.set_valign(gtk::Align::End);
    b
}

pub fn build() -> Parts {
        let view = gtk::TextView::new();
        view.set_wrap_mode(gtk::WrapMode::WordChar);
        view.set_top_margin(8);
        view.set_bottom_margin(8);
        view.set_left_margin(10);
        view.set_right_margin(10);
        view.add_css_class("reply-text");

        let scroll = gtk::ScrolledWindow::new();
        scroll.set_child(Some(&view));
        scroll.set_hexpand(true);
        scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroll.set_propagate_natural_height(true);

        // TextView has no placeholder, so a dim label floats over it.
        let hint = gtk::Label::new(None);
        hint.add_css_class("dim-label");
        hint.set_halign(gtk::Align::Start);
        hint.set_valign(gtk::Align::Start);
        hint.set_margin_start(10);
        hint.set_margin_top(8);
        hint.set_can_target(false);
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&scroll));
        overlay.add_overlay(&hint);
        overlay.set_hexpand(true);

        let expand = round_button(icons::compose::EXPAND, "Taller input");
        expand.add_css_class("flat");
        expand.set_valign(gtk::Align::Start);
        expand.set_visible(false);

        let send = round_button(icons::compose::SEND, "Send");
        send.add_css_class("suggested-action");
        send.set_visible(false);

        let mode_btn = gtk::MenuButton::new();
        mode_btn.set_label(Mode::Reply.label());
        mode_btn.set_always_show_arrow(true);
        mode_btn.add_css_class("flat");
        mode_btn.set_valign(gtk::Align::End);
        let pop = gtk::Popover::new();
        let menu = gtk::Box::new(gtk::Orientation::Vertical, 0);
        pop.set_child(Some(&menu));
        mode_btn.set_popover(Some(&pop));

        let trail = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        trail.set_valign(gtk::Align::End);
        for w in [expand.upcast_ref::<gtk::Widget>(), mode_btn.upcast_ref(), send.upcast_ref()] {
            trail.append(w);
        }
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        row.append(&overlay);
        row.append(&trail);

        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        let bottom_end = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let bottom = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        bottom.append(&spacer);
        bottom.append(&bottom_end);
        bottom.set_visible(false);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("reply-pill");
        root.set_margin_top(8);
        root.set_margin_bottom(8);
        root.set_margin_start(12);
        root.set_margin_end(12);
        root.append(&row);
        root.append(&bottom);

    Parts { root, trail, bottom, bottom_end, mode_btn, send, expand, scroll, view, hint, menu, pop }
}
