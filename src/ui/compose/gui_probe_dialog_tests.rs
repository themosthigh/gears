//! Needs a display: `cargo test gui_probe_dialog -- --ignored --nocapture`.
//! One test on purpose; GTK may only be initialised on the main thread.
//! Pictures go to `$GEARS_PROBE_DIR` (default the temp dir) as `dialog-*.png`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use super::dialog::OPEN;
use super::editor::In;
use super::gui_probe_dialog_helpers::*;
use crate::ui::reader::palette::define_surface;

#[test]
#[ignore = "needs a display"]
fn gui_probe_dialog_behaviour_and_pictures() {
    gtk::init().expect("display");
    adw::init().expect("adw");

    let provider = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(&gtk::gdk::Display::default().unwrap(), &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    let toasts = Rc::new(RefCell::new(Vec::<String>::new()));

    let parent = gtk::Window::new();
    parent.set_default_size(300, 200);
    parent.present();

    for dark in [false, true] {
        let tag = if dark { "dark" } else { "light" };
        adw::StyleManager::default().set_color_scheme(if dark { adw::ColorScheme::ForceDark } else { adw::ColorScheme::ForceLight });
        provider.load_from_string(&define_surface(dark));
        toasts.borrow_mut().clear();

        let sink = toasts.clone();
        let source = recording(true);
        let mut ctx = probe_ctx();
        ctx.source = source.clone();
        ctx.toast = Rc::new(move |t| sink.borrow_mut().push(t.into()));
        super::open_with(&parent, ctx, super::Prefill::default());
        pump(Duration::from_secs(2));
        let inner = OPEN.with(|o| o.borrow().last().cloned()).expect("the window is registered");
        let win = inner.w.window.clone();
        let root: gtk::Widget = win.clone().upcast();

        // Fresh: nobody to send to, default title, the account shown.
        assert_eq!(win.title().as_deref(), Some("New message"));
        assert!(!inner.w.send.is_sensitive());
        assert_eq!(inner.w.send.tooltip_text().as_deref(), Some("Add a recipient first"));
        assert_eq!(inner.w.title.subtitle(), "as marvin@example.com");
        assert!(!inner.w.cc_row.is_visible() && !inner.w.bcc_row.is_visible());
        shot(&win, &format!("{tag}-1-fresh"));

        // An invalid address is flagged and blocks Send; a valid one frees it.
        inner.w.to.set_text("ana@example.com, nope");
        assert!(inner.w.to.has_css_class("error") && !inner.w.send.is_sensitive());
        inner.w.to.set_text("ana@example.com");
        assert!(!inner.w.to.has_css_class("error") && inner.w.send.is_sensitive());
        assert_eq!(inner.w.send.tooltip_text().as_deref(), Some("Send (Ctrl+Enter)"));

        // The title follows the subject; Cc and Bcc rows are revealed by their links.
        inner.w.subject.set_text("Lunch on Friday?");
        assert_eq!(win.title().as_deref(), Some("Lunch on Friday?"));
        button_with_tip(&root, "Add Cc recipients").downcast::<gtk::Button>().unwrap().emit_clicked();
        button_with_tip(&root, "Add Bcc recipients").downcast::<gtk::Button>().unwrap().emit_clicked();
        assert!(inner.w.cc_row.is_visible() && inner.w.bcc_row.is_visible());
        inner.w.cc.set_text("bo@example.com");
        inner.w.bcc.set_text("cy@example.com");

        // Body, format strip and attachments.
        inner.editor.borrow().as_ref().unwrap().emit(In::InsertText("Shall we meet at noon?".into()));
        pump(Duration::from_secs(1));
        inner.w.aa.set_active(true);
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("menu.pdf"), dir.path().join("R\u{e9}sum\u{e9}.txt"));
        std::fs::write(&a, vec![1u8; 120_000]).unwrap();
        std::fs::write(&b, b"x").unwrap();
        inner.add_files(vec![a, b, dir.path().join("gone.bin")]);
        pump(Duration::from_millis(800));
        assert_eq!(inner.attached.borrow().items.len(), 2);
        assert!(inner.w.note.is_visible(), "the refused file is explained");
        shot(&win, &format!("{tag}-2-filled-strip-chips-note"));

        // Closing with content asks first: the window stays.
        win.close();
        pump(Duration::from_millis(500));
        assert!(win.is_visible(), "a draft with content is not thrown away silently");
        win.visible_dialog().expect("the discard question is showing").force_close();
        pump(Duration::from_millis(300));

        // A send the source refuses keeps everything, says so and unlocks the window.
        inner.w.send.emit_clicked();
        pump(Duration::from_secs(4));
        assert!(!inner.busy.get() && win.is_visible(), "busy {} visible {}", inner.busy.get(), win.is_visible());
        assert!(inner.w.note.is_visible() && inner.w.note.label().starts_with("Couldn't send"), "{}", inner.w.note.label());
        assert_eq!(inner.w.subject.text(), "Lunch on Friday?");
        assert_eq!(inner.attached.borrow().items.len(), 2);
        shot(&win, &format!("{tag}-3-send-error"));

        // Retrying unchanged content succeeds, closes the window and toasts; the retry
        // is the same message (same Message-ID) and carries the attachments by path.
        *source.refuse.lock().unwrap() = false;
        inner.w.send.emit_clicked();
        pump(Duration::from_secs(4));
        assert_eq!(toasts.borrow().as_slice(), ["Message sent"]);
        assert!(!win.is_mapped(), "the window closed");

        let seen = source.seen.lock().unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].message_id, seen[1].message_id, "a retry keeps its Message-ID");
        let out = &seen[1];
        assert_eq!((out.from.as_str(), out.to.as_slice(), out.cc.as_slice(), out.bcc.as_slice()), ("marvin@example.com", &["ana@example.com".to_string()][..], &["bo@example.com".to_string()][..], &["cy@example.com".to_string()][..]));
        assert!(out.in_reply_to.is_none() && out.references.is_empty() && out.thread_of.is_none());
        assert_eq!(out.subject, "Lunch on Friday?");
        assert!(out.body.contains("Shall we meet at noon?") && out.html.as_deref().is_some_and(|h| h.contains("noon")));
        assert_eq!(out.attachments.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["menu.pdf", "R\u{e9}sum\u{e9}.txt"]);
        assert_eq!(out.attachments[0].mime, "application/pdf");
        assert!(out.attachments.iter().all(|f| f.bytes.is_empty()), "bytes are read by the mailer, off the UI thread");
    }
}
