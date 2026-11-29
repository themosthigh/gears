//! Reads back what the real views paint, in both themes. Needs a display:
//! `cargo test gui_probe_dark -- --ignored --nocapture`
//!
//! - the web page: computed colours of a dark-on-white newsletter, and the
//!   page background of every look, which must all be the shared surface;
//! - the GTK layers of the whole reader pane (header, thread, card, bottom
//!   bar, reply card), sampled from a rendered texture, which must all be it too.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;
use webkit6::prelude::*;

use super::super::body_view;
use super::super::ctx::Ctx;
use super::super::page::{self, Look, dark::Kind};
use super::super::palette::{SURFACE_DARK, SURFACE_LIGHT, hex};
use super::super::{MessageView, Msg};
use crate::auth::Account;
use crate::mail::{MailSource, PageRequest, SampleSource, ThreadMessage};

fn pump(for_: Duration) {
    let end = Instant::now() + for_;
    while Instant::now() < end {
        gtk::glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn find<T: IsA<gtk::Widget>>(w: &gtk::Widget, pred: &dyn Fn(&T) -> bool) -> Option<T> {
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

fn eval(view: &webkit6::WebView, js: &str) -> String {
    let out = Rc::new(RefCell::new(String::new()));
    let o = out.clone();
    view.evaluate_javascript(js, None, None, gtk::gio::Cancellable::NONE, move |r| *o.borrow_mut() = r.map(|v| v.to_str().to_string()).unwrap_or_default());
    pump(Duration::from_secs(2));
    out.take()
}

/// "text|background" of the first `<h1>`, then the page's own background.
const READ: &str = "(function(){var e=document.querySelector('h1'),c=getComputedStyle(e).color,b='none';\
    for(var n=e;n;n=n.parentElement){var x=getComputedStyle(n).backgroundColor;if(x!=='rgba(0, 0, 0, 0)'){b=x;break}}\
    return c+'|'+b+'|'+getComputedStyle(document.documentElement).backgroundColor+'|'+getComputedStyle(document.body).backgroundColor})()";

fn rgb(c: &str) -> Vec<f64> {
    c.split(['(', ')', ',']).skip(1).take(3).filter_map(|p| p.trim().parse().ok()).collect()
}

fn css_of(token: &str) -> String {
    let c = hex(token);
    format!("rgb({}, {}, {})", c.0, c.1, c.2)
}

fn ratio(a: &str, b: &str) -> f64 {
    let lum = |c: Vec<f64>| {
        let l = |v: f64| { let v = v / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
        0.2126 * l(c[0]) + 0.7152 * l(c[1]) + 0.0722 * l(c[2])
    };
    let (x, y) = (lum(rgb(a)), lum(rgb(b)));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[test]
#[ignore = "needs a display"]
#[allow(deprecated)]
fn gui_probe_dark_web_pages_paint_the_shared_surface() {
    adw::init().expect("display");
    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
    let ctx = Rc::new(Ctx::new(Arc::new(SampleSource), Account { email: "me@x.io".into(), name: None }));

    let html = "<table bgcolor=\"#ffffff\" style=\"background-color:#ffffff\"><tr><td><h1 style=\"color:#111111\">Hello</h1>\
                <p style=\"color:#555555\">Body</p></td></tr></table>";
    assert_eq!(page::dark::classify(html), Kind::Adaptable);
    let m = ThreadMessage { id: "probe-dark".into(), from_addr: "p@x.io".into(), html: Some(html.into()), ..Default::default() };

    let win = gtk::Window::new();
    let body = body_view::build(&m, &ctx);
    win.set_child(Some(&body));
    win.set_default_size(600, 300);
    win.present();
    pump(Duration::from_secs(4));

    let view = find::<webkit6::WebView>(body.upcast_ref(), &|_| true).expect("a web view");
    let adapted = eval(&view, READ);
    println!("PROBE adapted (dark): {adapted}");
    let p: Vec<&str> = adapted.split('|').collect();
    assert!(ratio(p[0], p[1]) >= 4.5, "adapted text/background {adapted}");
    assert_eq!(p[1], css_of(SURFACE_DARK), "the white table became the surface");
    assert_eq!((p[2], p[3]), (css_of(SURFACE_DARK).as_str(), css_of(SURFACE_DARK).as_str()), "page background");

    // Every look's page background, in a bare view (paper, themed, light).
    let bare = webkit6::WebView::new();
    win.set_child(Some(&bare));
    for (look, want) in [(Look::Paper, SURFACE_DARK), (Look::Theme { dark: true }, SURFACE_DARK), (Look::Adapted, SURFACE_DARK), (Look::Theme { dark: false }, SURFACE_LIGHT)] {
        bare.load_html(&page::document(html, look), None);
        pump(Duration::from_secs(2));
        let got = eval(&bare, READ);
        let p: Vec<&str> = got.split('|').collect();
        println!("PROBE {look:?}: {got}");
        assert_eq!((p[2], p[3]), (css_of(want).as_str(), css_of(want).as_str()), "{look:?}");
    }

    // The same open body restyles live when the scheme is forced light.
    win.set_child(Some(&body));
    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceLight);
    pump(Duration::from_secs(3));
    let light = eval(&view, READ);
    println!("PROBE after forcing light: {light}");
    let p: Vec<&str> = light.split('|').collect();
    assert_eq!((p[2], p[3]), (css_of(SURFACE_LIGHT).as_str(), css_of(SURFACE_LIGHT).as_str()));
}

/// The colour at (x, y) of `w` as rendered, 0..255 per channel.
fn pixel(w: &gtk::Widget, x: i32, y: i32) -> (u8, u8, u8) {
    let paintable = gtk::WidgetPaintable::new(Some(w));
    let (pw, ph) = (paintable.intrinsic_width(), paintable.intrinsic_height());
    let snap = gtk::Snapshot::new();
    gtk::gdk::prelude::PaintableExt::snapshot(&paintable, snap.upcast_ref::<gtk::gdk::Snapshot>(), f64::from(pw), f64::from(ph));
    let node = snap.to_node().expect("something is drawn");
    let renderer = w.native().and_then(|n| n.renderer()).expect("a renderer");
    let tex = renderer.render_texture(&node, None);

    let mut data = vec![0u8; (tex.width() * tex.height() * 4) as usize];
    tex.download(&mut data, (tex.width() * 4) as usize);
    let i = ((y.clamp(0, tex.height() - 1) * tex.width() + x.clamp(0, tex.width() - 1)) * 4) as usize;
    (data[i + 2], data[i + 1], data[i]) // BGRA
}

#[test]
#[ignore = "needs a display"]
#[allow(deprecated)]
fn gui_probe_dark_every_gtk_layer_of_the_reader_is_the_surface() {
    adw::init().expect("display");

    let rt = tokio::runtime::Runtime::new().unwrap();
    let acct = Account { email: "me@example.com".into(), name: None };
    let page_ = rt.block_on(SampleSource.messages(&acct, "all", PageRequest { cursor: None, limit: 5, refresh: false }, Default::default())).unwrap();
    let summary = page_.items[0].clone();

    let view = MessageView::builder().launch(Arc::new(SampleSource)).detach();
    let win = gtk::Window::new();
    win.set_child(Some(view.widget()));
    win.set_default_size(700, 600);
    win.present();
    view.emit(Msg::Show { account: acct, summary });

    for (name, scheme, token) in [("dark", adw::ColorScheme::ForceDark, SURFACE_DARK), ("light", adw::ColorScheme::ForceLight, SURFACE_LIGHT)] {
        adw::StyleManager::default().set_color_scheme(scheme);
        pump(Duration::from_secs(5));
        let want = {
            let c = hex(token);
            (c.0 as u8, c.1 as u8, c.2 as u8)
        };

        let root: gtk::Widget = view.widget().clone().upcast();
        let (w, h) = (root.width(), root.height());
        let bounds = |cls: &str| find::<gtk::Widget>(&root, &|x| x.has_css_class(cls)).and_then(|x| x.compute_bounds(&root));
        let card = bounds("thread-message").expect("a card");
        let reply = bounds("reply-card").expect("the reply card");

        // Plain areas of each layer: empty header middle, thread right edge, card margin, bottom bar edge, inside the reply card.
        let samples = [
            ("header bar", (w / 2, 20)),
            // NOTE: the strip beside the cards, not their inside: the latest card is open now and its page paints there.
            ("scroller", ((card.x() + card.width()) as i32 + 2, (card.y() as i32) + 120)),
            ("card margin", ((card.x() + card.width()) as i32 - 3, (card.y() + card.height() / 2.0) as i32)),
            ("above the thread", (w / 2, (card.y() as i32) - 2)),
            ("bottom bar", (4, h - 3)),
            ("reply card inside", ((reply.x() + 3.0) as i32, (reply.y() + reply.height() / 2.0) as i32)),
        ];
        for (layer, (x, y)) in samples {
            let got = pixel(&root, x, y);
            println!("PROBE {name} {layer}: {got:?} (want {want:?})");
            assert_eq!(got, want, "{name}: {layer}");
        }
    }
}
