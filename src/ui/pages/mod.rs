// DUMMY
//! Full-window pages: the sign-in flow and the three-pane mailbox.

pub mod mailbox;
pub mod sign_in;
mod breakpoints;
mod cache_notice;
mod mailbox_compose;
mod mailbox_switch;
mod pane_fit;
pub mod pane_widths;
#[cfg(test)]
mod pane_widths_tests;
#[cfg(test)]
mod gui_probe_widths_tests;
