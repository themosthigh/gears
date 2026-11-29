// DUMMY
//! Attachments of the reply box: the file chooser and the chips under the
//! body. They are read and sent with the reply (see `mail::attach`).

use std::path::PathBuf;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::composer::Inner;
use crate::ui::compose::chips::chip;

impl Inner {
    /// Opens the file chooser and adds what was picked.
    pub(super) fn pick_files(self: &Rc<Self>) {
        let parent = self.w.root.root().and_downcast::<gtk::Window>();
        let me = self.clone();
        gtk::FileDialog::new().open_multiple(parent.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
            let Ok(list) = res else { return };
            let paths = (0..list.n_items()).filter_map(|n| list.item(n)).filter_map(|o| o.downcast::<gtk::gio::File>().ok()).filter_map(|f| f.path());
            me.add_files(paths.collect());
        });
    }

    pub(super) fn add_files(self: &Rc<Self>, paths: Vec<PathBuf>) {
        let problems = self.attached.borrow_mut().add_paths(&paths);
        self.rebuild_files((!problems.is_empty()).then(|| problems.join("\n")));
    }

    /// Redraws the chips; `note` is an error line shown under them.
    pub(super) fn rebuild_files(self: &Rc<Self>, note: Option<String>) {
        while let Some(c) = self.w.files.first_child() {
            self.w.files.remove(&c);
        }
        let items = self.attached.borrow().items.clone();
        for (n, a) in items.iter().enumerate() {
            let me = self.clone();
            self.w.files.append(&chip(&a.name, a.size, move || {
                me.attached.borrow_mut().remove(n);
                me.rebuild_files(None);
            }));
        }

        self.w.files.set_visible(!items.is_empty());
        self.w.files_note.set_visible(note.is_some());
        self.w.files_note.set_label(note.as_deref().unwrap_or(""));
        self.refresh();
    }
}
