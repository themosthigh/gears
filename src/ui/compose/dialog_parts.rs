//! Widgets of the new-message window, assembled but not yet wired.
//!
//! ```text
//!  .------------------------------------------------.
//!  |  New message / as marvin@x.io        [bin] [x]  |
//!  |  To       ana@x.io                   Cc  Bcc    |
//!  |  Cc       (revealed by the Cc link)             |
//!  |  Bcc      (revealed by the Bcc link)            |
//!  |  Subject  ...                                   |
//!  |  (editor, grows with the window)                |
//!  |  [file.pdf 1.2 MB x]   (note)                   |
//!  |  (Aa bar: font | size | B I U colour | ...)      |
//!  |  [Aa] [clip] [link]                  [> Send]   |
//!  '------------------------------------------------'
//! ```

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

use super::dialog_style::WINDOW_CLASS;
use crate::compose::check::DEFAULT_TITLE;
use crate::ui::icons;

pub struct Parts {
    pub window: adw::Window,
    pub title: adw::WindowTitle,
    pub discard: gtk::Button,
    /// Everything that locks while a send is in flight.
    pub body: gtk::Box,
    pub to: gtk::Entry,
    pub cc_row: gtk::Box,
    pub cc: gtk::Entry,
    pub bcc_row: gtk::Box,
    pub bcc: gtk::Entry,
    pub cc_link: gtk::Button,
    pub bcc_link: gtk::Button,
    pub subject: gtk::Entry,
    pub editor_box: gtk::Box,
    pub scrim: gtk::Label,
    pub files: gtk::Box,
    /// Attachment refusals and send errors, until the next action.
    pub note: gtk::Label,
    pub bar_slot: gtk::Box,
    pub actions: gtk::Box,
    pub send: gtk::Button,
    /// The Send button's two faces: icon and word, or spinner and "Sending".
    pub send_face: gtk::Stack,
    pub aa: gtk::ToggleButton,
    pub attach: gtk::Button,
}

/// An underlined address or subject field, styled like the reply's line.
fn field(label: &str, placeholder: &str, purpose: gtk::InputPurpose) -> gtk::Entry {
    let e = gtk::Entry::new();
    e.add_css_class("reply-addr");
    e.set_hexpand(true);
    e.set_valign(gtk::Align::Center);
    e.set_input_purpose(purpose);
    e.set_placeholder_text(Some(placeholder));
    e.update_property(&[gtk::accessible::Property::Label(label)]);
    e
}

/// A flat text button that reveals another row.
fn link(label: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::with_label(label);
    b.add_css_class("flat");
    b.add_css_class("compose-link");
    b.set_focus_on_click(false);
    b.set_tooltip_text(Some(tip));
    b.update_property(&[gtk::accessible::Property::Label(tip)]);
    b
}

/// `label` then `entry` (then `extra`) on one line; `align` keeps every entry's left edge in line.
fn row(label: &str, entry: &gtk::Entry, extra: &[&gtk::Button], align: &gtk::SizeGroup) -> gtk::Box {
    let r = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let l = gtk::Label::new(Some(label));
    l.add_css_class("compose-label");
    l.set_xalign(0.0);
    align.add_widget(&l);
    r.append(&l);
    r.append(entry);
    extra.iter().for_each(|b| r.append(*b));
    r
}

