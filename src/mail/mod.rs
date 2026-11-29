// DUMMY
//! Mail access: the data model, the `MailSource` seam and its implementations.

mod attach;
mod calendar;
mod compose;
mod compose_new;
pub(crate) mod compose_build;
mod compose_reply;
mod error;
mod ids;
mod imap;
mod model;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod remote_image;
mod report;
mod sample;
mod sample_gen;
mod sample_live;
mod sample_rich;
mod sample_thread;
mod smtp;
mod source;
mod sync;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod trusted_senders;

#[cfg(test)]
pub(crate) mod compose_samples_tests;
#[cfg(test)]
mod write_isolation_tests;

pub use attach::{OutFile, out_files};
pub use compose::{Outgoing, Sent, new_message_id, sent_message};
pub use compose_new::new_message;
pub use compose_reply::{ReplyKind, recipients, reply};
pub use error::MailError;
pub use imap::ImapSource;
// NOTE: pure date formatting, shared so the cache never imports the IMAP layer.
pub(crate) use imap::list_parts;
pub(crate) use ids::{message_id, split_id};
pub use remote_image::{Image as RemoteImage, fetch as fetch_remote_image};
pub use model::{Attachment, BulkAction, Filter, Folder, MailQuery, Message, MessageSummary, Page, PageRequest, ThreadMessage};
#[cfg(test)]
pub(crate) use smtp::fakes as smtp_fakes;
pub use smtp::Mailer;
pub use report::{ApplyReport, Moved, Validity};
pub use sample::SampleSource;
pub use source::{Caps, MailSource, SMART_VIEWS};
pub use sync::{Change, FlagSets, MailboxSync, Member, POLL_INTERVAL, RemoteBox, RemoteRow};
pub use trusted_senders::TrustedSenders;
