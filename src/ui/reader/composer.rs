// DUMMY
//! ReplyBox: Gmail's inline reply, pinned under the thread. It rests as one
//! line and turns into the card (recipients, rich editor, format bar, actions)
//! when the person starts writing; the web view only exists from then on.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::composer_layout::{Mode, ReplyCtx, SendState, placeholder};
use super::composer_parts::{self as parts, Parts};
use crate::compose::attachments::AttachmentSet;
use crate::compose::line::{self, LineError};
use crate::ui::components::avatar;
use crate::ui::compose::editor::Editor;
use crate::ui::compose::format_bar::FormatBar;


/// What a flush of the editor was asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Then {
    Send,
    PopOut,
}

/// Draft, mode and the recipient line as typed.
pub type Handoff = Box<dyn Fn(String, Mode, String)>;

pub(super) struct Inner {
    pub(super) w: Parts,
    pub(super) busy: Cell<bool>,
    /// Sending can never work; the Send button stays off.
    pub(super) read_only: Cell<bool>,
    pub(super) mode: Cell<Mode>,
    pub(super) expanded: Cell<bool>,
    pub(super) recipient: RefCell<String>,
    pub(super) ctx: RefCell<ReplyCtx>,
    /// Last sanitized HTML the editor reported (kept on a failed send).
    pub(super) html: RefCell<String>,
    pub(super) has_text: Cell<bool>,
    pub(super) attached: RefCell<AttachmentSet>,
    pub(super) editor: RefCell<Option<Controller<Editor>>>,
    pub(super) bar: RefCell<Option<FormatBar>>,
    /// Characters typed on the resting line before the editor could take them.
    pub(super) pending: RefCell<String>,
    /// Set while a flush is in flight, so a double click cannot send twice.
    pub(super) flushing: Cell<Option<Then>>,
    pub(super) flush_id: Cell<u32>,
    /// Silences "expand on focus" while the box itself moves focus.
    pub(super) quiet: Cell<bool>,
    pub(super) on_send: Handoff,
    pub(super) on_popout: RefCell<Option<Handoff>>,
}
pub struct ReplyBox(pub(super) Rc<Inner>);

impl Inner {
    /// The recipients as typed, or why they cannot be used.
    pub(super) fn recipients(&self) -> Result<(Vec<String>, Vec<String>), LineError> {
        line::parse(&self.w.addr.text(), self.ctx.borrow().cc(self.mode.get()))
    }

    pub(super) fn state(&self) -> SendState {
        let ok = self.recipients().is_ok();
        SendState::of(self.read_only.get(), self.busy.get(), self.has_text.get(), ok, self.attached.borrow().items.len())
    }

    /// Send button, recipient line and placeholder follow the draft.
    pub(super) fn refresh(&self) {
        let st = self.state();
        self.w.send.set_sensitive(st.can_send());
        self.w.send.set_tooltip_text(Some(st.tip()));
        self.w.hint.set_label(&placeholder(self.mode.get(), &self.recipient.borrow()));

        let bad = matches!(self.recipients(), Err(LineError::Invalid(_)));
        if bad { self.w.addr.add_css_class("error") } else { self.w.addr.remove_css_class("error") }
        self.w.mode_btn.set_tooltip_text(Some(self.mode.get().label()));
    }
}

impl ReplyBox {
    /// `on_send` gets the sanitized HTML of the draft, the Reply / Reply all
    /// choice and the recipient line when Send or Ctrl+Enter is used.
    pub fn new(on_send: impl Fn(String, Mode, String) + 'static) -> Self {
        crate::ui::compose::format_style::install();
        let w = parts::build();
        let (menu, pop) = (w.menu.clone(), w.pop.clone());
        let inner = Rc::new(Inner {
            w,
            busy: Cell::default(),
            read_only: Cell::default(),
            mode: Cell::new(Mode::Reply),
            expanded: Cell::default(),
            recipient: RefCell::default(),
            ctx: RefCell::default(),
            html: RefCell::default(),
            has_text: Cell::default(),
            attached: RefCell::default(),
            editor: RefCell::default(),
            bar: RefCell::default(),
            pending: RefCell::default(),
            flushing: Cell::default(),
            flush_id: Cell::default(),
            quiet: Cell::default(),
            on_send: Box::new(on_send),
            on_popout: RefCell::default(),
        });
        super::composer_wire::wire(&inner, &menu, &pop);
        inner.refresh();
        ReplyBox(inner)
    }

    /// `f` gets the draft's HTML, mode and recipient line when "open in a window" is used.
    pub fn set_popout(&self, f: impl Fn(String, Mode, String) + 'static) {
        *self.0.on_popout.borrow_mut() = Some(Box::new(f));
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.0.w.root
    }

    /// Facts about the open message: who it goes to and what it quotes.
    pub fn set_context(&self, ctx: ReplyCtx) {
        let i = &self.0;
        avatar::retarget(&i.w.avatar, &ctx.me);
        *i.ctx.borrow_mut() = ctx;
        if !i.expanded.get() {
            i.w.addr.set_text(&i.ctx.borrow().line(i.mode.get()));
        }
        i.refresh();
    }

    /// Disables Send with an explanation. Ctrl+Enter still tries to send,
    /// so the source's own "read-only" answer reaches the user.
    pub fn set_read_only(&self, on: bool) {
        self.0.read_only.set(on);
        self.0.refresh();
    }

    pub fn set_visible(&self, v: bool) {
        self.0.w.root.set_visible(v);
    }

    pub fn set_recipient(&self, name: &str) {
        *self.0.recipient.borrow_mut() = name.to_string();
        self.0.refresh();
    }

    /// Opens the editor and puts the cursor in it.
    pub fn focus(&self) {
        self.0.expand();
    }

    /// Empties the draft after a send or when another message opens, and
    /// goes back to the resting line.
    pub fn reset(&self) {
        self.0.clear();
        self.set_busy(false);
    }

    /// Locks the input while a send is in flight; the text stays.
    pub fn set_busy(&self, busy: bool) {
        self.0.busy.set(busy);
        self.0.w.editor_box.set_sensitive(!busy);
        self.0.w.addr.set_sensitive(!busy);
        self.0.refresh();
    }
}

#[cfg(test)]
#[path = "gui_probe_reply_tests.rs"]
mod gui_probe_reply;
