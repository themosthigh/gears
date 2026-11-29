//! The editor of the new-message window: the web view, the same format strip,
//! shortcuts and link menu as the reply card.

use std::rc::Rc;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::prelude::*;

use super::dialog::Inner;
use super::editor::{self, Editor};
use super::format_bar::FormatBar;
use super::format_menus as menus;
use super::format_parts::Run;

impl Inner {
    pub(super) fn build_editor(self: &Rc<Self>, html: &str) {
        let weak = Rc::downgrade(self);
        let init = editor::Init {
            html: if html.trim().is_empty() { "<p><br></p>".into() } else { html.into() },
            dark: adw::StyleManager::default().is_dark(),
            placeholder: "Write your message\u{2026}".into(),
            fold_quote: false,
        };
        let ed = Editor::builder().launch(init).connect_receiver(move |_, out| {
            if let Some(i) = weak.upgrade() {
                i.on_editor(out);
            }
        });
        self.w.editor_box.append(ed.widget());

        // Same format strip, shortcuts and link menu as the reply card.
        let input = ed.sender().clone();
        let run: Run = Rc::new(move |c| input.emit(editor::In::Exec(c)));
        let bar = FormatBar::new({
            let run = run.clone();
            move |c| run(c)
        });
        let link = menus::link_menu(&run);
        self.w.actions.insert_child_after(&link, Some(&self.w.attach));
        self.w.window.add_controller(bar.shortcuts(move |c| run(c), &link));
        self.w.bar_slot.append(bar.widget());
        self.w.aa.bind_property("active", bar.widget(), "reveal-child").sync_create().build();

        *self.editor.borrow_mut() = Some(ed);
        *self.bar.borrow_mut() = Some(bar);
    }
}