pub fn build() -> Parts {
    let title = adw::WindowTitle::new(DEFAULT_TITLE, "");
    let discard = gtk::Button::from_icon_name(icons::compose::DISCARD);
    discard.add_css_class("flat");
    discard.set_focus_on_click(false);
    discard.set_tooltip_text(Some("Discard draft"));
    discard.update_property(&[gtk::accessible::Property::Label("Discard draft")]);

    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&title));
    header.pack_end(&discard);

    let (to, cc, bcc) = (field("To", "", gtk::InputPurpose::Email), field("Cc", "", gtk::InputPurpose::Email), field("Bcc", "", gtk::InputPurpose::Email));
    to.set_tooltip_text(Some("Recipients, separated by commas"));
    let subject = field("Subject", "Subject", gtk::InputPurpose::FreeForm);
    let (cc_link, bcc_link) = (link("Cc", "Add Cc recipients"), link("Bcc", "Add Bcc recipients"));
    let align = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
    let cc_row = row("Cc", &cc, &[], &align);
    let bcc_row = row("Bcc", &bcc, &[], &align);
    (cc_row.set_visible(false), bcc_row.set_visible(false));

    let fields = gtk::Box::new(gtk::Orientation::Vertical, 6);
    for w in [row("To", &to, &[&cc_link, &bcc_link], &align), cc_row.clone(), bcc_row.clone(), row("Subject", &subject, &[], &align)] {
        fields.append(&w);
    }
    fields.set_margin_start(12);
    fields.set_margin_end(12);
    fields.set_margin_bottom(6);

    let editor_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    editor_box.set_vexpand(true);
    editor_box.set_margin_start(6);
    editor_box.set_margin_end(6);

    let files = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    files.set_margin_start(12);
    let note = gtk::Label::new(None);
    note.add_css_class("error");
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.set_visible(false);
    note.set_margin_start(12);
    note.set_margin_end(12);
    let bar_slot = gtk::Box::new(gtk::Orientation::Vertical, 0);

    // Same controls and order as the reply card; only Send is a word.
    let content = adw::ButtonContent::builder().icon_name(icons::compose::SEND).label("Send").build();
    let busy = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    busy.append(&adw::Spinner::new());
    busy.append(&gtk::Label::new(Some("Sending\u{2026}")));
    let send_face = gtk::Stack::new();
    send_face.add_named(&content, Some("idle"));
    send_face.add_named(&busy, Some("busy"));
    let send = gtk::Button::new();
    send.set_child(Some(&send_face));
    send.add_css_class("suggested-action");
    send.set_tooltip_text(Some("Send (Ctrl+Enter)"));
    send.update_property(&[gtk::accessible::Property::Label("Send")]);

    let aa = gtk::ToggleButton::with_label("Aa");
    aa.add_css_class("flat");
    aa.set_focus_on_click(false);
    aa.set_tooltip_text(Some("Formatting options"));
    aa.update_property(&[gtk::accessible::Property::Label("Show formatting bar")]);
    let attach = gtk::Button::from_icon_name(icons::compose::ATTACH);
    attach.add_css_class("flat");
    attach.set_focus_on_click(false);
    attach.set_tooltip_text(Some("Attach files"));
    attach.update_property(&[gtk::accessible::Property::Label("Attach files")]);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    for w in [aa.upcast_ref::<gtk::Widget>(), attach.upcast_ref(), spacer.upcast_ref(), send.upcast_ref()] {
        actions.append(w);
    }
    actions.set_margin_start(6);
    actions.set_margin_end(6);
    actions.set_margin_bottom(6);
    actions.set_margin_top(6);

    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.add_css_class("compose-body");
    for w in [fields.upcast_ref::<gtk::Widget>(), editor_box.upcast_ref(), files.upcast_ref(), note.upcast_ref(), bar_slot.upcast_ref(), actions.upcast_ref()] {
        body.append(w);
    }

    // The scrim covers the content while files are dragged over the window.
    let scrim = gtk::Label::new(Some("Drop files to attach"));
    scrim.add_css_class("drop-scrim");
    scrim.set_can_target(false);
    scrim.set_visible(false);
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&body));
    overlay.add_overlay(&scrim);

    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&overlay));

    let window = adw::Window::builder().title(DEFAULT_TITLE).default_width(640).default_height(560).modal(false).build();
    window.add_css_class(WINDOW_CLASS);
    window.set_content(Some(&view));

    Parts { window, title, discard, body, to, cc_row, cc, bcc_row, bcc, cc_link, bcc_link, subject, editor_box, scrim, files, note, bar_slot, actions, send, send_face, aa, attach }
}
