//! Needs a display: `cargo test gui_probe_stall -- --ignored --nocapture`
//!
//! Loads the real list and sidebar from a source that answers slowly, and
//! measures how long the GTK main loop goes without running. The spinners
//! animate on that loop, so a long gap is a frozen spinner.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use relm4::adw;
use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use crate::auth::Account;
use crate::mail::*;
use crate::ui::message_list::{self, MessageList};
use crate::ui::sidebar::{self, Sidebar};

#[path = "gui_probe_panes_helpers.rs"]
mod helpers;

/// The sample mailbox, `delay` late; `block` stalls the worker thread instead of waiting.
struct Slow {
    inner: SampleSource,
    delay: Duration,
    block: bool,
}

impl Slow {
    async fn wait(&self) {
        if self.block { std::thread::sleep(self.delay) } else { tokio::time::sleep(self.delay).await }
    }
}

#[async_trait]
impl MailSource for Slow {
    async fn folders(&self, a: &Account) -> anyhow::Result<Vec<Folder>> {
        self.wait().await;
        self.inner.folders(a).await
    }
    async fn messages(&self, a: &Account, f: &str, p: PageRequest, q: MailQuery) -> anyhow::Result<Page<MessageSummary>> {
        self.wait().await;
        self.inner.messages(a, f, p, q).await
    }
    async fn apply(&self, a: &Account, ids: &[String], x: &BulkAction) -> anyhow::Result<()> {
        self.inner.apply(a, ids, x).await
    }
    async fn send(&self, a: &Account, id: &str, body: &str) -> anyhow::Result<ThreadMessage> {
        self.inner.send(a, id, body).await
    }
    async fn message(&self, a: &Account, id: &str) -> anyhow::Result<Message> {
        self.inner.message(a, id).await
    }
    fn capabilities(&self) -> Caps {
        self.inner.capabilities()
    }
}

/// Longest gap between two ticks of a 10 ms timer over `span`.
fn longest_gap(span: Duration) -> Duration {
    let last = Rc::new(Cell::new(Instant::now()));
    let worst = Rc::new(Cell::new(Duration::ZERO));
    let (l, w) = (last.clone(), worst.clone());
    let id = gtk::glib::timeout_add_local(Duration::from_millis(10), move || {
        w.set(w.get().max(l.get().elapsed()));
        l.set(Instant::now());
        gtk::glib::ControlFlow::Continue
    });
    let end = Instant::now() + span;
    while Instant::now() < end {
        gtk::glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
    id.remove();
    worst.get()
}

fn run(block: bool) -> Duration {
    run_with(block, 1500)
}

fn run_with(block: bool, delay_ms: u64) -> Duration {
    adw::init().expect("display");
    let source: Arc<dyn MailSource> = Arc::new(Slow { inner: SampleSource, delay: Duration::from_millis(delay_ms), block });
    let nav = Sidebar::builder().launch(source.clone()).detach();
    let list = MessageList::builder().launch(source).detach();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    row.append(nav.widget());
    row.append(list.widget());
    let win = gtk::Window::new();
    win.set_child(Some(&row));
    win.set_default_size(1000, 600);
    win.present();

    let acct = Account { email: "me@example.com".into(), name: None };
    nav.emit(sidebar::Msg::SetAccounts { accounts: vec![acct.clone()], active: Some(acct.clone()) });
    list.emit(message_list::Msg::Show { account: acct, view: "inbox".into(), name: "Inbox".into() });
    let gap = longest_gap(Duration::from_millis(3500));
    drop(win);
    gap
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_stall_main_loop_while_loading_slowly_async() {
    let gap = run(false);
    println!("PROBE longest main-loop gap, async wait: {gap:?}");
    assert!(gap < Duration::from_millis(150), "the UI froze for {gap:?}");
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_stall_main_loop_while_the_worker_is_blocked() {
    let gap = run(true);
    println!("PROBE longest main-loop gap, blocked worker: {gap:?}");
    assert!(gap < Duration::from_millis(150), "the UI froze for {gap:?}");
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_stall_main_loop_while_rows_arrive_at_once() {
    let gap = run_with(false, 0);
    println!("PROBE longest main-loop gap, instant pages: {gap:?}");
    assert!(gap < Duration::from_millis(150), "the UI froze for {gap:?}");
}

/// Click Refresh against a slow source; the spinner must show different frames while it loads.
fn spinner_frames(block: bool) -> usize {
    adw::init().expect("display");
    let source: Arc<dyn MailSource> = Arc::new(Slow { inner: SampleSource, delay: Duration::from_millis(2500), block });
    let nav = Sidebar::builder().launch(source.clone()).detach();
    let list = MessageList::builder().launch(source).detach();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    row.append(nav.widget());
    row.append(list.widget());
    let win = gtk::Window::new();
    win.set_child(Some(&row));
    win.set_default_size(1000, 600);
    win.present();
    let acct = Account { email: "me@example.com".into(), name: None };
    list.emit(message_list::Msg::Show { account: acct, view: "inbox".into(), name: "Inbox".into() });
    helpers::pump(Duration::from_millis(500));

    let navw: gtk::Widget = nav.widget().clone().upcast();
    let button = helpers::find::<gtk::Button>(&navw, &|b| b.tooltip_text().as_deref() == Some("Refresh")).expect("refresh");
    let spinner = helpers::find::<adw::Spinner>(&navw, &|_| true).expect("spinner");
    let stack = helpers::find_stack(&navw, "busy").expect("stack");
    button.emit_clicked();

    let mut frames = vec![];
    for _ in 0..12 {
        helpers::pump(Duration::from_millis(110));
        println!("PROBE page {:?} mapped {}", stack.visible_child_name(), spinner.is_mapped());
        frames.push(helpers::grab(row.upcast_ref()));
    }
    println!("PROBE spinner mapped {}", spinner.is_mapped());
    frames.sort();
    frames.dedup();
    frames.len()
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_stall_spinner_keeps_animating_during_a_slow_load() {
    let n = spinner_frames(false);
    println!("PROBE distinct spinner frames over 1.3 s of a slow load: {n}");
    assert!(n >= 4, "the spinner is frozen: {n} distinct frames");
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_stall_spinner_keeps_animating_while_the_worker_is_blocked() {
    let n = spinner_frames(true);
    println!("PROBE distinct spinner frames, blocked worker: {n}");
    assert!(n >= 4, "the spinner is frozen: {n} distinct frames");
}
