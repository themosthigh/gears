//! Attachments of the new-message window: the file chooser, drag and drop
//! onto the whole window (with a scrim) and the chips under the body.

use std::path::PathBuf;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::chips::chip;
use super::dialog::Inner;

impl Inner {
    /// Opens the file chooser and adds what was picked.
    pub(super) fn pick_files(self: &Rc<Self>) {
        let add = self.act_with(|i, paths| i.add_files(paths));
        gtk::FileDialog::new().open_multiple(Some(&self.w.window), gtk::gio::Cancellable::NONE, move |res| {
            let Ok(list) = res else { return };
            let paths = (0..list.n_items()).filter_map(|n| list.item(n)).filter_map(|o| o.downcast::<gtk::gio::File>().ok()).filter_map(|f| f.path());
            add(paths.collect());
        });
    }

    /// Files dropped anywhere on the window are attached like picked ones.
    // NOTE: capture phase, because the web view swallows drops before they bubble up.
    pub(super) fn wire_drop(self: &Rc<Self>) {
        let drop = gtk::DropTarget::new(gtk::gdk::FileList::static_type(), gtk::gdk::DragAction::COPY);
        drop.set_propagation_phase(gtk::PropagationPhase::Capture);

        let scrim = self.w.scrim.clone();
        drop.connect_enter(move |_, _, _| {
            scrim.set_visible(true);
            gtk::gdk::DragAction::COPY
        });
        let scrim = self.w.scrim.clone();
        drop.connect_leave(move |_| scrim.set_visible(false));

        let (scrim, add) = (self.w.scrim.clone(), self.act_with(|i, paths| i.add_files(paths)));
        drop.connect_drop(move |_, value, _, _| {
            scrim.set_visible(false);
            let Ok(list) = value.get::<gtk::gdk::FileList>() else { return false };
            add(list.files().iter().filter_map(|f| f.path()).collect());
            true
        });
        self.w.window.add_controller(drop);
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
            let remove = self.act(move |i| {
                i.attached.borrow_mut().remove(n);
                i.rebuild_files(None);
            });
            self.w.files.append(&chip(&a.name, a.size, remove));
        }

        self.w.files.set_visible(!items.is_empty());
        self.show_note(note.as_deref());
        self.refresh();
    }
}
