//! The header row of a message: avatar, sender, a one-line snippet while
//! folded, a small date and a chevron. Open, it shows "to me" with a
//! disclosure for the full details, laid out like Gmail's.

use chrono::NaiveDateTime;
use relm4::gtk;
use relm4::gtk::prelude::*;

use super::when;
use crate::mail::ThreadMessage;
use crate::ui::components::avatar;
use crate::ui::icons;

/// Left edge of the details text: header inset (2 + 6, see style) + avatar (32) + gap (10),
/// so it lines up under the sender's name. The body itself uses the full width.
const DETAILS_INDENT: i32 = 50;

pub struct Header {
    /// Click and keyboard target that folds and unfolds the message.
    pub row: gtk::Box,
    /// Full from / to / date block, hidden until the arrow is pressed.
    pub details: gtk::Revealer,
    addr: gtk::Label,
    snippet: gtk::Label,
    sub_line: gtk::Box,
    date: gtk::Label,
    chevron: gtk::Image,
    has_addr: bool,
    /// The date as shown folded and as shown open (with the relative hint).
    dates: (String, String),
}

/// A small, dimmed line of metadata.
fn meta(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class("caption");
    l.add_css_class("thread-meta");
    l.set_xalign(0.0);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l
}

/// "to me" for received mail, "to <recipients>" for sent mail.
pub fn recipient_line(m: &ThreadMessage) -> String {
    if m.is_me || m.to.is_empty() { format!("to {}", m.to) } else { "to me".to_string() }
}

/// The sender as "Name <address>", or just the name when it is the address.
pub fn sender_line(m: &ThreadMessage) -> String {
    if m.from_addr.is_empty() || m.from == m.from_addr { m.from.clone() } else { format!("{} <{}>", m.from, m.from_addr) }
}

impl Header {
    /// `snippet` is the one-line preview shown while folded; `now` dates the "ago" hint.
    pub fn build(m: &ThreadMessage, snippet: &str, now: NaiveDateTime) -> Self {
        let name = gtk::Label::new(Some(&m.from));
        name.add_css_class("thread-name");
        name.set_xalign(0.0);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        name.set_max_width_chars(28);

        let addr = meta(&format!("<{}>", m.from_addr));
        let snip = meta(snippet);
        snip.set_hexpand(true);
        let title = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        title.append(&name);
        title.append(&addr);
        title.append(&snip);

        let to = meta(&recipient_line(m));
        let arrow = gtk::ToggleButton::new();
        arrow.set_icon_name(icons::chrome::CHEVRON_OPEN);
        arrow.add_css_class("flat");
        arrow.add_css_class("circular");
        arrow.add_css_class("thread-details-toggle");
        arrow.set_valign(gtk::Align::Center);
        arrow.set_tooltip_text(Some("Show details"));
        let sub_line = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        sub_line.append(&to);
        sub_line.append(&arrow);

        let who = gtk::Box::new(gtk::Orientation::Vertical, 0);
        who.set_hexpand(true);
        who.append(&title);
        who.append(&sub_line);

        let dates = (when::label(&m.date, now, false), when::label(&m.date, now, true));
        let date = meta(&dates.0);
        // NOTE: the date yields to the sender when the pane is narrow.
        date.set_valign(gtk::Align::Start);
        let chevron = gtk::Image::from_icon_name(icons::chrome::CHEVRON_CLOSED);
        chevron.add_css_class("thread-meta");
        chevron.set_valign(gtk::Align::Start);

        let row = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(10)
            .focusable(true)
            .accessible_role(gtk::AccessibleRole::Button)
            .build();
        row.add_css_class("thread-head");
        row.append(&avatar::build(&avatar::compose(&m.from, &m.from_addr), avatar::Size::Card));
        row.append(&who);
        row.append(&date);
        row.append(&chevron);

        let text = gtk::Label::new(Some(&format!("from: {}\nto: {}\ndate: {}", sender_line(m), m.to, m.date)));
        text.set_xalign(0.0);
        // NOTE: long recipient lists and addresses must wrap, not widen the pane.
        text.set_hexpand(true);
        text.set_wrap(true);
        text.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        text.set_selectable(true);
        text.add_css_class("caption");
        text.add_css_class("thread-meta");
        text.set_margin_start(DETAILS_INDENT);
        text.set_margin_bottom(6);
        let details = gtk::Revealer::new();
        details.set_child(Some(&text));
        arrow.bind_property("active", &details, "reveal-child").sync_create().build();

        let header = Self { row, details, addr, snippet: snip, sub_line, date, chevron, has_addr: !m.from_addr.is_empty(), dates };
        header.set_open(false);
        header
    }

    /// Switches between the one-line look and the open one.
    pub fn set_open(&self, open: bool) {
        self.snippet.set_visible(!open);
        self.addr.set_visible(open && self.has_addr);
        self.sub_line.set_visible(open);
        self.details.set_visible(open);
        self.date.set_label(if open { &self.dates.1 } else { &self.dates.0 });
        self.chevron.set_icon_name(Some(if open { icons::chrome::CHEVRON_OPEN } else { icons::chrome::CHEVRON_CLOSED }));
        self.row.update_state(&[gtk::accessible::State::Expanded(Some(open))]);
        self.row.set_tooltip_text(Some(if open { "Collapse message" } else { "Expand message" }));
    }
}

#[cfg(test)]
#[path = "card_header_tests.rs"]
mod tests;
