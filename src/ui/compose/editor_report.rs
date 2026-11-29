//! What the editor does with a report from its page: parse, sanitize and tell
//! the parent only what changed.

use relm4::prelude::*;

use super::editor::Out;
use super::editor_webkit::Editor;
use crate::compose::html_out::sanitize_outgoing;
use crate::compose::report::Report;

impl Editor {
    pub(super) fn on_report(&mut self, text: &str, sender: &ComponentSender<Self>) {
        let Some(report) = Report::parse(text) else { return };

        if !self.ready {
            self.ready = true;
            let _ = sender.output(Out::Ready);
        }
        if report.has_text() != self.has_text {
            self.has_text = report.has_text();
            let _ = sender.output(Out::TextChanged(self.has_text));
        }
        if report.has_quote() != self.has_quote {
            self.has_quote = report.has_quote();
            let _ = sender.output(Out::QuoteChanged(self.has_quote));
        }

        let clean = sanitize_outgoing(&report.html);
        if clean != self.html {
            self.html = clean.clone();
            let _ = sender.output(Out::HtmlChanged(clean));
        }
        if report.height() != self.height {
            self.height = report.height();
            let _ = sender.output(Out::HeightChanged(self.height));
        }
        self.block = report.block_attrs();
        self.publish_attrs(sender);
    }
}
