// DUMMY
//! Mail access: the data model, the `MailSource` seam and its implementations.

mod calendar;
// TODO: remove once a real IMAP-backed `MailSource` uses it.
#[allow(dead_code)]
mod imap;
mod model;
mod sample;
mod sample_gen;
mod sample_thread;
mod source;

pub use model::{BulkAction, Folder, Message, MessageSummary, Page, PageRequest, ThreadMessage};
pub use sample::SampleSource;
pub use source::{MailSource, SMART_VIEWS};
