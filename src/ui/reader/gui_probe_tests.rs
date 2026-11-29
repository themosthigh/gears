//! Needs a display (run with `GDK_BACKEND=broadway` or a real session):
//! `cargo test gui_probe -- --ignored --nocapture`. Not part of the normal run.

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use relm4::gtk;
use relm4::gtk::prelude::*;
use webkit6::prelude::*;

use std::sync::atomic::Ordering;

use super::body_view;
use super::ctx::Ctx;
use super::web_env::REMOTE_ALLOWED_REQUESTS;
use crate::auth::Account;
use crate::mail::{SampleSource, ThreadMessage};

fn pump(for_: Duration) {
    let end = Instant::now() + for_;
    while Instant::now() < end {
        gtk::glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn find_button(w: &gtk::Widget, label: &str) -> Option<gtk::Button> {
    if let Some(b) = w.downcast_ref::<gtk::Button>().filter(|b| b.label().as_deref() == Some(label)) {
        return Some(b.clone());
    }
    let mut c = w.first_child();
    while let Some(child) = c {
        if let Some(b) = find_button(&child, label) {
            return Some(b);
        }
        c = child.next_sibling();
    }
    None
}

fn find_view(w: &gtk::Widget) -> Option<webkit6::WebView> {
    if let Some(v) = w.downcast_ref::<webkit6::WebView>() {
        return Some(v.clone());
    }
    let mut c = w.first_child();
    while let Some(child) = c {
        if let Some(v) = find_view(&child) {
            return Some(v);
        }
        c = child.next_sibling();
    }
    None
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_height_follows_the_content() {
    gtk::init().expect("display");
    let ctx = Rc::new(Ctx::new(Arc::new(SampleSource), Account { email: "me@x.io".into(), name: None }));

    let paragraphs: String = (0..30).map(|i| format!("<p>paragraph {i} lorem ipsum dolor sit amet</p>")).collect();
    let m = ThreadMessage {
        from_addr: "probe@x.io".into(),
        html: Some(format!("{paragraphs}<img src=\"https://example.com/a.png\" width=\"40\" height=\"40\"><script>document.title='x'</script>")),
        ..Default::default()
    };

    let win = gtk::Window::new();
    let scroller = gtk::ScrolledWindow::new();
    let body = body_view::build(&m, &ctx);
    scroller.set_child(Some(&body));
    win.set_child(Some(&scroller));
    win.set_default_size(600, 400);
    win.present();

    pump(Duration::from_secs(6));
    let view = find_view(body.upcast_ref()).expect("a web view");
    let (_, h, _, _) = view.measure(gtk::Orientation::Vertical, 600);
    println!("PROBE view min height = {h}");
    assert!(h > 300, "the view did not grow to its content: {h}");

    // The page's own script must not have run (it would set a title).
    println!("PROBE title = {:?}", view.title());
    assert!(view.title().is_none_or(|t| t.is_empty()), "page script ran");

    // Nothing asks for an image before the user allows it.
    let asked = REMOTE_ALLOWED_REQUESTS.load(Ordering::SeqCst);
    println!("PROBE image requests before opt-in = {asked}");
    assert_eq!(asked, 0);

    find_button(body.upcast_ref(), "Load images").expect("the banner").emit_clicked();
    pump(Duration::from_secs(4));
    let asked = REMOTE_ALLOWED_REQUESTS.load(Ordering::SeqCst);
    println!("PROBE image requests after opt-in = {asked}");
    assert!(asked >= 1, "the opt-in did not reach the handler");
}

/// Runs `js` in the isolated world and returns its number result.
fn eval_number(view: &webkit6::WebView, js: &str) -> f64 {
    let out = Rc::new(std::cell::Cell::new(f64::NAN));
    let o = out.clone();
    view.evaluate_javascript(js, None, None, gtk::gio::Cancellable::NONE, move |r| {
        if let Ok(v) = r {
            o.set(v.to_double());
        }
    });
    pump(Duration::from_secs(2));
    out.get()
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_inline_images_and_chips_come_from_the_message() {
    use crate::mail::{MailSource, PageRequest};

    gtk::init().expect("display");
    let acct = Account { email: "me@example.com".into(), name: None };
    let source: Arc<dyn MailSource> = Arc::new(SampleSource);
    let ctx = Rc::new(Ctx::new(source.clone(), acct.clone()));

    let rt = tokio::runtime::Runtime::new().unwrap();
    // A sample message that has an inline image and a downloadable file.
    let page = rt.block_on(source.messages(&acct, "all", PageRequest { cursor: None, limit: 200, refresh: false }, Default::default())).unwrap();
    let m = page
        .items
        .iter()
        .flat_map(|r| rt.block_on(source.message(&acct, &r.id)).unwrap().thread)
        .find(|t| t.html.is_some() && t.attachments.iter().any(|a| a.inline))
        .expect("a sample message with an inline image");

    let win = gtk::Window::new();
    let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let body = body_view::build(&m, &ctx);
    col.append(&body);
    if let Some(files) = super::attachments::row(&m, &ctx) {
        col.append(&files);
    }
    win.set_child(Some(&col));
    win.set_default_size(600, 400);
    win.present();
    pump(Duration::from_secs(6));

    let view = find_view(body.upcast_ref()).expect("a web view");
    let n = eval_number(&view, "(function(){var i=document.querySelector('img[src^=\"gears-cid\"]');return i&&i.complete?i.naturalWidth:-1;})()");
    println!("PROBE inline image natural width = {n}");
    assert_eq!(n, 16.0, "the cid image was not served");
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_flat_cards_parse_and_toggle() {
    gtk::init().expect("display");

    let errors = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let provider = gtk::CssProvider::new();
    let e = errors.clone();
    provider.connect_parsing_error(move |_, _, err| e.borrow_mut().push(err.to_string()));
    provider.load_from_string(&super::style::css());
    println!("PROBE css errors = {:?}", errors.borrow());
    assert!(errors.borrow().is_empty());

    let acct = Account { email: "me@example.com".into(), name: None };
    let ctx = Rc::new(Ctx::new(Arc::new(SampleSource), acct));
    let thread: Vec<ThreadMessage> = (0..3)
        .map(|i| ThreadMessage { id: i.to_string(), from: "Ana".into(), from_addr: "a@x.io".into(), body: "hello".into(), html: (i == 2).then(|| "<p>hi</p>".into()), ..Default::default() })
        .collect();

    let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let plan = super::thread::plan(&vec![None; thread.len()]);
    let cards: Vec<gtk::Box> = thread.iter().zip(&plan).map(|(m, v)| super::card::build(m, *v, &ctx).0).collect();
    cards.iter().for_each(|c| col.append(c));
    let win = gtk::Window::new();
    win.set_child(Some(&col));
    win.present();
    pump(Duration::from_secs(2));

    // Only the latest opens by itself: one web view, in the last card.
    let views = |c: &gtk::Box| find_view(c.upcast_ref()).is_some();
    assert_eq!(cards.iter().map(views).collect::<Vec<_>>(), [false, false, true]);

    // The head row is the click target; opening builds the web view, folding drops it.
    let toggle = |c: &gtk::Box| {
        let head = c.first_child().expect("header row");
        let controllers = head.observe_controllers();
        let click = (0..controllers.n_items()).find_map(|i| controllers.item(i).and_downcast::<gtk::GestureClick>()).expect("click");
        click.emit_by_name::<()>("released", &[&1i32, &0f64, &0f64]);
        pump(Duration::from_millis(300));
    };
    toggle(&cards[2]);
    assert!(!views(&cards[2]), "the web view outlived its message being folded");
    toggle(&cards[2]);
    assert!(views(&cards[2]), "opening the message did not build its web view");
}
