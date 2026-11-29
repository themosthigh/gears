//! The new-message window: state, the rules that follow the fields and the
//! wiring of its widgets. Sending is in `dialog_send`, files in `dialog_files`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use super::dialog_parts::{self, Parts};
use super::dialog_style;
use super::editor::{self, Editor};
use super::format_bar::FormatBar;
use super::window::Prefill;
use crate::auth::Account;
use crate::compose::attachments::AttachmentSet;
use crate::compose::check::{self, Gate, Parsed, Problem};
use crate::compose::retry::StableId;
use crate::mail::MailSource;

/// What the window needs from the app: who sends, through what, and how to
/// tell the main window (a toast) when it is done.
#[derive(Clone)]
pub struct Ctx {
    pub source: Arc<dyn MailSource>,
    /// The account active when the window opened; it keeps sending as this one.
    pub account: Account,
    pub toast: Rc<dyn Fn(&str)>,
}

pub(super) struct Inner {
    pub(super) w: Parts,
    pub(super) ctx: Ctx,
    pub(super) busy: Cell<bool>,
    /// Sent or discarded: closing no longer asks anything.
    pub(super) done: Cell<bool>,
    pub(super) has_text: Cell<bool>,
    /// Last sanitized HTML the editor reported (kept on a failed send).
    pub(super) html: RefCell<String>,
    pub(super) attached: RefCell<AttachmentSet>,
    pub(super) editor: RefCell<Option<Controller<Editor>>>,
    pub(super) bar: RefCell<Option<FormatBar>>,
    pub(super) id: RefCell<StableId>,
    /// Set while a flush is in flight, so a double click cannot send twice.
    pub(super) flushing: Cell<bool>,
    pub(super) flush_id: Cell<u32>,
}

impl Inner {
    /// The recipients as typed, or why they cannot be used.
    pub(super) fn recipients(&self) -> Result<Parsed, Problem> {
        check::parse_fields(&self.w.to.text(), &self.w.cc.text(), &self.w.bcc.text())
    }

    pub(super) fn gate(&self) -> Gate {
        Gate::of(self.busy.get(), &self.recipients())
    }

    /// Send, the field marks and the title follow what is typed.
    pub(super) fn refresh(&self) {
        let gate = self.gate();
        self.w.send.set_sensitive(gate.can_send());
        self.w.send.set_tooltip_text(Some(&gate.tip()));

        for e in [&self.w.to, &self.w.cc, &self.w.bcc] {
            if check::has_invalid(&e.text()) { e.add_css_class("error") } else { e.remove_css_class("error") }
        }
        let title = check::window_title(&self.w.subject.text());
        self.w.title.set_title(&title);
        self.w.window.set_title(Some(&title));
    }

    /// Locks everything while a send is in flight; the content stays.
    pub(super) fn set_busy(&self, busy: bool) {
        self.busy.set(busy);
        self.w.body.set_sensitive(!busy);
        self.w.discard.set_sensitive(!busy);
        self.w.send_face.set_visible_child_name(if busy { "busy" } else { "idle" });
        self.refresh();
    }

    pub(super) fn show_note(&self, text: Option<&str>) {
        self.w.note.set_visible(text.is_some());
        self.w.note.set_label(text.unwrap_or(""));
    }

    pub(super) fn content(&self) -> bool {
        check::has_content(self.has_text.get(), self.attached.borrow().items.len(), &self.w.subject.text())
    }

    pub(super) fn on_editor(self: &Rc<Self>, out: editor::Out) {
        match out {
            editor::Out::HtmlChanged(h) => *self.html.borrow_mut() = h,
            editor::Out::TextChanged(t) => self.has_text.set(t),
            editor::Out::AttrsChanged(a) => self.bar.borrow().iter().for_each(|b| b.sync(&a)),
            editor::Out::Flushed => self.flushed(),
            // NOTE: the body fills the window; the editor's own height report is not needed.
            _ => {}
        }
    }
}

thread_local! {
    /// Open windows. The widgets only hold weak references, so this is what
    /// keeps a window's state alive until it is destroyed.
    pub(super) static OPEN: RefCell<Vec<Rc<Inner>>> = const { RefCell::new(Vec::new()) };
}

/// Builds, wires and presents the window; it keeps itself alive until closed.
pub fn open(parent: &gtk::Window, ctx: Ctx, prefill: Prefill) {
    dialog_style::install();
    let w = dialog_parts::build();
    w.window.set_transient_for(Some(parent));
    w.title.set_subtitle(&format!("as {}", ctx.account.email));

    let inner = Rc::new(Inner {
        w,
        ctx,
        busy: Cell::default(),
        done: Cell::default(),
        has_text: Cell::default(),
        html: RefCell::default(),
        attached: RefCell::default(),
        editor: RefCell::default(),
        bar: RefCell::default(),
        id: RefCell::default(),
        flushing: Cell::default(),
        flush_id: Cell::default(),
    });
    inner.build_editor(&prefill.html);
    inner.wire();
    inner.fill(&prefill);
    inner.refresh();

    OPEN.with(|o| o.borrow_mut().push(inner.clone()));
    let weak = Rc::downgrade(&inner);
    inner.w.window.connect_destroy(move |_| {
        OPEN.with(|o| o.borrow_mut().retain(|i| weak.upgrade().is_some_and(|w| !Rc::ptr_eq(i, &w))));
    });

    inner.w.window.present();
    inner.w.to.grab_focus();
}

impl Inner {
    /// Starting content: recipients (revealing Cc and Bcc when set), subject, files.
    pub(super) fn fill(self: &Rc<Self>, p: &Prefill) {
        self.w.to.set_text(&p.to.join(", "));
        self.w.subject.set_text(&p.subject);
        for (list, entry, row, link) in [(&p.cc, &self.w.cc, &self.w.cc_row, &self.w.cc_link), (&p.bcc, &self.w.bcc, &self.w.bcc_row, &self.w.bcc_link)] {
            entry.set_text(&list.join(", "));
            if !list.is_empty() {
                row.set_visible(true);
                link.set_visible(false);
            }
        }
        if !p.attachments.is_empty() {
            self.add_files(p.attachments.clone());
        }
    }
}
