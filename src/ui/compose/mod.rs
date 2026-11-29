//! The composer's UI: the editor and its window. Pure logic lives in
//! `crate::compose`.

// NOTE: the new-message window opens from the sidebar's Compose button and
// Ctrl+N (see `pages::mailbox`); `Prefill` is what reply pop-out, forward and
// `mailto:` links will fill in later.
pub(in crate::ui) mod chips;
pub(in crate::ui) mod editor;
// NOTE: Linux edits in a WebKitGTK view; other platforms (no WebKitGTK, it
// crashes there) edit in a native `GtkTextView`. See `editor` for the seam.
#[cfg(not(target_os = "linux"))]
mod editor_native;
#[cfg(not(target_os = "linux"))]
mod editor_native_report;
// NOTE: the page is only strings, so it also builds elsewhere for the palette's
// contrast tests (`reader::palette_tests`), which check its colours.
#[cfg(any(target_os = "linux", test))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(in crate::ui) mod editor_page;
#[cfg(target_os = "linux")]
mod editor_report;
#[cfg(target_os = "linux")]
pub(in crate::ui) mod editor_web;
#[cfg(target_os = "linux")]
mod editor_webkit;
pub(in crate::ui) mod format_bar;
pub(in crate::ui) mod format_menus;
pub(in crate::ui) mod format_parts;
pub(in crate::ui) mod format_style;
mod dialog;
mod dialog_editor;
mod dialog_files;
mod dialog_parts;
mod dialog_send;
pub(in crate::ui) mod dialog_style;
mod dialog_wire;
mod window;

pub use window::{Ctx, Prefill, open_with};

#[cfg(test)]
mod gui_probe_dialog_helpers;
#[cfg(test)]
mod gui_probe_dialog_tests;
#[cfg(all(test, target_os = "linux"))]
mod gui_probe_tests;
