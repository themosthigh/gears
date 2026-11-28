//! Pure composition logic: addresses, recipients, attachments, outgoing HTML
//! and the editor command set. Nothing here touches GTK, WebKit or the
//! network, so it can be wired to the composer window and to sending later.

// NOTE: nothing consumes this tree until the composer UI (M4.2+) lands, so
// unused items are expected for now.
#![allow(dead_code)]

pub mod address;
pub mod attachments;
pub mod body;
pub mod command;
pub mod css;
pub mod format;
pub mod html_out;
pub mod line;
pub mod plain;
pub mod quote;
pub mod recipients;
pub mod report;
