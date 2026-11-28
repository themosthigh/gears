//! The composer's UI: the editor and its window. Pure logic lives in
//! `crate::compose`.

// NOTE: reached only through the temporary "New message" menu entry until
// the composer window lands (M4.6).
pub(in crate::ui) mod editor;
pub(in crate::ui) mod editor_page;
mod editor_report;
pub(in crate::ui) mod editor_web;
pub(in crate::ui) mod format_bar;
pub(in crate::ui) mod format_menus;
pub(in crate::ui) mod format_parts;
pub(in crate::ui) mod format_style;
mod window;

pub use window::{Prefill, open, open_with};

#[cfg(test)]
mod gui_probe_tests;
