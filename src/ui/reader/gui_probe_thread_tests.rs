//! Renders the thread the way the reader builds it (overlay, scroller, cards,
//! sticky header) to PNGs in `OUT`, in both themes. Needs a display; run ONE
//! at a time: `cargo test gui_probe_thread -- --ignored --nocapture`.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use fake::Fake;
use fake::faker::internet::en::SafeEmail;
use fake::faker::lorem::en::{Paragraph, Sentence};
use fake::faker::name::en::Name;
use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

use super::super::ctx::Ctx;
use super::super::style;
use super::sticky::Pins;
use crate::auth::Account;
use crate::mail::{Message, MessageSummary, SampleSource, ThreadMessage};

fn pump(for_: Duration) {
    let end = std::time::Instant::now() + for_;
    while std::time::Instant::now() < end {
        gtk::glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn find<T: IsA<gtk::Widget>>(w: &gtk::Widget, pred: &dyn Fn(&T) -> bool) -> Option<T> {
    if let Some(t) = w.downcast_ref::<T>().filter(|t| pred(t)) {
        return Some(t.clone());
    }
    std::iter::successors(w.first_child(), |c| c.next_sibling()).find_map(|c| find(&c, pred))
}

const OUT: &str = "/tmp/claude-1000/-home-n00b-Projects-experimental-gears/f85a13ac-152d-4237-ac12-30efe0c6579a/scratchpad/thread";

/// A thread of plain-text messages; the last one is long enough to scroll for a while.
fn generate_sample_thread(n: usize) -> Message {
    let thread: Vec<ThreadMessage> = (0..n)
        .map(|i| {
            let paragraphs = if i + 1 == n { 30 } else { 4 };
            let body = (0..paragraphs).map(|_| Paragraph(3..6).fake::<String>()).collect::<Vec<_>>().join("\n\n");
            ThreadMessage {
                id: format!("m{i}"),
                from: Name().fake(),
                from_addr: SafeEmail().fake(),
                to: SafeEmail().fake(),
                date: format!("Friday, Nov {}, {:02}:{:02}", 10 + i, (8..20).fake::<u32>(), (0..59).fake::<u32>()),
                body,
                ..Default::default()
            }
        })
        .collect();
    let summary = MessageSummary { id: "m0".into(), subject: Sentence(3..6).fake(), ..Default::default() };
    Message { summary, to: String::new(), body: String::new(), thread }
}

fn save(w: &gtk::Widget, name: &str) {
    let paintable = gtk::WidgetPaintable::new(Some(w));
    let snap = gtk::Snapshot::new();
    gtk::gdk::prelude::PaintableExt::snapshot(&paintable, snap.upcast_ref::<gtk::gdk::Snapshot>(), f64::from(paintable.intrinsic_width()), f64::from(paintable.intrinsic_height()));
    let tex = w.native().and_then(|n| n.renderer()).expect("a renderer").render_texture(&snap.to_node().expect("drawn"), None);
    let _ = std::fs::create_dir_all(OUT);
    let _ = tex.save_to_png(format!("{OUT}/{name}.png"));
}

/// Clicks a card's header the way a pointer does.
fn click_header(card: &gtk::Widget) {
    click_row(&card.first_child().expect("header row"));
}

fn click_row(head: &gtk::Widget) {
    let controllers = head.observe_controllers();
    let click = (0..controllers.n_items()).find_map(|i| controllers.item(i).and_downcast::<gtk::GestureClick>()).expect("click");
    click.emit_by_name::<()>("released", &[&1i32, &0f64, &0f64]);
    pump(Duration::from_millis(300));
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_thread_layout_and_sticky_header() {
    adw::init().expect("display");
    let ctx = Rc::new(Ctx::new(Arc::new(SampleSource), Account { email: "me@x.io".into(), name: None }));
    let msg = generate_sample_thread(6);

    // The reader's scrolling area, built like `reader/mod.rs` builds it.
    let subject = gtk::Label::new(None);
    subject.set_xalign(0.0);
    subject.add_css_class("thread-subject");
    let cards = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(4);
    content.set_margin_end(4);
    content.append(&subject);
    content.append(&cards);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroller.add_css_class("view");
    scroller.set_child(Some(&content));
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&scroller));
    let pins = Pins::default();
    pins.attach(&overlay, &scroller);

    let win = gtk::Window::new();
    win.set_child(Some(&overlay));
    style::install(&overlay);
    win.set_default_size(560, 640);
    win.present();

    super::render(&subject, &cards, &msg, &ctx, &pins, false);
    pins.reveal_latest();

    let all: Vec<gtk::Widget> = std::iter::successors(cards.first_child(), |w| w.next_sibling()).collect();
    let root: gtk::Widget = overlay.clone().upcast();
    let adj = scroller.vadjustment();
    let folded = |c: &gtk::Widget| c.has_css_class("collapsed");
    let twin = || find::<gtk::Box>(&root, &|b| b.has_css_class("thread-pinned"));
    assert_eq!(all.iter().map(folded).collect::<Vec<_>>(), [true, true, true, true, true, false], "only the latest opens");

    for (scheme, tag) in [(adw::ColorScheme::ForceLight, "light"), (adw::ColorScheme::ForceDark, "dark")] {
        adw::StyleManager::default().set_color_scheme(scheme);
        pump(Duration::from_millis(900));
        adj.set_value(0.0);
        pump(Duration::from_millis(300));

        // Opened: closed rows above, the open latest below; no twin yet (its header is still on screen).
        save(&root, &format!("{tag}-1-open"));
        assert!(!twin().is_some_and(|t| t.is_visible()), "{tag}: twin before anything scrolled");

        // Part-way down the long body: the twin sits at the very top of the viewport.
        let latest = all[5].compute_bounds(&scroller).expect("bounds");
        adj.set_value(f64::from(latest.y()) + adj.value() + 500.0);
        pump(Duration::from_millis(300));
        println!("PROBE value {} upper {} page {} twin {:?}", adj.value(), adj.upper(), adj.page_size(), twin().map(|t| t.is_visible()));
        let t = twin().filter(|t| t.is_visible()).expect("the twin shows while the body scrolls");
        let at = t.compute_bounds(&root).expect("bounds");
        println!("PROBE {tag} twin at y={} h={} x={} w={}", at.y(), at.height(), at.x(), at.width());
        assert!(at.y().abs() < 1.0, "{tag}: twin not at the top: {}", at.y());
        save(&root, &format!("{tag}-2-sticky"));

        // Open the message before it too, then scroll until its end meets the latest's header.
        click_header(&all[4]);
        adj.set_value(0.0);
        pump(Duration::from_millis(200));
        let prev = all[4].compute_bounds(&scroller).expect("bounds");
        let prev_top = f64::from(prev.y());
        let head_h = f64::from(all[4].first_child().expect("row").height() + 8);
        adj.set_value(prev_top + f64::from(prev.height()) - head_h / 2.0);
        pump(Duration::from_millis(300));
        let t = twin().filter(|t| t.is_visible()).expect("twin while pushed");
        let at = t.compute_bounds(&root).expect("bounds");
        println!("PROBE {tag} pushed twin at y={}", at.y());
        assert!(at.y() < -5.0 && at.y() > -head_h as f32, "{tag}: pushed by the next header, y = {}", at.y());
        save(&root, &format!("{tag}-3-pushed"));

        // Clicking the twin folds its card and keeps the reader there.
        adj.set_value(prev_top + 300.0);
        pump(Duration::from_millis(300));
        click_row(t.first_child().as_ref().expect("twin row"));
        pump(Duration::from_millis(500));
        assert!(folded(&all[4]), "{tag}: the click on the twin did not fold the card");
        save(&root, &format!("{tag}-4-folded-from-twin"));

        // Back to the starting state for the next theme.
        click_header(&all[4]);
        click_header(&all[4]);
    }
}
