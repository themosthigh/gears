// DUMMY
//! Dev-mode "live" mail: the sample source ticks now and then and a freshly
//! generated message lands at the top of the inbox, so the live path of the
//! UI (prepend, scroll, badges) can be seen without a real account.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use fake::Fake;
use fake::faker::lorem::en::Sentence;
use fake::rand::rngs::StdRng;
use fake::rand::SeedableRng;
use futures::stream::{self, BoxStream, StreamExt};

use super::sample_gen::{Generated, generate_sample_person, generate_sample_subject, seed};
use super::sample_thread::{generate_sample_thread, participants};
use super::{Message, MessageSummary, calendar};
use crate::auth::Account;

/// Time between two delivered messages.
pub(super) const LIVE_PERIOD: Duration = Duration::from_secs(20);

/// Offset keeping the thread seeds of live messages apart from the stored ones.
const LIVE_ID_BASE: usize = 1_000_000;

/// Delivered mail per account email, newest first. In memory only: a restart
/// starts the mailbox over, which is what a dev session wants.
fn delivered() -> &'static Mutex<HashMap<String, Vec<Arc<Generated>>>> {
    static LIVE: OnceLock<Mutex<HashMap<String, Vec<Arc<Generated>>>>> = OnceLock::new();
    LIVE.get_or_init(Default::default)
}

/// What arrived since start, newest first; goes in front of the stored mail.
pub(super) fn overlay(acct: &Account) -> Vec<Arc<Generated>> {
    delivered().lock().expect("live sample poisoned").get(&acct.email).cloned().unwrap_or_default()
}

/// The `n`th live message of an account: unread, in the inbox, from today.
pub(super) fn generate_sample_live_message(acct: &Account, n: usize) -> Generated {
    let mut rng = StdRng::seed_from_u64(seed(acct) ^ (n as u64 + 1).wrapping_mul(0xD1B5_4A32_D192_ED03));
    let other = generate_sample_person(&mut rng);

    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    let time = format!("{:02}:{:02}", secs % 86_400 / 3600, secs % 3600 / 60);

    let thread = generate_sample_thread(acct, LIVE_ID_BASE + n, &other, 0, &time, false);
    let last = thread.last().cloned().expect("threads are never empty");
    let summary = MessageSummary {
        id: format!("live-{n}"),
        from: last.from.clone(),
        from_addr: last.from_addr.clone(),
        subject: generate_sample_subject(&mut rng),
        day: calendar::heading(calendar::today()),
        time,
        snippet: Sentence(6..12).fake_with_rng(&mut rng),
        starred: false,
        unread: true,
        thread_count: thread.len(),
        participants: participants(&thread),
    };
    Generated { folder: "inbox", message: Message { summary, to: last.to, body: last.body, thread } }
}

/// Delivers one generated message to `acct`; returns how many arrived so far.
fn deliver(acct: &Account) -> usize {
    let mut all = delivered().lock().expect("live sample poisoned");
    let mine = all.entry(acct.email.clone()).or_default();

    let n = mine.len();
    mine.insert(0, Arc::new(generate_sample_live_message(acct, n)));
    n + 1
}

/// One tick per `period`, each after delivering a message.
pub(super) fn ticks(acct: Account, period: Duration) -> BoxStream<'static, ()> {
    let timer = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
    stream::unfold((timer, acct), |(mut timer, acct)| async move {
        timer.tick().await;
        deliver(&acct);
        Some(((), (timer, acct)))
    })
    .boxed()
}

#[cfg(test)]
#[path = "sample_live_tests.rs"]
mod tests;
