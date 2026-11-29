//! Pure composition logic: addresses, recipients, attachments, outgoing HTML
//! and the editor command set. Nothing here touches GTK, WebKit or the
//! network, so it is shared by the reply card and the new-message window.

// NOTE: what is still unused here waits for later features, not for the
// composer: `body` and `quote::{reply_block, forward_block}` (forward and the
// reply pop-out), `command::{Undo, Redo, Justify}`, `Address::display` and
// the chip moves of `recipients`. Drop this once those land.
#![allow(dead_code)]

pub mod address;
pub mod attachments;
pub mod body;
pub mod command;
pub mod css;
pub mod format;
pub mod check;
pub mod html_out;
pub mod line;
pub mod mime;
pub mod plain;
pub mod quote;
pub mod recipients;
pub mod retry;
pub mod report;
pub mod rich;
pub mod rich_css;
pub mod rich_html;
pub mod rich_parse;
pub mod rich_tokens;
