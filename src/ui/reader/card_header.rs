//! The header row of a message: avatar, "Name <address>", date and the
//! "to me" line with its expandable details, laid out like Gmail's.

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::RelmWidgetExt;

use crate::mail::ThreadMessage;
use crate::ui::components::avatar;
use crate::ui::icons;

/// Left edge of the body: header padding (10) + avatar (32) + gap (10), so
/// text lines up under the sender's name.
pub const BODY_INDENT: i32 = 52;

pub struct Header {
    /// Click target that folds and unfolds the message.
    pub row: gtk::Box,
    /// Second line: "to me" when open, the snippet when folded.
    pub sub: gtk::Label,
    /// Full from / to / date block, hidden until the arrow is pressed.
    pub details: gtk::Revealer,
}

fn dim(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class("dim-label");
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

pub fn build(m: &ThreadMessage) -> Header {
    let name = gtk::Label::new(Some(&m.from));
    name.add_css_class("heading");
    name.set_xalign(0.0);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);

    let addr = dim(&format!("<{}>", m.from_addr));
    addr.set_visible(!m.from_addr.is_empty());
    let title = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    title.append(&name);
    title.append(&addr);

    let sub = dim("");
    sub.set_hexpand(true);
    let arrow = gtk::ToggleButton::new();
    arrow.set_icon_name(icons::chrome::CHEVRON_OPEN);
    arrow.add_css_class("flat");
    arrow.add_css_class("circular");
    arrow.set_valign(gtk::Align::Center);
    arrow.set_tooltip_text(Some("Show details"));
    let sub_line = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    sub_line.append(&sub);
    sub_line.append(&arrow);

    let who = gtk::Box::new(gtk::Orientation::Vertical, 0);
    who.set_hexpand(true);
    who.append(&title);
    who.append(&sub_line);

    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    row.add_css_class("thread-head");
    row.set_margin_all(10);
    row.append(&avatar::build(&avatar::compose(&m.from, &m.from_addr), avatar::Size::Card));
    row.append(&who);
    let date = dim(&m.date);
    // NOTE: the date yields to the sender when the pane is narrow.
    date.set_max_width_chars(24);
    date.set_valign(gtk::Align::Start);
    row.append(&date);

    let text = gtk::Label::new(Some(&format!("from: {}\nto: {}\ndate: {}", sender_line(m), m.to, m.date)));
    text.set_xalign(0.0);
    // NOTE: long recipient lists and addresses must wrap, not widen the pane.
    text.set_hexpand(true);
    text.set_wrap(true);
    text.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    text.set_selectable(true);
    text.add_css_class("dim-label");
    text.set_margin_start(BODY_INDENT);
    text.set_margin_bottom(8);
    let details = gtk::Revealer::new();
    details.set_child(Some(&text));
    arrow.bind_property("active", &details, "reveal-child").sync_create().build();

    Header { row, sub, details }
}

#[cfg(test)]
mod tests {
    use fake::Fake;
    use fake::faker::internet::en::SafeEmail;
    use fake::faker::name::en::FirstName;

    use super::*;

    fn generate_sample_person() -> (String, String) {
        (FirstName().fake(), SafeEmail().fake())
    }

    fn msg(from: &str, addr: &str, to: &str, me: bool) -> ThreadMessage {
        ThreadMessage { from: from.into(), from_addr: addr.into(), to: to.into(), is_me: me, ..Default::default() }
    }

    #[test]
    fn received_mail_is_addressed_to_me() {
        let (name, addr) = generate_sample_person();
        let (_, mine) = generate_sample_person();
        assert_eq!(recipient_line(&msg(&name, &addr, &mine, false)), "to me");
    }

    #[test]
    fn sent_mail_names_the_recipient() {
        let (name, addr) = generate_sample_person();
        let (_, other) = generate_sample_person();
        assert_eq!(recipient_line(&msg(&name, &addr, &other, true)), format!("to {other}"));
    }

    #[test]
    fn the_address_is_not_repeated_when_it_is_the_name() {
        let (name, addr) = generate_sample_person();
        assert_eq!(sender_line(&msg(&name, &addr, "", false)), format!("{name} <{addr}>"));
        assert_eq!(sender_line(&msg(&addr, &addr, "", false)), addr);
    }
}
