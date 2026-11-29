//! Entry points of the new-message window.

use std::path::PathBuf;

use relm4::gtk;
use relm4::gtk::prelude::*;

pub use super::dialog::Ctx;

/// What a composer starts with. HTML is handed over as markup (never plain
/// text) and sanitized before it is shown, whoever built it.
// NOTE: the reply pop-out, forward and `mailto:` links fill this in; every
// field is optional, so callers set only what they know.
#[derive(Debug, Clone, Default)]
pub struct Prefill {
    pub html: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    /// Files attached on open; refusals show as a note in the window.
    pub attachments: Vec<PathBuf>,
}

/// Opens a composer beside `parent` starting from `prefill`; it closes
/// independently of its parent. `Prefill::default()` is an empty message.
pub fn open_with(parent: &impl IsA<gtk::Window>, ctx: Ctx, prefill: Prefill) {
    super::dialog::open(parent.upcast_ref(), ctx, prefill);
}
