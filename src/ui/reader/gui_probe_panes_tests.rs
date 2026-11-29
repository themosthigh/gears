//! Needs a display: `cargo test gui_probe_panes -- --ignored --nocapture`
//!
//! Renders the real sidebar and message list next to each other in both
//! themes and at two window widths, and reads back the pixels: both panes
//! must be their fixed grey whatever the width, with no line under any header
//! (sidebar, list and its search row, reader). Also: the refresh button really
//! spins when clicked and goes back to idle, no header button keeps a
//! background, and the resting reply bar is as tall as the list's filter bar.

use std::sync::Arc;
use std::time::Duration;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

#[path = "gui_probe_panes_helpers.rs"]
mod helpers;

use super::*;
use helpers::*;
use crate::ui::reader::palette::{self, hex};
use crate::mail::SampleSource;
use crate::ui::message_list::{self, MessageList};
use crate::ui::reader::MessageView;
use crate::ui::sidebar::Sidebar;

#[test]
#[ignore = "needs a display"]
#[allow(deprecated)]
fn gui_probe_panes_keep_their_grey_at_any_width() {
    adw::init().expect("display");
    install();

    let source: Arc<dyn crate::mail::MailSource> = Arc::new(SampleSource);
    let nav = Sidebar::builder().launch(source.clone()).detach();
    let list = MessageList::builder().launch(source.clone()).detach();
    let reader = MessageView::builder().launch(source).detach();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    for w in [nav.widget().upcast_ref::<gtk::Widget>(), list.widget().upcast_ref(), reader.widget().upcast_ref()] {
        w.set_hexpand(true);
        row.append(w);
    }
    let win = gtk::Window::new();
    win.set_child(Some(&row));
    win.present();

    for (name, scheme, dark) in [("dark", adw::ColorScheme::ForceDark, true), ("light", adw::ColorScheme::ForceLight, false)] {
        adw::StyleManager::default().set_color_scheme(scheme);
        for width in [1100, 560] {
            win.set_default_size(width, 600);
            pump(Duration::from_secs(2));
            let root: gtk::Widget = row.clone().upcast();

            for (pane, widget, class) in [("sidebar", nav.widget().clone().upcast::<gtk::Widget>(), SIDEBAR_CLASS), ("list", list.widget().clone().upcast(), LIST_CLASS)] {
                let b = widget.compute_bounds(&root).expect("bounds");
                let want = {
                    let c = hex(colours(class, dark).0);
                    (c.0 as u8, c.1 as u8, c.2 as u8)
                };
                // The header strip above its buttons, and the empty bottom corner of the pane.
                for (what, (x, y)) in [("header", (b.x() + b.width() / 2.0, 2.0)), ("bottom", (b.x() + b.width() - 12.0, b.height() - 6.0))] {
                    let got = pixel(&root, x as i32, y as i32);
                    println!("PROBE {name} {width}px {pane} {what}: {got:?} (want {want:?})");
                    assert_eq!(got, want, "{name} {width}px {pane} {what}");
                }

                let mut bars = vec![];
                nodes(&widget, "headerbar", &mut bars);
                let bar = bars.into_iter().find(|h| h.is_mapped()).expect("a header bar");
                assert_no_line(&root, &bar, b.x() + 2.0, want, &format!("{name} {width}px {pane} header"));

                // Neither the header's buttons nor anything else in it is a toggle with a checked look.
                assert!(find::<gtk::ToggleButton>(&bar, &is_real_toggle).is_none(), "{pane} header has a toggle button");
                assert_flat(&bar, pane);
            }

            // The reader's header sits on the shared surface.
            let rb = reader.widget().compute_bounds(&root).expect("bounds");
            let mut bars = vec![];
            nodes(reader.widget().upcast_ref(), "headerbar", &mut bars);
            let bar = bars.into_iter().find(|h| h.is_mapped()).expect("the reader's header bar");
            assert_no_line(&root, &bar, rb.x() + 2.0, rgb_of(palette::surface(dark)), &format!("{name} {width}px reader header"));
            assert!(find::<gtk::ToggleButton>(&bar, &is_real_toggle).is_none(), "the reader header has a toggle button");
            assert_flat(&bar, "reader");

            // The list's search row, opened.
            list.emit(message_list::Msg::SearchToggled(true));
            pump(Duration::from_millis(600));
            let lb = list.widget().compute_bounds(&root).expect("bounds");
            let mut bars = vec![];
            nodes(list.widget().upcast_ref(), "searchbar", &mut bars);
            let search = bars.into_iter().find(|h| h.is_mapped()).expect("the search bar");
            assert_no_line(&root, &search, lb.x() + 2.0, rgb_of(colours(LIST_CLASS, dark).0), &format!("{name} {width}px search row"));
            list.emit(message_list::Msg::SearchToggled(false));
            pump(Duration::from_millis(400));
        }
    }

    // The refresh button, for real: click it.
    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceLight);
    win.set_default_size(1100, 600);
    pump(Duration::from_secs(1));
    let root: gtk::Widget = row.clone().upcast();
    let navw: gtk::Widget = nav.widget().clone().upcast();
    let button = find::<gtk::Button>(&navw, &|b| b.tooltip_text().as_deref() == Some("Refresh")).expect("the refresh button");
    let stack = find_stack(&navw, "busy").expect("the refresh button's stack");
    let spinner = find::<adw::Spinner>(&navw, &|_| true).expect("the spinner");
    let quiet = |what: &str| {
        let b = button.compute_bounds(&root).expect("bounds");
        let got = pixel(&root, (b.x() + 3.0) as i32, (b.y() + b.height() / 2.0) as i32);
        println!("PROBE refresh button {what}: edge pixel {got:?}, classes {:?}", button.css_classes());
        assert_eq!(got, rgb_of(colours(SIDEBAR_CLASS, false).0), "{what}: the button keeps a background");
        assert!(!button.has_css_class("checked") && !button.has_css_class("suggested-action") && !button.has_visible_focus(), "{what}: {:?}", button.css_classes());
    };
    assert_eq!(stack.visible_child_name().as_deref(), Some("idle"));
    quiet("idle");

    button.emit_clicked();
    pump(Duration::from_millis(150));
    println!("PROBE after click: page {:?}, mapped {}", stack.visible_child_name(), spinner.is_mapped());
    assert_eq!(stack.visible_child_name().as_deref(), Some("busy"));
    assert!(spinner.is_mapped(), "the spinner is on screen and spinning");
    quiet("spinning");

    // Even an instant reload keeps it up for the minimum time, then it goes back.
    pump(Duration::from_millis(300));
    assert_eq!(stack.visible_child_name().as_deref(), Some("busy"), "gone before the minimum time");
    pump(Duration::from_millis(1500));
    assert_eq!(stack.visible_child_name().as_deref(), Some("idle"));
    assert!(!spinner.is_mapped());
    quiet("after the click");

    // The resting reply bar is as tall as the list's filter bar.
    let reply = crate::ui::reader::composer::ReplyBox::new(|_, _, _, _| {});
    reply.widget().set_valign(gtk::Align::Start);
    row.append(reply.widget());
    pump(Duration::from_secs(1));
    let filter = find::<gtk::Box>(list.widget().upcast_ref(), &|b| b.has_css_class("linked") && b.is_mapped()).expect("the filter bar");
    let filter_h = filter.height() + filter.margin_top() + filter.margin_bottom();
    let bar = reply.widget().compute_bounds(&root).expect("bounds");
    println!("PROBE bar heights: filter {filter_h}, resting reply {}", bar.height());
    assert!((f64::from(filter_h) - f64::from(bar.height())).abs() <= 1.0, "filter {filter_h} vs reply {}", bar.height());
}
