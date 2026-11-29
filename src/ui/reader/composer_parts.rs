// DUMMY
//! Widgets of the reply input, assembled but not yet wired. The editor, the
//! format bar and the link popover are not here: they are created on first
//! use (see `composer_editor`).
//!
//! ```text
//!  .--------------------------------------------.
//!  | [reply v]  ana@x.io, bo@x.io          [bin] |
//!  | (editor)                                    |
//!  | [•••]  (quoted original, when shown)        |
//!  | [file.pdf 1.2 MB x]                         |
//!  | (Aa bar: font | size | B I U colour | ...)   |
//!  | [Aa] [clip] [link]                   [send] |
//!  '--------------------------------------------'
//! ```
//!
//! NOTE: at rest the whole bar is one flat button (see [`Parts::set_resting`]).

use crate::ui::icons;
use relm4::gtk;
use relm4::gtk::prelude::*;

use super::composer_layout::Mode;

pub struct Parts {
    pub root: gtk::Box,
    /// The bordered surface; borderless and padding-free while resting.
    pub card: gtk::Box,
    /// The resting one-line pill; stands in for the editor until it is needed.
    pub rest: gtk::Button,
    pub hint: gtk::Label,
    /// Everything of the expanded card; hidden while resting.
    pub open: gtk::Box,
    pub addr: gtk::Entry,
    pub mode_btn: gtk::MenuButton,
    pub menu: gtk::Box,
    pub pop: gtk::Popover,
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

pub fn build() -> Parts {
    let hint = gtk::Label::new(None);
    hint.add_css_class("dim-label");
    hint.set_xalign(0.0);
    let rest = gtk::Button::new();
    rest.set_child(Some(&hint));
    rest.add_css_class("flat");
    rest.add_css_class("reply-rest");
    // The same height as the list's filter bar; the card does not count when open.
    rest.set_height_request(crate::ui::components::style::BOTTOM_BAR_HEIGHT);
    rest.update_property(&[gtk::accessible::Property::Label("Write a reply")]);

    let mode_btn = gtk::MenuButton::new();
    mode_btn.set_icon_name(Mode::Reply.icon());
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

    // NOTE: Discard sits top right, where a pop-out button used to be.
    let discard = flat(icons::compose::DISCARD, "Discard draft");
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    for w in [mode_btn.upcast_ref::<gtk::Widget>(), addr.upcast_ref(), discard.upcast_ref()] {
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

    // Icon only; `Inner::refresh` keeps the tooltip ("Send (Ctrl+Enter)" when ready) and sensitivity.
    let send = gtk::Button::from_icon_name(icons::compose::SEND);
    send.add_css_class("suggested-action");
    send.set_tooltip_text(Some("Send (Ctrl+Enter)"));
    send.update_property(&[gtk::accessible::Property::Label("Send")]);
    let aa = gtk::ToggleButton::with_label("Aa");
    aa.add_css_class("flat");
    aa.set_focus_on_click(false);
    aa.set_tooltip_text(Some("Formatting options"));
    aa.update_property(&[gtk::accessible::Property::Label("Show formatting bar")]);
    let attach = flat(icons::compose::ATTACH, "Attach files");

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    for w in [aa.upcast_ref::<gtk::Widget>(), attach.upcast_ref(), spacer.upcast_ref(), send.upcast_ref()] {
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

    // NOTE: no avatar; the root's margins are set by `set_resting` so that,
    // at rest, the button reaches the edges of the bottom bar.
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    root.append(&card);

    let parts = Parts { root, card, rest, hint, open, addr, mode_btn, menu, pop, editor_box, chip, files, files_note, bar_slot, actions, send, aa, attach, discard };
    parts.set_resting(true);
    parts
}

impl Parts {
    /// Resting: one borderless, edge-to-edge click target. Open: the bordered
    /// card inset from the pane's edges.
    pub fn set_resting(&self, resting: bool) {
        let m = if resting { 0 } else { 8 };
        self.root.set_margin_top(m);
        self.root.set_margin_bottom(m);
        self.root.set_margin_start(m + if resting { 0 } else { 4 });
        self.root.set_margin_end(m + if resting { 0 } else { 4 });
        if resting { self.card.add_css_class("resting") } else { self.card.remove_css_class("resting") }
    }
}
