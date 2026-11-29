//! Needs a display: `cargo test gui_probe_reply -- --ignored --nocapture`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use relm4::gtk;
use relm4::gtk::prelude::*;
use webkit6::prelude::*;

use super::*;
use crate::mail::compose_samples_tests::*;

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

/// Tooltips of the interactive controls under `w`, in layout order.
fn tips(w: &gtk::Widget, out: &mut Vec<String>) {
    if w.is::<gtk::Button>() || w.is::<gtk::MenuButton>() || w.is::<gtk::DropDown>() || w.is::<gtk::ToggleButton>() {
        out.extend(w.tooltip_text().map(|t| t.to_string()));
        return;
    }
    let mut c = w.first_child();
    while let Some(child) = c {
        tips(&child, out);
        c = child.next_sibling();
    }
}

fn eval(view: &webkit6::WebView, js: &str) -> String {
    let out = Rc::new(RefCell::new(String::new()));
    let o = out.clone();
    view.evaluate_javascript(js, None, None, gtk::gio::Cancellable::NONE, move |r| *o.borrow_mut() = r.map(|v| v.to_str().to_string()).unwrap_or_default());
    pump(Duration::from_millis(500));
    let s = out.borrow().clone();
    s
}

const ROOT: &str = "document.getElementById('gears-editor')";

