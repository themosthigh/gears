//! The composer's UI: the editor and its window. Pure logic lives in
//! `crate::compose`.

// NOTE: the new-message window opens from the sidebar's Compose button and
// Ctrl+N (see `pages::mailbox`); `Prefill` is what reply pop-out, forward and
// `mailto:` links will fill in later.
pub(in crate::ui) mod chips;
pub(in crate::ui) mod editor;
pub(in crate::ui) mod editor_page;
mod editor_report;
pub(in crate::ui) mod editor_web;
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
#[cfg(test)]
mod gui_probe_tests;
