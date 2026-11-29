//! Needs a display: `cargo test compose::gui_probe -- --ignored --nocapture`.
//! One test on purpose; GTK may only be initialised on the main thread.

use std::cell::RefCell;
use std::net::TcpListener;
use std::rc::Rc;
use std::time::{Duration, Instant};

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;
use webkit6::prelude::*;

use std::cell::Cell;

use super::editor::{Editor, In, Init, Out};
use super::format_bar::FormatBar;
use crate::compose::command::{Align, Command};
use crate::compose::report::Attrs;

fn pump(for_: Duration) {
    let end = Instant::now() + for_;
    while Instant::now() < end {
        gtk::glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(5));
    }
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

/// Runs `js` in the page and returns its string result.
fn eval(view: &webkit6::WebView, js: &str) -> String {
    let out = Rc::new(RefCell::new(String::from("<no result>")));
    let o = out.clone();
    view.evaluate_javascript(js, None, None, gtk::gio::Cancellable::NONE, move |r| {
        *o.borrow_mut() = match r {
            Ok(v) => v.to_str().to_string(),
            Err(e) => format!("<error {e}>"),
        };
    });
    pump(Duration::from_millis(400));
    let s = out.borrow().clone();
    s
}

const ROOT: &str = "document.getElementById('gears-editor')";