#[test]
#[ignore = "needs a display"]
fn gui_probe_reply_box_wiring() {
    gtk::init().expect("display");
    relm4::adw::init().expect("adw");

    let sent = Rc::new(RefCell::new(Vec::<(String, Mode, String)>::new()));
    let s = sent.clone();
    let reply = ReplyBox::new(move |html, mode, line, _files| s.borrow_mut().push((html, mode, line)));

    let mut target = generate_sample_target(&mut generate_sample_rng(9), "ana@x.io", &["me@x.io"], &["bo@x.io"], false);
    target.date = "Mon, 3 Mar 2025".into();
    target.html = Some("<p>the <b>original</b> message</p><script>1</script>".into());
    let ctx = super::super::send::reply_ctx("me@x.io", &target, "Hello");
    reply.set_context(ctx.clone());

    let win = gtk::Window::new();
    win.set_child(Some(reply.widget()));
    win.set_default_size(700, 500);
    win.present();
    pump(Duration::from_secs(1));
    let i = reply.0.clone();
    let root = reply.widget().clone().upcast::<gtk::Widget>();

    // Resting: no web view, the card's inside hidden, no avatar, no border, one big target.
    println!("PROBE resting: web view = {}, open card visible = {}", find::<webkit6::WebView>(&root, &|_| true).is_some(), i.w.open.is_visible());
    assert!(find::<webkit6::WebView>(&root, &|_| true).is_none() && !i.w.open.is_visible() && i.w.rest.is_visible());
    assert!(i.w.card.has_css_class("resting"));
    let bar = i.w.rest.compute_bounds(&i.w.root).expect("bounds");
    assert!(bar.x() == 0.0 && bar.width() as i32 >= i.w.root.width() && (bar.height() - crate::ui::components::style::BOTTOM_BAR_HEIGHT as f32).abs() <= 1.0, "the resting button fills the whole bar");
    assert_eq!(i.w.mode_btn.icon_name().as_deref(), Some("mail-reply-sender-symbolic"));

    // The first typed character expands the box and is replayed into the editor.
    let typing = i.w.rest.observe_controllers().into_iter().flatten().filter_map(|o| o.downcast::<gtk::EventControllerKey>().ok()).next().expect("key controller");
    typing.emit_by_name::<bool>("key-pressed", &[&0x68u32, &0u32, &gtk::gdk::ModifierType::empty()]);
    pump(Duration::from_secs(3));
    let view = find::<webkit6::WebView>(&root, &|_| true).expect("a web view after the first keystroke");
    println!("PROBE body = {}", eval(&view, "document.body.innerHTML"));
    let typed = eval(&view, &format!("{ROOT}.firstChild.textContent"));
    println!("PROBE first typed character replayed = {typed:?}, editor box height = {}", i.w.editor_box.height_request());
    assert_eq!(typed, "h");
    assert!(i.w.editor_box.height_request() >= 120);

    // The quoted original: folded by default, still in the document, shown by the chip.
    let display = |v: &webkit6::WebView| eval(v, &format!("getComputedStyle({ROOT}.querySelector(':scope>blockquote:last-child')).display"));
    println!("PROBE quote display folded = {}, chip visible = {}", display(&view), i.w.chip.is_visible());
    assert!(display(&view) == "none" && i.w.chip.is_visible() && eval(&view, &format!("{ROOT}.innerHTML")).contains("original"));
    i.w.chip.set_active(true);
    pump(Duration::from_millis(500));
    println!("PROBE quote display after chip = {}", display(&view));
    assert_ne!(display(&view), "none");
    i.w.chip.set_active(false);

    // Recipients: prefilled, validated, and Send says why it is off.
    println!("PROBE recipients = {:?}, send tip = {:?}", i.w.addr.text(), i.w.send.tooltip_text());
    assert_eq!(i.w.addr.text(), ctx.line(Mode::Reply));
    i.w.addr.set_text("not an address");
    println!("PROBE bad line: send sensitive = {}, tip = {:?}", i.w.send.is_sensitive(), i.w.send.tooltip_text());
    assert!(!i.w.send.is_sensitive() && i.w.addr.has_css_class("error"));
    i.w.addr.set_text(&ctx.line(Mode::Reply));

    // Typing state reaches the format bar; the bar has Gmail's order.
    eval(&view, &format!("{ROOT}.firstChild.innerHTML='<b>hello</b> there';var x=document.createRange();x.setStart({ROOT}.querySelector('b').firstChild,2);x.collapse(true);var s=getSelection();s.removeAllRanges();s.addRange(x);{ROOT}.dispatchEvent(new Event('input',{{bubbles:true}}))"));
    pump(Duration::from_secs(1));
    let bold = find::<gtk::ToggleButton>(&root, &|b| b.tooltip_text().as_deref() == Some("Bold (Ctrl+B)")).expect("bold");
    println!("PROBE bold active in bold text = {}, send sensitive = {}", bold.is_active(), i.w.send.is_sensitive());
    assert!(bold.is_active() && i.w.send.is_sensitive());
    i.w.aa.set_active(true);
    pump(Duration::from_millis(600));
    let mut order = vec![];
    tips(i.w.bar_slot.upcast_ref(), &mut order);
    println!("PROBE format bar order = {order:?}");
    assert_eq!(order.first().map(String::as_str), Some("Font family"));
    assert_eq!(order.last().map(String::as_str), Some("Remove formatting"));
    println!("PROBE actions row = {:?}", { let mut t = vec![]; tips(i.w.actions.upcast_ref(), &mut t); t });

    // Height grows to the cap.
    eval(&view, &format!("{ROOT}.innerHTML=Array(60).fill('<p>line</p>').join('')"));
    pump(Duration::from_secs(1));
    assert_eq!(i.w.editor_box.height_request(), super::super::composer_layout::MAX_HEIGHT);

    // Send: a double click sends once; the HTML holds the text and the folded quote.
    eval(&view, &format!("{ROOT}.innerHTML='<p>thanks, see you</p>'"));
    eval(&view, &format!("{ROOT}.insertAdjacentHTML('beforeend','<blockquote><div>On x wrote:</div><p>the original</p></blockquote>')"));
    pump(Duration::from_secs(1));
    i.w.send.emit_clicked();
    i.w.send.emit_clicked();
    pump(Duration::from_secs(1));
    println!("PROBE sends = {} payload = {:?}", sent.borrow().len(), sent.borrow().first());
    assert_eq!(sent.borrow().len(), 1);
    assert!(sent.borrow()[0].0.contains("thanks, see you") && sent.borrow()[0].0.contains("the original") && sent.borrow()[0].2 == ctx.line(Mode::Reply));

    // Ctrl+Enter, from the capture-phase key controller.
    let keys = i.w.root.observe_controllers().into_iter().flatten().filter_map(|o| o.downcast::<gtk::EventControllerKey>().ok()).next().expect("key controller");
    let stop = keys.emit_by_name::<bool>("key-pressed", &[&gtk::glib::translate::IntoGlib::into_glib(gtk::gdk::Key::Return), &0u32, &gtk::gdk::ModifierType::CONTROL_MASK]);
    pump(Duration::from_secs(1));
    println!("PROBE ctrl+enter consumed = {stop}, sends = {}", sent.borrow().len());
    assert!(stop && sent.borrow().len() == 2);

    // Attachments are listed and no longer keep Send off; they travel with the reply.
    let file = std::env::temp_dir().join("gears-probe-attachment.txt");
    std::fs::write(&file, "hello").unwrap();
    i.add_files(vec![file.clone()]);
    println!("PROBE attached: chips visible = {}, send sensitive = {}, tip = {:?}", i.w.files.is_visible(), i.w.send.is_sensitive(), i.w.send.tooltip_text());
    assert!(i.w.files.is_visible() && i.w.send.is_sensitive());
    i.add_files(vec![std::env::temp_dir().join("gears-missing.bin")]);
    assert!(i.w.files_note.is_visible());
    i.attached.borrow_mut().items.clear();
    i.rebuild_files(None);
    assert!(i.w.send.is_sensitive());
    let _ = std::fs::remove_file(file);

    // The mode icon follows the choice; Reply all swaps it.
    assert!(!i.w.card.has_css_class("resting"));
    i.mode.set(Mode::ReplyAll);
    i.refresh();
    assert_eq!(i.w.mode_btn.icon_name().as_deref(), Some("mail-reply-all-symbolic"));
    i.mode.set(Mode::Reply);
    i.refresh();

    // Layout: Send is icon-only at the right end of the actions row, Discard top right.
    assert_eq!(i.w.send.icon_name().as_deref(), Some("mail-send-symbolic"));
    assert!(i.w.send.label().is_none() && i.w.send.has_css_class("suggested-action"));
    assert_eq!(i.w.send.tooltip_text().as_deref(), Some("Send (Ctrl+Enter)"));
    assert!(i.w.send.next_sibling().is_none(), "Send ends the actions row");
    assert!(i.w.discard.parent().is_some_and(|p| p.last_child().is_some_and(|l| l == i.w.discard)), "Discard ends the top row");

    // Discard with content asks first, so nothing collapses.
    i.w.discard.emit_clicked();
    pump(Duration::from_millis(300));
    assert!(i.w.open.is_visible(), "discard must ask before clearing a draft with text");

    // Busy locks the editor; reset goes back to one line.
    reply.set_busy(true);
    assert!(!i.w.editor_box.is_sensitive() && !i.w.send.is_sensitive());
    reply.reset();
    assert!(i.w.rest.is_visible() && !i.w.open.is_visible() && i.html.borrow().is_empty());
    i.w.rest.emit_clicked();
    pump(Duration::from_secs(2));
    i.w.discard.emit_clicked();
    pump(Duration::from_millis(300));
    assert!(i.w.rest.is_visible(), "discarding an empty draft collapses without asking");
}
