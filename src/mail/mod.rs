// DUMMY
//! Mail access: the data model, the `MailSource` seam and its implementations.

mod calendar;
mod error;
mod imap;
mod model;
mod sample;
mod sample_gen;
mod sample_thread;
mod source;

#[cfg(test)]
mod readonly_tests;

pub use error::MailError;
pub use imap::ImapSource;
pub use model::{BulkAction, Filter, Folder, MailQuery, Message, MessageSummary, Page, PageRequest, ThreadMessage};
pub use sample::SampleSource;
pub use source::{MailSource, SMART_VIEWS};
