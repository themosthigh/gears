//! Needs a display: `cargo test gui_probe_sidebar_compose -- --ignored --nocapture`.
//! Shows the sidebar with and without an account and saves pictures to
//! `$GEARS_PROBE_DIR` (default the temp dir) as `sidebar-*.png`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use crate::ui::sidebar::{Msg, Out, Sidebar};
use crate::auth::Account;
use crate::mail::SampleSource;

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

fn shot(w: &gtk::Widget, name: &str) {
    let dir = std::env::var("GEARS_PROBE_DIR").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    let paintable = gtk::WidgetPaintable::new(Some(w));
    let snap = gtk::Snapshot::new();
    gtk::gdk::prelude::PaintableExt::snapshot(&paintable, snap.upcast_ref::<gtk::gdk::Snapshot>(), f64::from(w.width()), f64::from(w.height()));
    let tex = w.native().and_then(|n| n.renderer()).expect("a renderer").render_texture(&snap.to_node().expect("drawn"), None);
    let path = dir.join(format!("sidebar-{name}.png"));
    tex.save_to_png(&path).expect("png saved");
    println!("PROBE picture {}", path.display());
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_sidebar_compose_button() {
    gtk::init().expect("display");
    adw::init().expect("adw");
    crate::ui::components::style::install();

    let outs = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let sink = outs.clone();
    let sidebar = Sidebar::builder().launch(Arc::new(SampleSource)).connect_receiver(move |_, o| {
        if matches!(o, Out::Compose) {
            sink.borrow_mut().push("compose".into());
        }
    });
    let win = gtk::Window::new();
    win.set_child(Some(sidebar.widget()));
    win.set_default_size(260, 520);
    win.present();
    let root: gtk::Widget = win.clone().upcast();
    let compose = || find::<gtk::Button>(&root, &|b| b.tooltip_text().as_deref() == Some("Compose a new message (Ctrl+N)")).expect("the Compose button");

    // No account: the button is there but off.
    pump(Duration::from_millis(800));
    assert!(!compose().is_sensitive());
    shot(&root, "no-account");

    for dark in [false, true] {
        adw::StyleManager::default().set_color_scheme(if dark { adw::ColorScheme::ForceDark } else { adw::ColorScheme::ForceLight });
        let acct = Account { email: "marvin@example.com".into(), name: None };
        sidebar.emit(Msg::SetAccounts { accounts: vec![acct.clone()], active: Some(acct) });
        pump(Duration::from_secs(2));

        let b = compose();
        assert!(b.is_sensitive() && b.is_visible());
        assert!(b.has_css_class("suggested-action") && b.has_css_class("pill"));
        // The pane is 260 wide with 6 px of margin each side.
        let (list_w, btn_w) = (root.width() - 12, b.compute_bounds(&root).map_or(0, |r| r.width() as i32));
        println!("PROBE button width {btn_w}, pane content width {list_w}");
        shot(&root, if dark { "dark" } else { "light" });
        assert!(btn_w >= list_w - 2, "full width within the pane");

        b.emit_clicked();
        pump(Duration::from_millis(100));
    }
    assert_eq!(outs.borrow().len(), 2, "each click reports Compose once");
}
