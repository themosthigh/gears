//! The row of attachment chips under a message: click to open, the arrow
//! button to save. Bytes are only fetched when one of them is used.

use std::rc::Rc;

use relm4::adw;
use relm4::gtk;
use relm4::gtk::{gio, prelude::*};

use super::attachment_files::{icon_for, safe_name, write_temp};
use super::ctx::Ctx;
use crate::mail::{Attachment, ThreadMessage};
use crate::ui::icons;

/// Chips for the downloadable files of `m`; inline images are not listed.
pub fn row(m: &ThreadMessage, ctx: &Rc<Ctx>) -> Option<gtk::FlowBox> {
    let files: Vec<&Attachment> = m.attachments.iter().filter(|a| !a.inline).collect();
    if files.is_empty() {
        return None;
    }

    let flow = gtk::FlowBox::new();
    flow.set_selection_mode(gtk::SelectionMode::None);
    flow.set_homogeneous(false);
    flow.set_max_children_per_line(4);
    flow.set_hexpand(true);
    flow.set_column_spacing(6);
    flow.set_row_spacing(6);
    for a in files {
        flow.append(&chip(&m.id, a, ctx));
    }
    Some(flow)
}

fn chip(msg_id: &str, a: &Attachment, ctx: &Rc<Ctx>) -> gtk::Box {
    let name = safe_name(&a.filename);

    let label = gtk::Label::new(Some(&name));
    label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    label.set_max_width_chars(28);
    let size = gtk::Label::new(Some(&a.size_label()));
    size.add_css_class("thread-meta");

    let inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    inner.append(&gtk::Image::from_icon_name(icon_for(&a.mime)));
    inner.append(&label);
    inner.append(&size);
    let open = gtk::Button::new();
    open.set_child(Some(&inner));
    open.add_css_class("flat");
    open.add_css_class("attachment-chip");
    open.set_tooltip_text(Some("Open"));

    let save = gtk::Button::from_icon_name(icons::attachment::SAVE);
    save.add_css_class("flat");
    save.set_tooltip_text(Some("Save as…"));
    save.set_valign(gtk::Align::Center);

    let (id, att, c) = (msg_id.to_string(), a.clone(), ctx.clone());
    open.connect_clicked(move |b| open_file(b, &c, &id, &att));
    let (id, att, c) = (msg_id.to_string(), a.clone(), ctx.clone());
    save.connect_clicked(move |b| save_file(b, &c, &id, &att));

    let out = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    out.append(&open);
    out.append(&save);
    out
}

/// Tells the user something through the window's toast overlay, if any.
fn notify(from: &impl IsA<gtk::Widget>, text: &str) {
    match from.ancestor(adw::ToastOverlay::static_type()).and_downcast::<adw::ToastOverlay>() {
        Some(overlay) => overlay.add_toast(adw::Toast::new(text)),
        None => tracing::warn!("{text}"),
    }
}

fn window_of(w: &impl IsA<gtk::Widget>) -> Option<gtk::Window> {
    w.root().and_downcast::<gtk::Window>()
}

fn open_file(button: &gtk::Button, ctx: &Rc<Ctx>, msg_id: &str, a: &Attachment) {
    button.set_sensitive(false);

    let (b, name) = (button.clone(), a.filename.clone());
    ctx.fetch_part(msg_id.to_string(), a.id.clone(), move |res| {
        b.set_sensitive(true);
        let bytes = match res {
            Ok(bytes) => bytes,
            Err(e) => return notify(&b, &format!("Couldn't download the attachment: {e}")),
        };
        match write_temp(&name, &bytes) {
            Ok(path) => {
                let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(path)));
                let b = b.clone();
                launcher.launch(window_of(&b).as_ref(), gio::Cancellable::NONE, move |r| {
                    if let Err(e) = r {
                        notify(&b, &format!("Couldn't open the attachment: {e}"));
                    }
                });
            }
            Err(e) => notify(&b, &format!("Couldn't save the attachment: {e}")),
        }
    });
}

fn save_file(button: &gtk::Button, ctx: &Rc<Ctx>, msg_id: &str, a: &Attachment) {
    let dialog = gtk::FileDialog::new();
    dialog.set_initial_name(Some(&safe_name(&a.filename)));

    let (b, ctx, id, part) = (button.clone(), ctx.clone(), msg_id.to_string(), a.id.clone());
    dialog.save(window_of(button).as_ref(), gio::Cancellable::NONE, move |picked| {
        // Cancelling the dialog is an answer, not an error.
        let Some(path) = picked.ok().and_then(|f| f.path()) else { return };

        let b2 = b.clone();
        ctx.fetch_part(id, part, move |res| match res.map_err(|e| e.to_string()).and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string())) {
            Ok(()) => notify(&b2, "Attachment saved"),
            Err(e) => notify(&b2, &format!("Couldn't save the attachment: {e}")),
        });
    });
}
