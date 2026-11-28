// DUMMY
//! Everything that changes a mailbox over IMAP. This directory is the only
//! place of the IMAP layer allowed to name write commands;
//! `mail/write_isolation_tests.rs` fails if one shows up anywhere else.
//!
//! Layering: `plan` turns a `BulkAction` into steps (pure), `flags` renders the
//! steps as fixed command templates and runs them through a [`flags::Wire`],
//! `session` is the real wire over a pooled connection.
//!
//! NOTE: writes use their own pool (see `ImapSource`), never the connection
//! the readers EXAMINE on or the one a watcher IDLEs on, so a SELECT here
//! cannot disturb either.

mod flags;
mod plan;
mod session;

pub use flags::run_flags;
pub use plan::plan;

#[cfg(test)]
#[path = "flags_tests.rs"]
mod flags_tests;
#[cfg(test)]
#[path = "plan_tests.rs"]
mod plan_tests;
