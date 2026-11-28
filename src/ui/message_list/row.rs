// DUMMY
//! One message row and the date group heading.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;
use relm4::RelmWidgetExt;

use super::state::{Msg, MessageList};
use crate::mail::MessageSummary;
use crate::ui::{components::avatar, icons};

fn dim(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class("dim-label");
    l.add_css_class("caption");
    l
}

fn line(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_hexpand(true);
    l.set_xalign(0.0);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l
}

/// "Ana, me (3)" for conversations, the plain sender otherwise.
pub fn sender_text(m: &MessageSummary) -> String {
    if m.thread_count > 1 { format!("{} ({})", m.participants, m.thread_count) } else { m.from.clone() }
}

/// Gmail swaps the avatar for the checkbox on hover, in selection mode and
/// on ticked rows.
pub fn check_visible(hover: bool, selecting: bool, selected: bool) -> bool {
    hover || selecting || selected
}

/// A row plus the few widgets that change after it was built.
pub struct RowHandle {
    pub id: String,
    pub row: gtk::ListBoxRow,
    slot: gtk::Stack,
    check: gtk::CheckButton,
    subject: gtk::Label,
    star: gtk::Image,
    hover: Rc<Cell<bool>>,
    /// (selecting, selected), read by the hover handlers.
    mode: Rc<Cell<(bool, bool)>>,
}

fn refresh_slot(slot: &gtk::Stack, hover: &Cell<bool>, mode: &Cell<(bool, bool)>) {
    let (selecting, selected) = mode.get();
    slot.set_visible_child_name(if check_visible(hover.get(), selecting, selected) { "check" } else { "avatar" });
}

impl RowHandle {
    /// Avatar/checkbox slot, "sender / time", subject, two-line snippet.
    pub fn build(m: &MessageSummary, sender: &ComponentSender<MessageList>) -> Self {
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        top.append(&line(&sender_text(m)));
        top.append(&dim(&m.time));

        let subject = line(&m.subject);
        let star = gtk::Image::from_icon_name(icons::message::STARRED);
        let mid = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        mid.append(&subject);
        mid.append(&star);

        let snippet = dim(&m.snippet);
        snippet.set_xalign(0.0);
        snippet.set_wrap(true);
        snippet.set_lines(2);
        snippet.set_ellipsize(gtk::pango::EllipsizeMode::End);

        let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text.set_hexpand(true);
        text.append(&top);
        text.append(&mid);
        text.append(&snippet);

        // NOTE: both children share one slot so the row never changes width.
        let slot = gtk::Stack::new();
        slot.set_valign(gtk::Align::Start);
        let av = avatar::build(&avatar::compose(&m.from, &m.from_addr), avatar::Size::Row);
        slot.add_named(&av, Some("avatar"));
        let check = gtk::CheckButton::new();
        check.set_halign(gtk::Align::Center);
        check.set_can_focus(false);
        slot.add_named(&check, Some("check"));

        let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        content.set_margin_all(8);
        // The slot sits flush with the row padding; the right side keeps the full 8.
        content.set_margin_start(2);
        content.append(&slot);
        content.append(&text);

        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&content));
        // NOTE: the message id rides in the widget name; see `sidebar::row`.
        row.set_widget_name(&m.id);

        let handle = RowHandle {
            id: m.id.clone(),
            row,
            slot,
            check,
            subject,
            star,
            hover: Rc::default(),
            mode: Rc::default(),
        };
        handle.wire(sender);
        handle
    }

    fn wire(&self, sender: &ComponentSender<MessageList>) {
        // Hover.
        let motion = gtk::EventControllerMotion::new();
        let (slot, hover, mode) = (self.slot.clone(), self.hover.clone(), self.mode.clone());
        motion.connect_enter(move |_, _, _| {
            hover.set(true);
            refresh_slot(&slot, &hover, &mode);
        });
        let (slot, hover, mode) = (self.slot.clone(), self.hover.clone(), self.mode.clone());
        motion.connect_leave(move |_| {
            hover.set(false);
            refresh_slot(&slot, &hover, &mode);
        });
        self.row.add_controller(motion);

        // Checkbox click: claim it so the row is not activated, and read Shift.
        let click = gtk::GestureClick::new();
        click.set_propagation_phase(gtk::PropagationPhase::Capture);
        let (s, id) = (sender.clone(), self.id.clone());
        click.connect_pressed(move |g, _, _, _| {
            g.set_state(gtk::EventSequenceState::Claimed);
            let shift = g.current_event_state().contains(gtk::gdk::ModifierType::SHIFT_MASK);
            s.input(Msg::RowCheck { id: id.clone(), shift });
        });
        self.check.add_controller(click);

        super::context_menu::attach(&self.row, &self.id, sender);
    }

    /// Flags can change under an existing row (bulk actions, the reader).
    pub fn set_flags(&self, m: &MessageSummary) {
        if m.unread {
            self.subject.add_css_class("heading");
        } else {
            self.subject.remove_css_class("heading");
        }
        self.star.set_visible(m.starred);
    }

    pub fn set_selection(&self, selecting: bool, selected: bool) {
        self.mode.set((selecting, selected));
        self.check.set_active(selected);
        if selected {
            self.row.add_css_class("row-checked");
        } else {
            self.row.remove_css_class("row-checked");
        }
        refresh_slot(&self.slot, &self.hover, &self.mode);
    }
}

/// Heading shown above the first row of each day.
pub fn date_header(day: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(day));
    l.set_xalign(0.0);
    l.add_css_class("date-header");
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkbox_slot_rules() {
        assert!(!check_visible(false, false, false));
        assert!(check_visible(true, false, false));
        assert!(check_visible(false, true, false));
        assert!(check_visible(false, false, true));
    }

    #[test]
    fn thread_count_only_for_conversations() {
        let mut m = MessageSummary { from: "Ana Silva".into(), participants: "Ana, me".into(), ..Default::default() };
        m.thread_count = 1;
        assert_eq!(sender_text(&m), "Ana Silva");
        m.thread_count = 3;
        assert_eq!(sender_text(&m), "Ana, me (3)");
    }
}
