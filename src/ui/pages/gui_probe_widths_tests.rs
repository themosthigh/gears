//! Needs a display: `cargo test gui_probe_pane_widths -- --ignored --nocapture`
//!
//! Builds the real mailbox page in a window and compares the ALLOCATED widths
//! of the sidebar, list and thread with `pane_widths` over a sweep of window
//! widths (within 2px). Run it alone: GTK allows one init per process.

use std::sync::Arc;
use std::time::{Duration, Instant};

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use super::mailbox::Mailbox;
use super::pane_widths::{self, Regime};
use crate::mail::SampleSource;

fn pump(for_: Duration) {
    let end = Instant::now() + for_;
    while Instant::now() < end {
        gtk::glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
#[ignore = "needs a display"]
#[allow(deprecated)]
fn gui_probe_pane_widths_match_the_pure_module() {
    adw::init().expect("display");
    let source: Arc<dyn crate::mail::MailSource> = Arc::new(SampleSource);
    let page = Mailbox::builder().launch(source).detach();
    let win = gtk::Window::new();
    win.set_child(Some(page.widget()));
    win.present();

    let sp = |px: i32| adw::LengthUnit::Sp.from_px(f64::from(px), Some(&page.widget().settings()));
    println!("PROBE window sp list sidebar thread | expected sidebar list thread | regime");

    for width in [400, 600, 800, 1000, 1100, 1280, 1330, 1400, 1500, 1600, 1920, 2560] {
        win.set_default_size(width, 700);
        pump(Duration::from_secs(1));

        let w = sp(page.widget().width());
        let want = pane_widths::widths(w);
        let (side, list, thread) = {
            let m = page.model();
            (sp(m.sidebar.widget().width()), sp(m.list.widget().width()), sp(m.reader.widget().width()))
        };
        println!(
            "PROBE {width}px {w:.0}sp {:?}: got {side:.0} {list:.0} {thread:.0} | want {:.0} {:.0} {:.0}",
            want.regime, want.sidebar, want.list, want.thread
        );

        let near = |a: f64, b: f64, what: &str| assert!((a - b).abs() <= 2.0, "{width}px {what}: {a} vs {b}");
        match want.regime {
            Regime::Three => {
                near(side, want.sidebar, "sidebar");
                near(list, want.list, "list");
                near(thread, want.thread, "thread");
            }
            Regime::Two => {
                assert!(!page.model().sidebar.widget().is_mapped(), "{width}px sidebar is an overlay");
                near(list, want.list, "list");
                near(thread, want.thread, "thread");
            }
            Regime::Stacked => near(list, w, "stacked list fills the window"),
        }
        if want.regime != Regime::Stacked {
            assert!(list <= pane_widths::LIST_MAX + 2.0 && side <= pane_widths::SIDEBAR_WIDTH + 2.0, "{width}px max widths");
            assert!(list <= thread + 2.0, "{width}px list wider than thread");
        }
    }
}
