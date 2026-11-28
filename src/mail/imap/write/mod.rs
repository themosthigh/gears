// DUMMY
//! Everything that changes a mailbox over IMAP. This directory is the only
//! place of the IMAP layer allowed to name write commands;
//! `mail/write_isolation_tests.rs` fails if one shows up anywhere else.
//!
//! Layering: `plan` and `plan_moves` turn a `BulkAction` into steps (pure),
//! `flags` and `moves` render them as fixed command templates, `guard` checks
//! UIDVALIDITY, `run` drives a [`wire::Wire`] and reports per id, `session` is
//! the real wire over a pooled connection.
//!
//! NOTE: writes use their own pool (see `ImapSource`), never the connection
//! the readers EXAMINE on or the one a watcher IDLEs on, so a SELECT here
//! cannot disturb either.

mod flags;
mod guard;
mod moves;
mod plan;
mod plan_moves;
mod run;
mod session;
mod wire;

#[cfg(test)]
mod fake_wire;

pub use run::run;

#[cfg(test)]
#[path = "moves_tests.rs"]
mod moves_tests;
#[cfg(test)]
#[path = "plan_moves_tests.rs"]
mod plan_moves_tests;
#[cfg(test)]
#[path = "run_tests.rs"]
mod run_tests;
#[cfg(test)]
#[path = "flags_tests.rs"]
mod flags_tests;
#[cfg(test)]
#[path = "plan_tests.rs"]
mod plan_tests;
