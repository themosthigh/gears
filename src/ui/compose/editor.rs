//! The message body editor: an editable web view driven only by WebKit's
//! editing commands. Everything it reports is sanitized first, so a parent
//! never sees markup the outgoing allow-list would not let through.

use relm4::adw;
use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;
use webkit6::prelude::*;
use webkit6::{EditorTypingAttributes, WebView};

use super::editor_page::{self, CARET_TO_START, HIDE_QUOTE, SET_DARK, SET_LIGHT, SHOW_QUOTE, SNAPSHOT, WORLD};
use super::editor_web;
use crate::compose::command::Command;
use crate::compose::html_out::sanitize_outgoing;
use crate::compose::report::Attrs;

pub struct Init {
    /// Starting body; sanitized before it is shown.
    pub html: String,
    pub dark: bool,
    /// Shown while nothing is written.
    pub placeholder: String,
    /// Start with the trailing quoted original hidden (it is still sent).
    pub fold_quote: bool,
}

#[derive(Debug)]
pub enum In {
    Exec(Command),
    // NOTE: the two below are for the window's later milestones (reply prefill, focus on open).
    #[allow(dead_code)]
    SetHtml(String),
    #[allow(dead_code)]
    Focus,
    SetDark(bool),
    /// Shows or hides the trailing quoted original inside the page.
    ShowQuote(bool),
    /// Types text at the caret (what was typed before the editor existed).
    InsertText(String),
    // NOTE: the two below are fed by the view's own signals, not by parents.
    Report(String),
    Typing,
    /// Reads the page's state right now (no debounce) and answers `Out::Flushed`.
    Flush,
    Flushed,
}

#[derive(Debug)]
pub enum Out {
    /// Sanitized HTML, sent only when it changed.
    HtmlChanged(String),
    AttrsChanged(Attrs),
    HeightChanged(i32),
    /// Whether anything was written outside the quoted original.
    TextChanged(bool),
    /// Whether the quoted original is still there (it can be deleted).
    QuoteChanged(bool),
    /// The first report arrived: the page is loaded and takes input.
    Ready,
    /// The state is current; see `In::Flush`.
    Flushed,
}

pub struct Editor {
    pub(super) view: WebView,
    pub(super) dark: bool,
    pub(super) placeholder: String,
    pub(super) fold_quote: bool,
    pub(super) ready: bool,
    pub(super) has_text: bool,
    pub(super) has_quote: bool,
    pub(super) html: String,
    pub(super) height: i32,
    /// Block-level part of the last report; merged with live typing attributes.
    pub(super) block: Attrs,
    pub(super) shown: Attrs,
}

impl Editor {
    /// Character attributes straight from WebKit, block ones from the page.
    fn attrs(&self) -> Attrs {
        let typing = self.view.editor_state().map(|s| s.typing_attributes()).unwrap_or(0);
        let has = |f: EditorTypingAttributes| typing & f.bits() != 0;
        Attrs {
            bold: has(EditorTypingAttributes::BOLD),
            italic: has(EditorTypingAttributes::ITALIC),
            underline: has(EditorTypingAttributes::UNDERLINE),
            strike: has(EditorTypingAttributes::STRIKETHROUGH),
            ..self.block
        }
    }

    fn show(&mut self, html: &str) {
        self.ready = false;
        self.html = sanitize_outgoing(html);
        self.view.load_html(&editor_page::document(&self.html, self.dark, &self.placeholder, self.fold_quote), None);
    }

    pub(super) fn publish_attrs(&mut self, sender: &ComponentSender<Self>) {
        let now = self.attrs();
        if now != self.shown {
            self.shown = now;
            let _ = sender.output(Out::AttrsChanged(now));
        }
    }
}

impl SimpleComponent for Editor {
    type Init = Init;
    type Input = In;
    type Output = Out;
    type Root = gtk::Box;
    type Widgets = ();

    fn init_root() -> Self::Root {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.set_hexpand(true);
        root.set_vexpand(true);
        root
    }

    fn init(init: Init, root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let reports = sender.input_sender().clone();
        let view = editor_web::new_view(move |text| reports.emit(In::Report(text)));
        view.set_hexpand(true);
        view.set_vexpand(true);
        root.append(&view);

        if let Some(state) = view.editor_state() {
            let typing = sender.input_sender().clone();
            state.connect_typing_attributes_notify(move |_| typing.emit(In::Typing));
        }
        let style = sender.input_sender().clone();
        adw::StyleManager::default().connect_dark_notify(move |m| style.emit(In::SetDark(m.is_dark())));

        let mut model = Editor { view, dark: init.dark, placeholder: init.placeholder, fold_quote: init.fold_quote, ready: false, has_text: false, has_quote: false, html: String::new(), height: 0, block: Attrs::default(), shown: Attrs::default() };
        model.show(&init.html);
        ComponentParts { model, widgets: () }
    }

    fn update(&mut self, msg: In, sender: ComponentSender<Self>) {
        match msg {
            In::Exec(cmd) => {
                // NOTE: an invalid argument yields an empty name; skipped on purpose.
                let (name, arg) = cmd.exec();
                if name.is_empty() {
                    return;
                }
                match arg {
                    Some(a) => self.view.execute_editing_command_with_argument(name, &a),
                    None => self.view.execute_editing_command(name),
                }
                self.view.grab_focus();
            }
            In::SetHtml(html) => self.show(&html),
            In::Focus => {
                self.view.grab_focus();
            }
            In::SetDark(dark) => {
                self.dark = dark;
                let js = if dark { SET_DARK } else { SET_LIGHT };
                self.view.evaluate_javascript(js, None, None, gtk::gio::Cancellable::NONE, |_| {});
            }
            In::ShowQuote(show) => {
                self.fold_quote = !show;
                let js = if show { SHOW_QUOTE } else { HIDE_QUOTE };
                self.view.evaluate_javascript(js, None, None, gtk::gio::Cancellable::NONE, |_| {});
            }
            In::InsertText(text) => {
                // NOTE: a fresh page has no caret yet; put one at the start, then type.
                let view = self.view.clone();
                view.grab_focus();
                self.view.evaluate_javascript(CARET_TO_START, None, None, gtk::gio::Cancellable::NONE, move |_| {
                    view.execute_editing_command_with_argument("insertText", &text);
                });
            }
            In::Report(text) => self.on_report(&text, &sender),
            In::Typing => self.publish_attrs(&sender),
            In::Flush => {
                // NOTE: the snapshot goes through the same parse and sanitize path as a report.
                let input = sender.input_sender().clone();
                let js = format!("window.{SNAPSHOT}&&window.{SNAPSHOT}()");
                self.view.evaluate_javascript(&js, Some(WORLD), None, gtk::gio::Cancellable::NONE, move |res| {
                    if let Ok(v) = res.map(|v| v.to_str().to_string()) {
                        input.emit(In::Report(v));
                    }
                    input.emit(In::Flushed);
                });
            }
            In::Flushed => {
                let _ = sender.output(Out::Flushed);
            }
        }
    }
}
