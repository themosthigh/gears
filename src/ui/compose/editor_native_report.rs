//! What the native editor tells its parent: the sanitized HTML, whether
//! anything was written, the height and the formatting at the caret; each
//! only when it changed.

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::editor::Out;
use super::editor_native::Editor;
use crate::compose::html_out::sanitize_outgoing;
use crate::compose::rich_html::to_html;
use crate::ui::richtext;

impl Editor {
    /// The height the whole text needs at the current width.
    pub(super) fn content_height(&self) -> i32 {
        let width = if self.view.width() > 0 { self.view.width() } else { -1 };
        self.view.measure(gtk::Orientation::Vertical, width).1
    }

    pub(super) fn publish_attrs(&mut self, sender: &ComponentSender<Self>) {
        let now = richtext::attrs(&self.buf, &self.session);
        if now != self.shown {
            self.shown = now;
            let _ = sender.output(Out::AttrsChanged(now));
        }
    }

    /// Tells the parent whatever changed since the last report.
    pub(super) fn report(&mut self, sender: &ComponentSender<Self>) {
        let doc = richtext::dump(&self.buf);

        if !self.ready {
            self.ready = true;
            let _ = sender.output(Out::Ready);
        }
        if doc.has_own_text() != self.has_text {
            self.has_text = doc.has_own_text();
            let _ = sender.output(Out::TextChanged(self.has_text));
        }
        let quoted = doc.trailing_quote_start().is_some();
        if quoted != self.has_quote {
            self.has_quote = quoted;
            let _ = sender.output(Out::QuoteChanged(quoted));
        }
        self.hint.set_visible(!self.has_text);

        let clean = sanitize_outgoing(&to_html(&doc));
        if clean != self.html {
            self.html = clean.clone();
            let _ = sender.output(Out::HtmlChanged(clean));
        }
        let height = self.content_height();
        if height != self.height {
            self.height = height;
            let _ = sender.output(Out::HeightChanged(height));
        }
        self.publish_attrs(sender);
    }
}
