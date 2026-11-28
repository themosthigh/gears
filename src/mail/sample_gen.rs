// DUMMY
//! Sample mail generated at runtime with the `fake` crate.
//!
//! NOTE: nothing here is hardcoded content; every name, address, subject and
//! body comes from faker inside the `generate_sample_*` loops. The RNG is
//! seeded from the account email, so an account always sees the same mail
//! while two accounts differ.

use fake::Fake;
use fake::faker::internet::en::SafeEmail;
use fake::faker::lorem::en::{Paragraph, Sentence};
use fake::faker::name::en::{FirstName, LastName};
use fake::rand::rngs::StdRng;
use fake::rand::{RngExt, SeedableRng};

use super::calendar;
use super::sample_thread::{generate_sample_thread, participants};
use super::{Message, MessageSummary};
use crate::auth::Account;

/// How many messages each real folder gets. Deep enough to need several
/// pages of 30. Inbox is the busiest.
pub const FOLDER_SIZES: [(&str, usize); 6] =
    [("inbox", 320), ("sent", 120), ("drafts", 8), ("archive", 260), ("spam", 60), ("trash", 40)];

/// A generated message and the folder it lives in.
#[derive(Clone)]
pub struct Generated {
    pub folder: &'static str,
    pub message: Message,
}

/// Stable seed for an account (FNV-1a over the email).
pub(super) fn seed(acct: &Account) -> u64 {
    acct.email.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3))
}

/// One sentence without the trailing period, for subjects.
pub(super) fn generate_sample_subject(rng: &mut StdRng) -> String {
    let s: String = Sentence(2..5).fake_with_rng(rng);
    s.trim_end_matches('.').to_string()
}

/// A person: display name and address (half of them work at `acme.corp`).
pub(super) fn generate_sample_person(rng: &mut StdRng) -> (String, String) {
    let first: String = FirstName().fake_with_rng(rng);
    let last: String = LastName().fake_with_rng(rng);

    let addr = if rng.random_bool(0.5) {
        format!("{}.{}@acme.corp", first.to_lowercase(), last.to_lowercase().replace('\'', ""))
    } else {
        SafeEmail().fake_with_rng(rng)
    };
    (format!("{first} {last}"), addr)
}

/// Plain-text body: paragraphs, sometimes followed by a quoted reply.
pub(super) fn generate_sample_body(rng: &mut StdRng) -> String {
    let mut parts = Vec::new();
    for _ in 0..rng.random_range(1..4) {
        parts.push(Paragraph(1..3).fake_with_rng::<String, _>(rng));
    }
    if rng.random_bool(0.4) {
        let quote: String = Sentence(5..10).fake_with_rng(rng);
        parts.push(format!("> {quote}"));
    }
    parts.join("\n\n")
}

/// Generates every message of an account, newest first within each folder.
pub fn generate_sample_messages(acct: &Account) -> Vec<Generated> {
    let mut rng = StdRng::seed_from_u64(seed(acct));
    let today = calendar::today();
    let mut out = Vec::new();

    for (folder, count) in FOLDER_SIZES {
        // Walks backwards in time, so the list is already newest first.
        let mut age = 0i64;
        for _ in 0..count {
            age += rng.random_range(0..3);
            let mine = matches!(folder, "sent" | "drafts");
            let other = generate_sample_person(&mut rng);
            let time = format!("{:02}:{:02}", rng.random_range(0..24), rng.random_range(0..60));

            let id = out.len();
            let thread = generate_sample_thread(acct, id, &other, age, &time, mine);
            let last = thread.last().cloned().expect("threads are never empty");

            let summary = MessageSummary {
                id: id.to_string(),
                from: last.from.clone(),
                from_addr: last.from_addr.clone(),
                subject: generate_sample_subject(&mut rng),
                day: calendar::heading(today - age),
                time,
                snippet: Sentence(6..12).fake_with_rng(&mut rng),
                starred: rng.random_bool(0.15),
                // Only mail from others can be unread.
                unread: matches!(folder, "inbox" | "spam") && rng.random_bool(0.4),
                thread_count: thread.len(),
                participants: participants(&thread),
            };
            let message = Message { summary, to: last.to, body: last.body, thread };
            out.push(Generated { folder, message });
        }
    }
    out
}
