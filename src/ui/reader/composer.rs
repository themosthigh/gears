// DUMMY
//! ReplyBox: a rounded chat input pinned under the thread; one row, or text
//! over a controls row once it grows. The text view is never reparented, so
//! focus and the cursor survive the switch.

use crate::ui::icons;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::composer_layout::{next_layout, placeholder, sendable, Layout, Mode};
use super::composer_parts::{self as parts, Parts, MAX_HEIGHT};

const MAX_HEIGHT_EXPANDED: i32 = 320;

pub(super) struct Inner {
    pub(super) w: Parts,
    pub(super) busy: Cell<bool>,
    /// Sending can never work; the Send button stays off.
    pub(super) read_only: Cell<bool>,
    pub(super) mode: Cell<Mode>,
    pub(super) layout: Cell<Layout>,
    pub(super) expanded: Cell<bool>,
    pub(super) recipient: RefCell<String>,
    pub(super) on_send: Box<dyn Fn(String)>,
}
pub struct ReplyBox(Rc<Inner>);

fn text_of(buf: &gtk::TextBuffer) -> String {
    buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string()
}

impl Inner {
    fn text(&self) -> String {
        text_of(&self.w.view.buffer())
    }

    /// Visual lines, wrapped ones included.
    fn lines(&self) -> usize {
        let end = self.w.view.buffer().end_iter();
        let r = self.w.view.iter_location(&end);
        (r.y() / r.height().max(1)) as usize + 1
    }

    pub(super) fn send_now(&self) {
        let text = self.text();
        if sendable(&text) && !self.busy.get() {
            (self.on_send)(text);
        }
    }

    /// Send button, placeholder and layout follow the text.
    pub(super) fn refresh(&self) {
        let text = self.text();
        self.w.send.set_visible(sendable(&text));
        self.w.send.set_sensitive(!self.busy.get() && !self.read_only.get());
        self.w.hint.set_visible(text.is_empty());
        self.w.hint.set_label(&placeholder(self.mode.get(), &self.recipient.borrow()));

        let next = next_layout(self.layout.get(), self.lines(), text.chars().count());
        self.place(next);
    }

    /// Moves the controls between the single row and the controls row.
    fn place(&self, layout: Layout) {
        if self.layout.replace(layout) == layout {
            return;
        }
        let multi = layout == Layout::Multi;

        if multi {
            for w in [self.w.mode_btn.upcast_ref::<gtk::Widget>(), self.w.send.upcast_ref()] {
                self.w.trail.remove(w);
                self.w.bottom_end.append(w);
            }
        } else {
            for w in [self.w.mode_btn.upcast_ref::<gtk::Widget>(), self.w.send.upcast_ref()] {
                self.w.bottom_end.remove(w);
                self.w.trail.append(w);
            }
            self.set_expanded(false);
        }
        self.w.bottom.set_visible(multi);
        self.w.expand.set_visible(multi);
        self.w.trail.set_valign(if multi { gtk::Align::Start } else { gtk::Align::End });
        if multi {
            self.w.root.add_css_class("multi");
        } else {
            self.w.root.remove_css_class("multi");
        }
    }

    pub(super) fn set_expanded(&self, on: bool) {
        self.expanded.set(on);
        self.w.scroll.set_max_content_height(if on { MAX_HEIGHT_EXPANDED } else { MAX_HEIGHT });
        self.w.scroll.set_min_content_height(if on { MAX_HEIGHT_EXPANDED - 80 } else { 24 });
        let icon = if on { icons::compose::COLLAPSE } else { icons::compose::EXPAND };
        self.w.expand.set_icon_name(icon);
    }
}

impl ReplyBox {
    /// `on_send` gets the draft when Send or Enter is used (Shift+Enter breaks the line).
    // TODO: pass the Reply / Reply all choice to `MailSource::send`, which
    // needs the recipients of the whole thread.
    pub fn new(on_send: impl Fn(String) + 'static) -> Self {
        let w = parts::build();
        let (menu, pop) = (w.menu.clone(), w.pop.clone());
        let inner = Rc::new(Inner {
            w,
            busy: Cell::default(),
            read_only: Cell::default(),
            mode: Cell::new(Mode::Reply),
            layout: Cell::new(Layout::Single),
            expanded: Cell::default(),
            recipient: RefCell::default(),
            on_send: Box::new(on_send),
        });
        inner.set_expanded(false);
        super::composer_wire::wire(&inner, &menu, &pop);
        inner.refresh();
        ReplyBox(inner)
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.0.w.root
    }

    /// Disables the Send button with an explanation. Enter still tries to
    /// send, so the source's own "read-only" answer reaches the user.
    pub fn set_read_only(&self, on: bool) {
        self.0.read_only.set(on);
        self.0.w.send.set_tooltip_text(Some(if on { super::super::components::menu_item::READ_ONLY_TIP } else { "Send" }));
        self.0.refresh();
    }

    pub fn set_visible(&self, v: bool) { self.0.w.root.set_visible(v); }

    pub fn set_recipient(&self, name: &str) {
        *self.0.recipient.borrow_mut() = name.to_string();
        self.0.refresh();
    }

    pub fn focus(&self) {
        self.0.w.view.grab_focus();
    }

    /// Empties the draft after a send or when another message opens.
    pub fn reset(&self) {
        let i = &self.0;
        i.w.view.buffer().set_text("");
        i.mode.set(Mode::Reply);
        i.w.mode_btn.set_label(Mode::Reply.label());
        self.set_busy(false);
        i.refresh();
    }

    /// Locks the input while a send is in flight; the text stays.
    pub fn set_busy(&self, busy: bool) {
        self.0.busy.set(busy);
        self.0.w.view.set_sensitive(!busy);
        self.0.w.send.set_sensitive(!busy && !self.0.read_only.get());
    }
}
