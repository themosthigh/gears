//! The body of one open message where there is no WebKitGTK (macOS): the
//! message's text rendering as native blocks. HTML mail loses its layout and
//! remote images, but nothing is fetched and nothing needs a web engine.

use std::rc::Rc;

use relm4::gtk;

use super::body;
use super::ctx::Ctx;
use crate::mail::ThreadMessage;

// NOTE: `m.body` is already the text form of the message (HTML is converted
// by the mail layer), so HTML and text-only mail take the same path here.
pub fn build(m: &ThreadMessage, _ctx: &Rc<Ctx>) -> gtk::Box {
    let out = gtk::Box::new(gtk::Orientation::Vertical, 8);
    body::append_body(&out, &m.body);
    out
}
