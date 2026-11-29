// DUMMY
//! The lazily created part of the reply box: the editor, its format bar and
//! link popover, and how they follow the editor's reports.

use std::rc::Rc;

use relm4::adw;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::composer::Inner;
use super::composer_layout::{MIN_HEIGHT, editor_height};
use crate::ui::compose::editor::{self, Editor};
use crate::ui::compose::format_bar::FormatBar;
use crate::ui::compose::format_menus as menus;
use crate::ui::compose::format_parts::Run;

/// Starting content when no message context has arrived.
const EMPTY_DRAFT: &str = "<p><br></p>";

impl Inner {
    fn draft(&self) -> String {
        let d = self.ctx.borrow().draft.clone();
        if d.is_empty() { EMPTY_DRAFT.into() } else { d }
    }

    fn on_editor(&self, out: editor::Out) {
        match out {
            editor::Out::HtmlChanged(h) => *self.html.borrow_mut() = h,
            editor::Out::TextChanged(t) => self.has_text.set(t),
            editor::Out::QuoteChanged(present) => {
                self.w.chip.set_visible(self.expanded.get() && present);
                if !present {
                    self.w.chip.set_active(false);
                }
            }
            editor::Out::AttrsChanged(a) => {
                if let Some(bar) = self.bar.borrow().as_ref() {
                    bar.sync(&a);
                }
            }
            // NOTE: from one row up to the cap; past it the page scrolls inside the view.
            editor::Out::HeightChanged(h) => self.w.editor_box.set_height_request(editor_height(h)),
            // The page takes input now: replay what was typed on the resting line.
            editor::Out::Ready => {
                let typed = std::mem::take(&mut *self.pending.borrow_mut());
                if let (false, Some(ed)) = (typed.is_empty(), self.editor.borrow().as_ref()) {
                    ed.emit(editor::In::InsertText(typed));
                }
            }
            editor::Out::Flushed => self.flushed(),
        }
        self.refresh();
    }

    /// Builds the editor, format bar and link popover the first time they are needed.
    fn create(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let dark = adw::StyleManager::default().is_dark();
        let init = editor::Init { html: self.draft(), dark, placeholder: "Write a reply\u{2026}".into(), fold_quote: true };
        let ed = Editor::builder().launch(init).connect_receiver(move |_, out| {
            if let Some(i) = weak.upgrade() {
                i.on_editor(out);
            }
        });
        self.w.editor_box.append(ed.widget());

        let input = ed.sender().clone();
        let run: Run = Rc::new(move |c| input.emit(editor::In::Exec(c)));
        let bar = FormatBar::new({
            let run = run.clone();
            move |c| run(c)
        });
        let link = menus::link_menu(&run);
        self.w.actions.insert_child_after(&link, Some(&self.w.attach));
        self.w.root.add_controller(bar.shortcuts(move |c| run(c), &link));

        self.w.bar_slot.append(bar.widget());
        self.w.aa.bind_property("active", bar.widget(), "reveal-child").sync_create().build();

        *self.editor.borrow_mut() = Some(ed);
        *self.bar.borrow_mut() = Some(bar);
    }

    /// Swaps the resting line for the card and starts writing.
    pub(super) fn expand(self: &Rc<Self>) {
        if self.expanded.replace(true) {
            return;
        }
        self.w.editor_box.set_height_request(MIN_HEIGHT.max(120));
        self.w.chip.set_active(false);

        let existed = self.editor.borrow().is_some();
        if existed {
            // A card that was used before: back to a fresh draft with the quote folded.
            if let Some(ed) = self.editor.borrow().as_ref() {
                ed.emit(editor::In::SetHtml(self.draft()));
            }
        } else {
            self.create();
        }
        self.w.rest.set_visible(false);
        self.w.open.set_visible(true);
        self.w.set_resting(false);

        if let Some(ed) = self.editor.borrow().as_ref() {
            ed.emit(editor::In::Focus);
        }
        self.refresh();
    }

    /// Back to the resting line; the draft, attachments and flags are dropped.
    pub(super) fn collapse(self: &Rc<Self>) {
        self.expanded.set(false);
        self.flushing.set(None);
        self.html.borrow_mut().clear();
        self.has_text.set(false);
        self.pending.borrow_mut().clear();
        self.attached.borrow_mut().items.clear();
        self.rebuild_files(None);

        self.w.aa.set_active(false);
        self.w.chip.set_visible(false);
        self.w.open.set_visible(false);
        self.w.rest.set_visible(true);
        self.w.set_resting(true);
    }
}
