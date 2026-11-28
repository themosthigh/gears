// DUMMY
//! Mail access: the data model, the `MailSource` seam and its implementations.

mod calendar;
mod error;
mod ids;
mod imap;
mod model;
mod sample;
mod sample_gen;
mod sample_live;
mod sample_thread;
mod source;
mod sync;

#[cfg(test)]
mod readonly_tests;

pub use error::MailError;
pub use imap::ImapSource;
// NOTE: pure date formatting, shared so the cache never imports the IMAP layer.
pub(crate) use imap::list_parts;
pub(crate) use ids::{message_id, split_id};
pub use model::{BulkAction, Filter, Folder, MailQuery, Message, MessageSummary, Page, PageRequest, ThreadMessage};
pub use sample::SampleSource;
pub use source::{MailSource, SMART_VIEWS};
pub use sync::{Change, FlagSets, MailboxSync, Member, POLL_INTERVAL, RemoteBox, RemoteRow};
