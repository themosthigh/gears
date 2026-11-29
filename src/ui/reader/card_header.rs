//! The header row of a message, the same open or folded:
//!
//! ```text
//! | avatar | Name               | date  | v |
//! |        | email, dimmed      |       |   |
//! ```
//!
//! Only the chevron and the accessible state change, so the row never changes
//! height when the message opens. There is no snippet: the folded row is the
//! open one, and a third line would make long threads tall.

use chrono::NaiveDateTime;
use relm4::gtk;
use relm4::gtk::prelude::*;

use super::when;
use crate::mail::ThreadMessage;
use crate::ui::components::avatar;
use crate::ui::icons;

pub struct Header {
    /// Click and keyboard target that folds and unfolds the message.
    pub row: gtk::Box,
    chevron: gtk::Image,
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
    /// `now` dates the "ago" hint in the date's tooltip.
    pub fn build(m: &ThreadMessage, now: NaiveDateTime) -> Self {
        let name = gtk::Label::new(Some(&m.from));
        name.add_css_class("thread-name");
        name.set_xalign(0.0);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);

        // NOTE: both lines ellipsise and ask for no width, so a long name or address
        // shrinks to fit the pane instead of widening it.
        let who = gtk::Box::new(gtk::Orientation::Vertical, 0);
        who.set_hexpand(true);
        who.set_valign(gtk::Align::Center);
        who.set_tooltip_text(Some(&format!("{}\n{}", sender_line(m), recipient_line(m))));
        who.append(&name);
        if !m.from_addr.is_empty() && m.from_addr != m.from {
            who.append(&meta(&m.from_addr));
        }

        // The date keeps its full width; it is short, and the sender yields to it.
        let date = meta(&when::label(&m.date, now, false));
        date.set_ellipsize(gtk::pango::EllipsizeMode::None);
        date.set_valign(gtk::Align::Center);
        date.set_tooltip_text(Some(&when::label(&m.date, now, true)));

        let chevron = gtk::Image::from_icon_name(icons::chrome::CHEVRON_CLOSED);
        chevron.add_css_class("thread-meta");
        chevron.set_valign(gtk::Align::Center);

        let face = avatar::build(&avatar::compose(&m.from, &m.from_addr), avatar::Size::Card);
        face.set_valign(gtk::Align::Center);

        let row = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(10)
            .focusable(true)
            .accessible_role(gtk::AccessibleRole::Button)
            .build();
        row.add_css_class("thread-head");
        row.update_property(&[gtk::accessible::Property::Label(&format!("{}, {}", sender_line(m), m.date))]);
        row.append(&face);
        row.append(&who);
        row.append(&date);
        row.append(&chevron);

        let header = Self { row, chevron };
        header.set_open(false);
        header
    }

    /// Switches the chevron, tooltip and accessible state; the layout stays.
    pub fn set_open(&self, open: bool) {
        self.chevron.set_icon_name(Some(if open { icons::chrome::CHEVRON_OPEN } else { icons::chrome::CHEVRON_CLOSED }));
        self.row.update_state(&[gtk::accessible::State::Expanded(Some(open))]);
        self.row.set_tooltip_text(Some(if open { "Collapse message" } else { "Expand message" }));
    }
}

#[cfg(test)]
#[path = "card_header_tests.rs"]
mod tests;
