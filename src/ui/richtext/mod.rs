//! Rich text in a plain `GtkTextView`, for platforms without WebKitGTK. The
//! buffer's tags carry the formatting (see `tags`), and a `Doc` from
//! `crate::compose::rich` is what moves in and out, so the HTML side stays
//! free of GTK and this side stays free of markup.

mod format;
mod keys;
mod load;
mod para;
mod session;
mod tags;
mod typing;

pub use format::apply;
pub use keys::install as install_keys;
pub use load::{dump, load};
pub use session::Session;
pub use tags::{install as install_tags, set_dark};
pub use typing::{attrs, clamp_to_text, on_insert};
use typing::style_inserted;

use relm4::gtk;

/// Folds (hides) or shows the quoted original at the end of the message.
/// The text stays in the buffer either way, so it is still sent.
pub fn fold_quote(buf: &gtk::TextBuffer, folded: bool) {
    use relm4::gtk::prelude::*;

    let Some(hidden) = buf.tag_table().lookup(tags::HIDDEN) else { return };
    let (start, end) = buf.bounds();
    buf.remove_tag(&hidden, &start, &end);

    if let (true, Some(first)) = (folded, dump(buf).trailing_quote_start())
        && let Some(at) = buf.iter_at_line(first as i32)
    {
        buf.apply_tag(&hidden, &at, &end);
    }
}

/// Restores the invariants after an edit: markers match the lists, and
/// freshly typed text carries the caret's style. Idempotent.
pub fn settle(buf: &gtk::TextBuffer, session: &Session) {
    session.quietly(|| {
        style_inserted(buf, session);
        para::normalize(buf);
    });
}

#[cfg(test)]
mod tests;
