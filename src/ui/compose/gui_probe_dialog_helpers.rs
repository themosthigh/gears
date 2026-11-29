//! Helpers of the new-message window probe: pumping the main loop, finding
//! widgets, saving pictures and a source that records what it is asked to send.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use relm4::adw::prelude::*;
use relm4::gtk;

use crate::auth::Account;
use crate::mail::{ApplyReport, BulkAction, MailError, MailQuery, MailSource, Message, MessageSummary, Outgoing, Page, PageRequest, SampleSource, ThreadMessage, Validity};

pub(super) fn pump(for_: Duration) {
    let end = Instant::now() + for_;
    while Instant::now() < end {
        gtk::glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub(super) fn find<T: IsA<gtk::Widget>>(w: &gtk::Widget, pred: &dyn Fn(&T) -> bool) -> Option<T> {
    if let Some(t) = w.downcast_ref::<T>().filter(|t| pred(t)) {
        return Some(t.clone());
    }
    let mut c = w.first_child();
    while let Some(child) = c {
        if let Some(t) = find(&child, pred) {
            return Some(t);
        }
        c = child.next_sibling();
    }
    None
}

/// Saves what `w` shows as a PNG.
pub(super) fn shot(w: &impl IsA<gtk::Widget>, name: &str) {
    let dir = std::env::var("GEARS_PROBE_DIR").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    let w = w.upcast_ref::<gtk::Widget>();
    let paintable = gtk::WidgetPaintable::new(Some(w));
    let snap = gtk::Snapshot::new();
    gtk::gdk::prelude::PaintableExt::snapshot(&paintable, snap.upcast_ref::<gtk::gdk::Snapshot>(), f64::from(w.width()), f64::from(w.height()));
    let node = snap.to_node().expect("something is drawn");
    let tex = w.native().and_then(|n| n.renderer()).expect("a renderer").render_texture(&node, None);
    let path = dir.join(format!("dialog-{name}.png"));
    tex.save_to_png(&path).expect("png saved");
    println!("PROBE picture {}", path.display());
}

pub(super) fn button_with_tip(root: &gtk::Widget, tip: &str) -> gtk::Widget {
    find::<gtk::Widget>(root, &|b| (b.is::<gtk::Button>() || b.is::<gtk::ToggleButton>()) && b.tooltip_text().as_deref() == Some(tip)).unwrap_or_else(|| panic!("no button with tooltip {tip:?}"))
}


/// Sample mail whose sends fail while `refuse` is set, and which keeps every message it was given.
pub(super) struct Recording {
    pub refuse: Mutex<bool>,
    pub seen: Mutex<Vec<Outgoing>>,
}

#[async_trait]
impl MailSource for Recording {
    async fn folders(&self, a: &Account) -> anyhow::Result<Vec<crate::mail::Folder>> {
        SampleSource.folders(a).await
    }

    async fn messages(&self, a: &Account, f: &str, p: PageRequest, q: MailQuery) -> anyhow::Result<Page<MessageSummary>> {
        SampleSource.messages(a, f, p, q).await
    }

    async fn apply(&self, a: &Account, ids: &[String], act: &BulkAction) -> anyhow::Result<()> {
        SampleSource.apply(a, ids, act).await
    }

    async fn apply_report(&self, a: &Account, ids: &[String], act: &BulkAction, g: &Validity) -> anyhow::Result<ApplyReport> {
        SampleSource.apply_report(a, ids, act, g).await
    }

    async fn send(&self, a: &Account, id: &str, body: &str) -> anyhow::Result<ThreadMessage> {
        SampleSource.send(a, id, body).await
    }

    async fn send_message(&self, a: &Account, out: Outgoing) -> anyhow::Result<ThreadMessage> {
        self.seen.lock().unwrap().push(out.clone());
        if *self.refuse.lock().unwrap() {
            return Err(MailError::Network("connection lost".into()).into());
        }
        SampleSource.send_message(a, out).await
    }

    async fn message(&self, a: &Account, id: &str) -> anyhow::Result<Message> {
        SampleSource.message(a, id).await
    }
}

pub(super) fn recording(refuse: bool) -> Arc<Recording> {
    Arc::new(Recording { refuse: Mutex::new(refuse), seen: Mutex::default() })
}

/// What the new-message window needs, backed by generated mail.
pub(super) fn probe_ctx() -> super::Ctx {
    super::Ctx {
        source: Arc::new(SampleSource),
        account: Account { email: "marvin@example.com".into(), name: None },
        toast: std::rc::Rc::new(|_| {}),
    }
}
