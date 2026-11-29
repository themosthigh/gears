//! The composer's UI: the editor and its window. Pure logic lives in
//! `crate::compose`.

// NOTE: the standalone composer window has no entry point right now (the
// "New message" menu item and the reply pop-out were removed); it is kept for
// the Compose button of M4.6.
pub(in crate::ui) mod editor;
pub(in crate::ui) mod editor_page;
mod editor_report;
pub(in crate::ui) mod editor_web;
pub(in crate::ui) mod format_bar;
pub(in crate::ui) mod format_menus;
pub(in crate::ui) mod format_parts;
pub(in crate::ui) mod format_style;
#[allow(dead_code)]
mod window;

#[allow(unused_imports)]
pub use window::{Prefill, open, open_with};

#[cfg(test)]
mod gui_probe_tests;