#[test]
#[ignore = "needs a display"]
fn gui_probe_editor_behaviour() {
    gtk::init().expect("display");
    relm4::adw::init().expect("adw");

    let outs = Rc::new(RefCell::new(Vec::<Out>::new()));
    let sink = outs.clone();
    let ed = Editor::builder().launch(Init { html: "<p>hello world</p>".into(), dark: false, placeholder: String::new(), fold_quote: false }).connect_receiver(move |_, o| sink.borrow_mut().push(o));
    let win = gtk::Window::new();
    win.set_child(Some(ed.widget()));
    win.set_default_size(600, 400);
    win.present();
    pump(Duration::from_secs(3));
    let view = find_view(ed.widget().upcast_ref()).expect("a web view");

    let last_attrs = || outs.borrow().iter().rev().find_map(|o| if let Out::AttrsChanged(a) = o { Some(*a) } else { None }).unwrap_or_default();
    let last_html = || outs.borrow().iter().rev().find_map(|o| if let Out::HtmlChanged(h) = o { Some(h.clone()) } else { None }).unwrap_or_default();

    let first_h = outs.borrow().iter().find_map(|o| if let Out::HeightChanged(h) = o { Some(*h) } else { None });
    assert!(first_h.is_some_and(|h| h > 0));
    eval(&view, &format!("{ROOT}.innerHTML=Array(40).fill('<p>line</p>').join('')"));
    let tall = outs.borrow().iter().rev().find_map(|o| if let Out::HeightChanged(h) = o { Some(*h) } else { None }).unwrap();
    println!("PROBE height after 40 paragraphs = {tall}");
    assert!(tall > 400);

    // Commands: select everything, then run each and print what WebKit made of it.
    eval(&view, &format!("{ROOT}.innerHTML='<p>hello world</p>';document.execCommand('selectAll')"));
    for cmd in [
        Command::Bold, Command::Italic, Command::Underline, Command::Strike,
        Command::BackColor("#ffee66".into()), Command::ForeColor("#c01c28".into()),
        Command::FontSize(5), Command::FontName("serif".into()),
    ] {
        ed.emit(In::Exec(cmd.clone()));
        pump(Duration::from_millis(500));
        println!("PROBE {cmd:?} -> raw {}", eval(&view, &format!("{ROOT}.innerHTML")));
    }
    println!("PROBE sanitized after inline commands = {}", last_html());
    let a = last_attrs();
    assert!(a.bold && a.italic && a.underline && a.strike, "typing attributes did not sync: {a:?}");

    for (name, cmd, want) in [
        ("ordered", Command::OrderedList, (|a: Attrs| a.ordered) as fn(Attrs) -> bool),
        ("center", Command::Align(Align::Center), |a| a.align == Some(Align::Center)),
        ("quote", Command::Quote, |a| a.quote),
    ] {
        ed.emit(In::Exec(cmd));
        pump(Duration::from_millis(600));
        println!("PROBE {name} -> raw {} | attrs {:?}", eval(&view, &format!("{ROOT}.innerHTML")), last_attrs());
        assert!(want(last_attrs()), "{name} state not reported");
    }
    ed.emit(In::Exec(Command::Unquote));
    pump(Duration::from_millis(600));
    println!("PROBE unquote -> raw {} | attrs {:?}", eval(&view, &format!("{ROOT}.innerHTML")), last_attrs());

    // Quote round trips on a plain block, comparing ways to take a quote off.
    let reset = format!("{ROOT}.innerHTML='<div>hello</div><div>second</div>';var r=document.createRange();r.setStart({ROOT}.firstChild.firstChild,2);r.collapse(true);var s=getSelection();s.removeAllRanges();s.addRange(r)");
    for (label, off) in [("formatBlock div", ("formatBlock", Some("div"))), ("formatBlock p", ("formatBlock", Some("p"))), ("outdent", ("outdent", None))] {
        eval(&view, &reset);
        view.execute_editing_command_with_argument("formatBlock", "blockquote");
        pump(Duration::from_millis(300));
        println!("PROBE quote on div -> {}", eval(&view, &format!("{ROOT}.innerHTML")));
        match off.1 {
            Some(a) => view.execute_editing_command_with_argument(off.0, a),
            None => view.execute_editing_command(off.0),
        }
        pump(Duration::from_millis(300));
        println!("PROBE take off with {label} -> {}", eval(&view, &format!("{ROOT}.innerHTML")));
    }

    // Paste sanitising: a hostile clipboard, dispatched as a real paste event.
    eval(&view, &format!("{ROOT}.innerHTML='<p>x</p>';document.execCommand('selectAll')"));
    eval(&view, "(function(){var d=new DataTransfer();d.setData('text/html','<p onclick=\"x()\" style=\"color:red\">ok</p><img src=\"http://127.0.0.1:9/a.png\"><script>1</script><a href=\"javascript:1\">j</a>');document.dispatchEvent(new ClipboardEvent('paste',{clipboardData:d,bubbles:true,cancelable:true}));})()");
    pump(Duration::from_secs(1));
    let pasted = eval(&view, &format!("{ROOT}.innerHTML"));
    println!("PROBE pasted raw = {pasted}");
    assert!(!pasted.contains("<img") && !pasted.contains("<script") && !pasted.contains("onclick") && !pasted.contains("javascript:"));

    // File drops are cancelled; a text drag is left alone.
    let drop = |types: &str| eval(&view, &format!("(function(){{var d=new DataTransfer();{types}var e=new DragEvent('drop',{{dataTransfer:d,bubbles:true,cancelable:true}});document.dispatchEvent(e);return String(e.defaultPrevented)}})()"));
    let (file, text) = (drop("d.items.add(new File(['x'],'a.txt'));"), drop("d.setData('text/plain','x');"));
    println!("PROBE drop prevented: file = {file}, text = {text}");

    // Nothing leaves: a remote image and a navigation must not reach a local server.
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let port = server.local_addr().unwrap().port();
    eval(&view, &format!("{ROOT}.innerHTML='<img src=\"http://127.0.0.1:{port}/i.png\">';"));
    eval(&view, &format!("window.location='http://127.0.0.1:{port}/nav'"));
    pump(Duration::from_secs(2));
    println!("PROBE connections = {} uri = {:?}", server.accept().is_ok(), view.uri());
    assert!(server.accept().is_err(), "the editor reached the network");

    // Dark mode.
    ed.emit(In::SetDark(true));
    pump(Duration::from_millis(500));
    let bg = eval(&view, "getComputedStyle(document.body).backgroundColor");
    println!("PROBE dark background = {bg}");
    assert_eq!(bg, "rgb(27, 27, 27)");
    ed.emit(In::SetDark(false));
    pump(Duration::from_millis(500));
    assert_eq!(eval(&view, "getComputedStyle(document.body).backgroundColor"), "rgb(255, 255, 255)");

    // Format bar: syncing never runs commands, clicking does, every control is described.
    let ran = Rc::new(Cell::new(0));
    let r = ran.clone();
    let bar = FormatBar::new(move |_| r.set(r.get() + 1));
    bar.sync(&Attrs { bold: true, ordered: true, quote: true, ..Attrs::default() });
    bar.sync(&Attrs::default());
    assert_eq!(ran.get(), 0, "syncing ran a command");

    let mut controls = Vec::new();
    collect(bar.widget().upcast_ref(), &mut controls);
    for c in &controls {
        assert!(c.tooltip_text().is_some_and(|t| !t.is_empty()), "a control has no tooltip: {c:?}");
    }
    let bold = controls.iter().find(|c| c.tooltip_text().as_deref() == Some("Bold (Ctrl+B)")).and_then(|c| c.downcast_ref::<gtk::ToggleButton>()).cloned().expect("bold");
    bold.set_active(true);
    assert_eq!(ran.get(), 1, "a click did not run its command");

    // The real window builds and shows without complaint.
    super::window::open_with(&win, super::gui_probe_dialog_helpers::probe_ctx(), Default::default());
    pump(Duration::from_secs(2));
    let shown = gtk::Window::list_toplevels().iter().filter(|w| w.is_visible()).count();
    assert!(shown >= 2);
}

/// Every interactive control under `w`.
fn collect(w: &gtk::Widget, out: &mut Vec<gtk::Widget>) {
    let interactive = w.is::<gtk::Button>() || w.is::<gtk::MenuButton>() || w.is::<gtk::DropDown>() || w.is::<gtk::ColorDialogButton>();
    // NOTE: a MenuButton and a DropDown contain buttons of their own; only the outer control is counted.
    if interactive {
        out.push(w.clone());
        return;
    }
    let mut c = w.first_child();
    while let Some(child) = c {
        collect(&child, out);
        c = child.next_sibling();
    }
}
