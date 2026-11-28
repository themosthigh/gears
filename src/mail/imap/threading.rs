//! The headers a reply needs to thread under a message and to find its
//! recipients. Pure: reads a parsed message, touches nothing else.

use mail_parser::{AddressList, Message};

/// Threading and addressing headers of one message.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Headers {
    pub rfc_id: Option<String>,
    pub references: Vec<String>,
    pub cc: String,
    pub reply_to: String,
}

/// Plain addresses of a list, comma separated, the way `ThreadMessage::to` is.
fn joined(list: Option<AddressList<'_>>) -> String {
    let all: Vec<String> = list.map(|l| l.mailboxes().filter_map(|a| a.address().map(str::to_string)).collect()).unwrap_or_default();
    all.join(", ")
}

pub fn of(m: &Message<'_>) -> Headers {
    // NOTE: a message that cites no References still names its parent in In-Reply-To.
    let mut references: Vec<String> = m.references().map(|l| l.iter().map(str::to_string).collect()).unwrap_or_default();
    if references.is_empty() {
        references = m.in_reply_to().map(|l| l.iter().map(str::to_string).collect()).unwrap_or_default();
    }

    Headers {
        rfc_id: m.message_id().map(str::to_string),
        references,
        cc: joined(m.cc()),
        reply_to: joined(m.reply_to()).split(", ").next().unwrap_or_default().to_string(),
    }
}

#[cfg(test)]
#[path = "threading_tests.rs"]
mod tests;
