//! The composer window: a non-modal window with the editor, a bottom bar and
//! the format bar behind its "Aa" toggle.

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use super::editor::{self, Editor};
use std::rc::Rc;

use super::format_bar::FormatBar;
use super::format_menus as menus;
use super::format_parts::Run;
use super::format_style;
use crate::compose::command::Command;

pub struct ComposeWindow {
    // NOTE: held only to keep the editor's runtime alive with the window.
    #[allow(dead_code)]
    editor: Controller<Editor>,
    bar: FormatBar,
}

#[derive(Debug)]
pub enum Msg {
    Editor(editor::Out),
}

/// What a composer starts with, handed over as HTML (never plain text).
#[derive(Debug, Clone, Default)]
pub struct Prefill {
    /// Sanitized before it is shown, whoever built it.
    pub html: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub subject: String,
}

impl Prefill {
    /// One line naming the recipients and subject, empty when there are none.
    // NOTE: shown read-only until the recipient fields land (M4.4).
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if !self.to.is_empty() {
            parts.push(format!("To: {}", self.to.join(", ")));
        }
        if !self.cc.is_empty() {
            parts.push(format!("Cc: {}", self.cc.join(", ")));
        }
        if !self.subject.is_empty() {
            parts.push(format!("Subject: {}", self.subject));
        }
        parts.join("  \u{b7}  ")
    }
}

/// Opens an empty composer beside `parent`; it closes independently of it.
pub fn open(parent: &impl IsA<gtk::Window>) {
    open_with(parent, Prefill::default());
}

pub fn open_with(parent: &impl IsA<gtk::Window>, prefill: Prefill) {
    // NOTE: detached so the window and its editor live until it is closed.
    ComposeWindow::builder().launch((parent.clone().upcast(), prefill)).detach_runtime();
}

impl SimpleComponent for ComposeWindow {
    type Init = (gtk::Window, Prefill);
    type Input = Msg;
    type Output = ();
    type Root = adw::Window;
    type Widgets = ();

    fn init_root() -> adw::Window {
        adw::Window::builder().title("New message").default_width(720).default_height(560).build()
    }

    fn init((parent, prefill): (gtk::Window, Prefill), root: adw::Window, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        root.set_transient_for(Some(&parent));
        root.set_modal(false);
        format_style::install();

        let editor = Editor::builder()
            .launch(editor::Init { html: prefill.html.clone(), dark: adw::StyleManager::default().is_dark(), placeholder: "Write your message\u{2026}".into(), fold_quote: false })
            .forward(sender.input_sender(), Msg::Editor);

        let input = editor.sender().clone();
        let run = move |c: Command| input.emit(editor::In::Exec(c));
        let bar = FormatBar::new(run.clone());
        let rc: Run = Rc::new(run.clone());
        let link = menus::link_menu(&rc);
        root.add_controller(bar.shortcuts(run, &link));

        let toggle = gtk::ToggleButton::with_label("Aa");
        toggle.set_tooltip_text(Some("Formatting"));
        toggle.update_property(&[gtk::accessible::Property::Label("Show formatting bar")]);
        toggle.set_focus_on_click(false);
        toggle.bind_property("active", bar.widget(), "reveal-child").sync_create().build();

        let bottom = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.set_margin_start(6);
        row.set_margin_end(6);
        row.set_margin_top(6);
        row.set_margin_bottom(6);
        row.append(&toggle);
        row.append(&link);
        bottom.append(bar.widget());
        bottom.append(&row);

        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::new());
        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let line = prefill.summary();
        if !line.is_empty() {
            let who = gtk::Label::new(Some(&line));
            who.add_css_class("dim-label");
            who.set_xalign(0.0);
            who.set_ellipsize(gtk::pango::EllipsizeMode::End);
            who.set_margin_start(12);
            who.set_margin_end(12);
            who.set_margin_top(6);
            who.set_margin_bottom(6);
            body.append(&who);
        }
        body.append(editor.widget());
        view.set_content(Some(&body));
        view.add_bottom_bar(&bottom);
        root.set_content(Some(&view));
        root.present();

        // WARN: the window is closed without asking until drafts exist; text typed here is lost.
        ComponentParts { model: ComposeWindow { editor, bar }, widgets: () }
    }

    fn update(&mut self, msg: Msg, _sender: ComponentSender<Self>) {
        match msg {
            Msg::Editor(editor::Out::AttrsChanged(a)) => self.bar.sync(&a),
            // NOTE: consumed by Send and the height-driven inline editor later (M4.6, M4.7).
            Msg::Editor(editor::Out::HtmlChanged(h)) => tracing::debug!(bytes = h.len(), "compose body changed"),
            Msg::Editor(editor::Out::HeightChanged(h)) => tracing::trace!(height = h, "compose body height"),
            Msg::Editor(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_names_whoever_is_set() {
        let p = Prefill { to: vec!["a@x.io".into(), "b@x.io".into()], cc: vec!["c@x.io".into()], subject: "Re: hi".into(), ..Default::default() };
        assert_eq!(p.summary(), "To: a@x.io, b@x.io  \u{b7}  Cc: c@x.io  \u{b7}  Subject: Re: hi");
        assert_eq!(Prefill::default().summary(), "");
    }
}
