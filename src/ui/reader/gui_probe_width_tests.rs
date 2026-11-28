//! Display probe for the reader's minimum width. Run under broadway, one
//! test per process:
//! `GDK_BACKEND=broadway cargo test gui_probe_width -- --ignored --nocapture`

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use fake::Fake;
use fake::faker::lorem::en::Word;
use relm4::adw;
use relm4::gtk;
use relm4::gtk::prelude::*;

use super::ctx::Ctx;
use super::{attachments, card, thread::Vis};
use crate::auth::Account;
use crate::mail::{Attachment, SampleSource, ThreadMessage};

/// Widest the reader may ask for; the narrowest pane the app allows is 360.
const LIMIT: i32 = 300;

fn pump(for_: Duration) {
    let end = Instant::now() + for_;
    while Instant::now() < end {
        gtk::glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A word with no break opportunity, far wider than any pane.
fn generate_sample_unbreakable() -> String {
    (0..60).map(|_| Word().fake::<String>()).collect::<Vec<_>>().concat()
}

fn generate_sample_message(html: Option<String>, long: &str) -> ThreadMessage {
    let file = Attachment { filename: format!("{long}.pdf"), mime: "application/pdf".into(), size: 2048, ..Default::default() };
    ThreadMessage {
        id: "m".into(),
        from: long.into(),
        from_addr: format!("{long}@example.com"),
        to: format!("{long}@example.com, {long}@example.org"),
        date: "Mon, 3 Jan 2030, 10:15".into(),
        body: format!("{long}\n\n> {long}\n\n{long}"),
        html,
        attachments: vec![file],
        ..Default::default()
    }
}

/// Builds the reader's scrolling content the way `reader/mod.rs` does and
/// returns its minimum width.
fn min_width_of(m: &ThreadMessage) -> i32 {
    gtk::init().expect("display");
    let ctx = Rc::new(Ctx::new(Arc::new(SampleSource), Account { email: "me@x.io".into(), name: None }));

    let cards = gtk::Box::new(gtk::Orientation::Vertical, 0);
    cards.append(&card::build(m, Vis::Expanded, &ctx));
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_start(18);
    content.set_margin_end(18);
    content.append(&cards);
    let clamp = adw::Clamp::new();
    clamp.set_maximum_size(720);
    clamp.set_child(Some(&content));
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroller.set_child(Some(&clamp));

    let win = gtk::Window::new();
    win.set_child(Some(&scroller));
    win.set_default_size(400, 500);
    win.present();
    pump(Duration::from_secs(5));

    let (min, nat, _, _) = scroller.measure(gtk::Orientation::Horizontal, -1);
    println!("PROBE reader min width = {min}, natural = {nat}");
    min
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_width_plain_text_with_a_long_word() {
    let long = generate_sample_unbreakable();
    let min = min_width_of(&generate_sample_message(None, &long));
    assert!(min <= LIMIT, "plain text raised the minimum width to {min}");
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_width_html_with_a_wide_table_and_long_word() {
    let long = generate_sample_unbreakable();
    let html = format!("<p>{long}</p><table width=\"1600\"><tr><td width=\"1600\">{long}</td></tr></table><a href=\"https://x.io/{long}\">{long}</a>");
    let min = min_width_of(&generate_sample_message(Some(html), &long));
    assert!(min <= LIMIT, "html raised the minimum width to {min}");
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_width_chips_alone_stay_narrow() {
    let long = generate_sample_unbreakable();
    gtk::init().expect("display");
    let ctx = Rc::new(Ctx::new(Arc::new(SampleSource), Account { email: "me@x.io".into(), name: None }));
    let row = attachments::row(&generate_sample_message(None, &long), &ctx).expect("a chip");

    let (min, _, _, _) = row.measure(gtk::Orientation::Horizontal, -1);
    println!("PROBE chips min width = {min}");
    assert!(min <= LIMIT, "the chip row asks for {min}");
}
