//! The message body editor where there is no WebKitGTK (macOS and the other
//! platforms): a `GtkTextView` whose tags carry the formatting. It speaks the
//! same messages as the WebKit editor (see `editor`) and reports the same
//! sanitized HTML, so nothing above it can tell the two apart.

use std::rc::Rc;

use relm4::adw;
use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::editor::{In, Init, Out};
use crate::compose::html_out::sanitize_outgoing;
use crate::compose::report::Attrs;
use crate::compose::rich_parse::parse;
use crate::ui::richtext::{self, Session};

/// Space between the text and the edge of the view.
const PAD: i32 = 12;

pub struct Editor {
    pub(super) view: gtk::TextView,
    pub(super) buf: gtk::TextBuffer,
    pub(super) hint: gtk::Label,
    pub(super) session: Rc<Session>,
    fold_quote: bool,
    pub(super) ready: bool,
    pub(super) has_text: bool,
    pub(super) has_quote: bool,
    pub(super) html: String,
    pub(super) height: i32,
    pub(super) shown: Attrs,
}

impl Editor {
    /// Replaces the content with `html` (sanitized first), caret at the start.
    fn show(&mut self, html: &str) {
        let doc = parse(&sanitize_outgoing(html));
        self.session.quietly(|| {
            richtext::load(&self.buf, &doc);
            richtext::settle(&self.buf, &self.session);
        });
        richtext::fold_quote(&self.buf, self.fold_quote);
        self.session.pending.borrow_mut().clear();
        self.buf.place_cursor(&self.buf.start_iter());
        richtext::clamp_to_text(&self.buf);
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
        let buf = gtk::TextBuffer::new(None);
        richtext::install_tags(&buf);
        richtext::set_dark(&buf, init.dark);
        let session = Rc::new(Session::default());

        let view = gtk::TextView::with_buffer(&buf);
        view.set_wrap_mode(gtk::WrapMode::WordChar);
        view.set_hexpand(true);
        view.set_vexpand(true);
        for set in [gtk::TextView::set_top_margin, gtk::TextView::set_bottom_margin, gtk::TextView::set_left_margin, gtk::TextView::set_right_margin] {
            set(&view, PAD);
        }
        richtext::install_keys(&view, session.clone());

        let hint = gtk::Label::new(Some(&init.placeholder));
        hint.add_css_class("dim-label");
        hint.set_halign(gtk::Align::Start);
        hint.set_valign(gtk::Align::Start);
        hint.set_margin_start(PAD);
        hint.set_margin_top(PAD);
        hint.set_can_target(false);

        let scroll = gtk::ScrolledWindow::new();
        scroll.set_child(Some(&view));
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&scroll));
        overlay.add_overlay(&hint);
        root.append(&overlay);

        // NOTE: the buffer's signals only queue messages; the work happens in `update`.
        let s = session.clone();
        buf.connect_insert_text(move |_, at, text| richtext::on_insert(&s, at.offset(), text));
        let (s, input) = (session.clone(), sender.input_sender().clone());
        buf.connect_changed(move |b| {
            if !s.busy.get() {
                richtext::settle(b, &s);
                input.emit(In::Edited);
            }
        });
        let (s, input) = (session.clone(), sender.input_sender().clone());
        buf.connect_cursor_position_notify(move |_| {
            // NOTE: while a typed character is still waiting for its style, the caret
            // moving is part of typing, not a reason to forget what was chosen.
            if !s.busy.get() && s.inserted.get().is_none() {
                s.pending.borrow_mut().clear();
            }
            input.emit(In::Typing);
        });
        let input = sender.input_sender().clone();
        scroll.hadjustment().connect_page_size_notify(move |_| input.emit(In::Edited));
        let input = sender.input_sender().clone();
        adw::StyleManager::default().connect_dark_notify(move |m| input.emit(In::SetDark(m.is_dark())));

        let mut model = Editor {
            view,
            buf,
            hint,
            session,
            fold_quote: init.fold_quote,
            ready: false,
            has_text: false,
            has_quote: false,
            html: String::new(),
            height: 0,
            shown: Attrs::default(),
        };
        model.show(&init.html);
        // NOTE: queued, not sent now, so the parent has connected before it hears `Ready`.
        sender.input(In::Edited);
        ComponentParts { model, widgets: () }
    }

    fn update(&mut self, msg: In, sender: ComponentSender<Self>) {
        match msg {
            In::Exec(cmd) => {
                richtext::apply(&self.buf, &self.session, &cmd);
                richtext::settle(&self.buf, &self.session);
                self.view.grab_focus();
                self.report(&sender);
            }
            In::SetHtml(html) => {
                self.show(&html);
                self.report(&sender);
            }
            In::Focus => {
                self.view.grab_focus();
            }
            In::SetDark(dark) => richtext::set_dark(&self.buf, dark),
            In::ShowQuote(show) => {
                self.fold_quote = !show;
                richtext::fold_quote(&self.buf, self.fold_quote);
                self.report(&sender);
            }
            In::InsertText(text) => {
                self.buf.place_cursor(&self.buf.start_iter());
                self.view.grab_focus();
                self.buf.insert_at_cursor(&text);
            }
            In::Typing => {
                richtext::clamp_to_text(&self.buf);
                self.publish_attrs(&sender);
            }
            In::Edited | In::Flush => {
                self.report(&sender);
                if matches!(msg, In::Flush) {
                    let _ = sender.output(Out::Flushed);
                }
            }
            // NOTE: the web editor's own messages; there is no page here to report from.
            In::Report(_) | In::Flushed => {}
        }
    }
}
