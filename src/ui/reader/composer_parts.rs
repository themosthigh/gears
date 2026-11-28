// DUMMY
//! Widgets of the reply input, assembled but not yet wired. The editor, the
//! format bar and the link popover are not here: they are created on first
//! use (see `composer_editor`).
//!
//! ```text
//!  (avatar)  .--------------------------------------------.
//!            | [reply v]  ana@x.io, bo@x.io           [out] |
//!            | (editor)                                     |
//!            | [•••]  (quoted original, when shown)         |
//!            | [file.pdf 1.2 MB x]                          |
//!            | (Aa bar: font | size | B I U colour | ...)    |
//!            | [ Send ] [Aa] [clip] [link] [more]    [bin]  |
//!            '--------------------------------------------'
//! ```

use crate::ui::components::avatar;
use crate::ui::icons;
use relm4::gtk;
use relm4::gtk::prelude::*;

use super::composer_layout::Mode;

pub struct Parts {
    pub root: gtk::Box,
    pub avatar: relm4::adw::Avatar,
    /// The resting one-line pill; stands in for the editor until it is needed.
    pub rest: gtk::Button,
    pub hint: gtk::Label,
    /// Everything of the expanded card; hidden while resting.
    pub open: gtk::Box,
    pub addr: gtk::Entry,
    pub mode_btn: gtk::MenuButton,
    pub menu: gtk::Box,
    pub pop: gtk::Popover,
    pub popout: gtk::Button,
    /// Holds the editor once it exists.
    pub editor_box: gtk::Box,
    pub chip: gtk::ToggleButton,
    pub files: gtk::Box,
    pub files_note: gtk::Label,
    /// Holds the format bar once it exists.
    pub bar_slot: gtk::Box,
    pub actions: gtk::Box,
    pub send: gtk::Button,
    pub aa: gtk::ToggleButton,
    pub attach: gtk::Button,
    pub spell: gtk::CheckButton,
    pub discard: gtk::Button,
}

/// A flat icon button with its accessible name.
fn flat(icon: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icon);
    b.add_css_class("flat");
    b.set_tooltip_text(Some(tip));
    b.update_property(&[gtk::accessible::Property::Label(tip)]);
    b.set_focus_on_click(false);
    b
}

fn more_menu() -> (gtk::MenuButton, gtk::CheckButton) {
    let spell = gtk::CheckButton::with_label("Check spelling");
    spell.set_active(true);
    // TODO: plain-text mode (send text/plain only); needs the editor to export text.
    let plain = gtk::Button::with_label("Plain text mode");
    plain.add_css_class("flat");
    plain.set_sensitive(false);
    plain.set_tooltip_text(Some("Not available yet"));

    let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
    col.set_margin_top(6);
    col.set_margin_bottom(6);
    col.set_margin_start(6);
    col.set_margin_end(6);
    col.append(&spell);
    col.append(&plain);

    let pop = gtk::Popover::new();
    pop.set_child(Some(&col));
    let m = gtk::MenuButton::new();
    m.set_icon_name(icons::chrome::MORE);
    m.set_popover(Some(&pop));
    m.add_css_class("flat");
    m.set_focus_on_click(false);
    m.set_tooltip_text(Some("More options"));
    m.update_property(&[gtk::accessible::Property::Label("More options")]);
    (m, spell)
}

pub fn build() -> Parts {
    let hint = gtk::Label::new(None);
    hint.add_css_class("dim-label");
    hint.set_xalign(0.0);
    let rest = gtk::Button::new();
    rest.set_child(Some(&hint));
    rest.add_css_class("flat");
    rest.add_css_class("reply-rest");
    rest.update_property(&[gtk::accessible::Property::Label("Write a reply")]);

    let mode_btn = gtk::MenuButton::new();
    mode_btn.set_icon_name(icons::message::REPLY);
    mode_btn.set_always_show_arrow(true);
    mode_btn.add_css_class("flat");
    mode_btn.set_focus_on_click(false);
    mode_btn.set_tooltip_text(Some(Mode::Reply.label()));
    mode_btn.update_property(&[gtk::accessible::Property::Label("Reply mode")]);
    let pop = gtk::Popover::new();
    let menu = gtk::Box::new(gtk::Orientation::Vertical, 0);
    pop.set_child(Some(&menu));
    mode_btn.set_popover(Some(&pop));

    let addr = gtk::Entry::new();
    addr.add_css_class("reply-addr");
    addr.set_hexpand(true);
    addr.set_valign(gtk::Align::Center);
    addr.set_input_purpose(gtk::InputPurpose::Email);
    addr.update_property(&[gtk::accessible::Property::Label("Recipients")]);
    addr.set_tooltip_text(Some("Recipients, separated by commas"));

    let popout = flat(icons::compose::POPOUT, "Open in a separate window");
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    for w in [mode_btn.upcast_ref::<gtk::Widget>(), addr.upcast_ref(), popout.upcast_ref()] {
        top.append(w);
    }

    let editor_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    editor_box.set_hexpand(true);

    let chip = gtk::ToggleButton::with_label("\u{2022}\u{2022}\u{2022}");
    chip.add_css_class("fold-chip");
    chip.set_halign(gtk::Align::Start);
    chip.set_visible(false);
    chip.set_tooltip_text(Some("Show quoted text"));
    chip.update_property(&[gtk::accessible::Property::Label("Show quoted text")]);

    let files = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let files_note = gtk::Label::new(None);
    files_note.set_xalign(0.0);
    files_note.set_wrap(true);
    files_note.add_css_class("error");
    files_note.set_visible(false);

    let bar_slot = gtk::Box::new(gtk::Orientation::Vertical, 0);

    let send = gtk::Button::with_label("Send");
    send.add_css_class("suggested-action");
    send.add_css_class("pill");
    send.update_property(&[gtk::accessible::Property::Label("Send")]);
    let aa = gtk::ToggleButton::with_label("Aa");
    aa.add_css_class("flat");
    aa.set_focus_on_click(false);
    aa.set_tooltip_text(Some("Formatting options"));
    aa.update_property(&[gtk::accessible::Property::Label("Show formatting bar")]);
    let attach = flat(icons::compose::ATTACH, "Attach files");
    let (more, spell) = more_menu();
    let discard = flat(icons::compose::DISCARD, "Discard draft");

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    for w in [send.upcast_ref::<gtk::Widget>(), aa.upcast_ref(), attach.upcast_ref(), more.upcast_ref(), spacer.upcast_ref(), discard.upcast_ref()] {
        actions.append(w);
    }

    let open = gtk::Box::new(gtk::Orientation::Vertical, 6);
    for w in [top.upcast_ref::<gtk::Widget>(), editor_box.upcast_ref(), chip.upcast_ref(), files.upcast_ref(), files_note.upcast_ref(), bar_slot.upcast_ref(), actions.upcast_ref()] {
        open.append(w);
    }
    open.set_visible(false);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("reply-card");
    card.set_hexpand(true);
    card.append(&rest);
    card.append(&open);

    // NOTE: the avatar sits outside the card, at its top left, as in Gmail.
    let avatar = avatar::build("", avatar::Size::Card);
    avatar.set_valign(gtk::Align::Start);
    avatar.set_margin_top(4);

    let root = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    root.set_margin_top(8);
    root.set_margin_bottom(8);
    root.set_margin_start(12);
    root.set_margin_end(12);
    root.append(&avatar);
    root.append(&card);

    Parts { root, avatar, rest, hint, open, addr, mode_btn, menu, pop, popout, editor_box, chip, files, files_note, bar_slot, actions, send, aa, attach, spell, discard }
}
