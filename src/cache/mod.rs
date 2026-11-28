// DUMMY
//! The local SQLite cache (through the Toasty ORM): everything that comes
//! over the mail transport is written through to it and served from it first.
//!
//! WARN: this module never talks to a mail server. It sees the server only
//! through the `MailboxSync` and `MailSource` traits, and `cache_has_no_imap_access`
//! fails if it ever imports the IMAP layer. SQL that removes rows lives here
//! and nowhere else.
//!
//! Privacy: one file per account, mode 0600 in a 0700 directory. No tokens or
//! secrets are stored. Summaries and opened messages are PLAINTEXT at rest;
//! the protection is the file mode plus whatever disk encryption the user has.

mod backfill;
mod convert;
mod evict;
mod gate;
mod hub;
mod lap;
mod locks;
mod models;
mod pacing;
mod sync_init;
mod models_index;
mod paths;
mod plan;
mod prefetch;
mod repo_bodies;
mod repo_folders;
mod repo_members;
mod repo_moves;
mod repo_page;
mod repo_rows;
mod repo_search;
mod repo_snippets;
mod repo_state;
mod repo_threads;
mod threads_local;
mod schema;
mod sql;
mod source;
mod store;
mod sync;
mod snippets;
mod index;
mod background;
mod sync_steps;
mod write_moves;
mod write_through;

#[cfg(test)]
mod send_tests;
#[cfg(test)]
mod write_through_tests;
#[cfg(test)]
mod write_moves_tests;
#[cfg(test)]
mod evict_tests;
#[cfg(test)]
mod guard_tests;
#[cfg(test)]
mod hub_tests;
#[cfg(test)]
mod repo_page_tests;
#[cfg(test)]
mod repo_tests;
#[cfg(test)]
mod sync_tests;
#[cfg(test)]
mod spike_tests;
#[cfg(test)]
mod source_tests;
#[cfg(test)]
mod live_tests;
#[cfg(test)]
mod store_tests;
#[cfg(test)]
mod starve_tests;
#[cfg(test)]
mod schema_tests;
#[cfg(test)]
pub(crate) mod fake_cost;
#[cfg(test)]
pub(crate) mod fake_remote;
#[cfg(test)]
mod fake_source;
#[cfg(test)]
mod fake_sync;
#[cfg(test)]
mod backfill_tests;
#[cfg(test)]
mod bench_tests;
#[cfg(test)]
mod body_tests;
#[cfg(test)]
mod cost_tests;
#[cfg(test)]
mod index_tests;
#[cfg(test)]
mod prefetch_tests;
#[cfg(test)]
mod warm_tests;
pub(crate) mod testing;

pub use hub::CacheHub;
pub use source::CachedSource;
pub use store::Store;

/// Bumped whenever a table changes; a different value rebuilds the file.
pub const FORMAT_VERSION: u32 = 3;

/// Rows kept per mailbox: the window the sync keeps contiguous.
pub const WINDOW_TARGET: usize = 2000;
/// Hard cap per mailbox, enforced by eviction.
pub const WINDOW_CAP: usize = 5000;
/// Budget for opened message bodies, in bytes.
pub const BODY_BUDGET: u64 = 150 * 1024 * 1024;
/// A single body larger than this is not stored.
pub const BODY_MAX: usize = 2 * 1024 * 1024;

/// Unix seconds now.
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Whole milliseconds since `since`, for the timing events of the log
/// (`GEARS_LOG=gears::cache=debug`). Never put message content in those.
pub fn ms(since: std::time::Instant) -> u64 {
    since.elapsed().as_millis() as u64
}
