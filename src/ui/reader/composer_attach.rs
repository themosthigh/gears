// DUMMY
//! Attachments of the reply box: the file chooser and the chips under the
//! body. Files are listed and kept, but sending them is not wired yet (M4.5),
//! so Send says so instead of silently dropping them.

use std::path::PathBuf;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::composer::Inner;
use crate::compose::attachments::{LIMIT_BYTES, Reason};
use crate::ui::icons;

/// What to tell the person about a file that was not added.
pub(super) fn explain(name: &str, why: Reason) -> String {
    match why {
        Reason::TooLarge => format!("{name} is too large: a message holds {} MB at most", LIMIT_BYTES / (1024 * 1024)),
        Reason::Empty => format!("{name} is empty"),
        Reason::NotAFile => format!("{name} is not a file"),
        Reason::Duplicate => format!("{name} is already attached"),
    }
}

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
        let mut problems = Vec::new();
        for p in paths {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            match self.attached.borrow_mut().try_add(&p) {
                Ok(added) => problems.extend(added.flag.map(|r| explain(&name, r))),
                Err(why) => problems.push(explain(&name, why)),
            }
        }
        self.rebuild_files((!problems.is_empty()).then(|| problems.join("\n")));
    }

    /// Redraws the chips; `note` is an error line shown under them.
    pub(super) fn rebuild_files(self: &Rc<Self>, note: Option<String>) {
        while let Some(c) = self.w.files.first_child() {
            self.w.files.remove(&c);
        }
        let items = self.attached.borrow().items.clone();
        for (n, a) in items.iter().enumerate() {
            let chip = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            chip.add_css_class("attachment-chip");
            let label = gtk::Label::new(Some(&format!("{} ({})", a.name, gtk::glib::format_size(a.size))));
            label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            label.set_max_width_chars(28);

            let rm = gtk::Button::from_icon_name(icons::chrome::CLOSE);
            rm.add_css_class("flat");
            rm.add_css_class("circular");
            let tip = format!("Remove {}", a.name);
            rm.set_tooltip_text(Some(&tip));
            rm.update_property(&[gtk::accessible::Property::Label(&tip)]);
            let me = self.clone();
            rm.connect_clicked(move |_| {
                me.attached.borrow_mut().remove(n);
                me.rebuild_files(None);
            });
            chip.append(&label);
            chip.append(&rm);
            self.w.files.append(&chip);
        }

        self.w.files.set_visible(!items.is_empty());
        self.w.files_note.set_visible(note.is_some());
        self.w.files_note.set_label(note.as_deref().unwrap_or(""));
        self.refresh();
    }
}
