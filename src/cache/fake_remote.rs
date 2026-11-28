// DUMMY
//! An in-memory server for the sync tests. It mimics the parts of IMAP the
//! cache depends on, including its quirks (`UID n:*` always answers).

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::fake_cost::{Cost, Latency};
use super::testing::remote_row;
use crate::auth::Account;
use crate::mail::{MailError, RemoteRow};

pub const INBOX: &str = "INBOX";
pub const ALL: &str = "[Gmail]/All Mail";

#[derive(Default)]
pub struct FakeBox {
    pub validity: u32,
    pub next: u32,
    pub rows: BTreeMap<u32, RemoteRow>,
}

#[derive(Default)]
pub struct Counters {
    pub examine: usize,
    pub fetch_rows: usize,
    pub uids_since: usize,
    pub flag_sets: usize,
    pub fetch_snippets: usize,
    pub members: usize,
    /// Summaries handed over by `fetch_rows`.
    pub rows_sent: usize,
    pub all_uids: usize,
    /// Whole messages fetched through `MailboxSync::fetch_message` (the prefetch).
    pub fetch_message: usize,
    /// Messages read through `MailSource::message` (the reader).
    pub read_message: usize,
    /// Pages answered through `MailSource::messages`.
    pub messages: usize,
}

#[derive(Default)]
pub(super) struct Inner {
    pub(super) boxes: HashMap<String, FakeBox>,
    pub(super) counters: Counters,
    pub(super) cost: Cost,
    pub(super) latency: Latency,
    pub(super) offline: bool,
    /// Fetches that still succeed before every one fails with a network error.
    pub(super) fetches_left: Option<usize>,
    /// Same for whole messages.
    pub(super) messages_left: Option<usize>,
    /// Calls in order, to tell what came first ("rows" or "remote").
    pub(super) log: Vec<&'static str>,
    /// Operations that never answer (a dead connection that stays silent).
    pub(super) hung: Vec<&'static str>,
    /// Flag changes through `MailSource::apply` work (off: read-only, as before).
    pub(super) writable: bool,
}

impl Inner {
    /// Rows of a mailbox, oldest first.
    pub(super) fn boxes_rows(&self, mailbox: &str) -> Vec<RemoteRow> {
        self.boxes.get(mailbox).map(|b| b.rows.values().cloned().collect()).unwrap_or_default()
    }
}

pub struct FakeRemote {
    inner: Mutex<Inner>,
    /// Added to `examine`, so concurrent syncs overlap.
    pub delay: Duration,
    /// Signalled by every change, for `wait_for_change` (permit semantics, so a
    /// change made before anyone waits is not lost).
    pub(super) notify: tokio::sync::Notify,
}

pub fn account() -> Account {
    Account { email: "faker@example.com".into(), name: None }
}

impl FakeRemote {
    pub fn new() -> Arc<Self> {
        let mut inner = Inner::default();
        for name in [INBOX, ALL] {
            inner.boxes.insert(name.into(), FakeBox { validity: 1, next: 1, rows: BTreeMap::new() });
        }
        Arc::new(Self { inner: Mutex::new(inner), delay: Duration::ZERO, notify: Default::default() })
    }

    pub fn with_delay(delay: Duration) -> Arc<Self> {
        let f = Self::new();
        Arc::new(Self { inner: Mutex::new(std::mem::take(&mut *f.inner.lock().unwrap())), delay, notify: Default::default() })
    }

    pub(super) fn with<T>(&self, f: impl FnOnce(&mut Inner) -> T) -> T {
        f(&mut self.inner.lock().expect("fake server poisoned"))
    }

    /// Makes the named operations (`"examine"`, `"fetch_rows"`, ...) never return.
    pub fn hang(&self, ops: &[&'static str]) {
        self.with(|i| i.hung = ops.to_vec());
    }

    /// Entry of every `MailboxSync` call: silent forever when hung, else online.
    pub(super) async fn reach(&self, op: &'static str) -> Result<(), MailError> {
        if self.with(|i| i.hung.contains(&op)) {
            std::future::pending::<()>().await;
        }
        self.online()
    }

    pub(super) fn online(&self) -> Result<(), MailError> {
        if self.with(|i| i.offline) { Err(MailError::Network("offline".into())) } else { Ok(()) }
    }

    /// Delivers `n` unread messages; returns their UIDs.
    pub fn add(&self, mailbox: &str, n: usize) -> Vec<u32> {
        let added = self.with(|i| {
            let b = i.boxes.entry(mailbox.into()).or_insert_with(|| FakeBox { validity: 1, next: 1, ..Default::default() });
            (0..n)
                .map(|_| {
                    let uid = b.next;
                    b.next += 1;
                    b.rows.insert(uid, remote_row(uid, true, false));
                    uid
                })
                .collect()
        });
        self.notify.notify_one();
        added
    }

    pub fn expunge(&self, mailbox: &str, uids: &[u32]) {
        self.with(|i| uids.iter().for_each(|u| drop(i.boxes.get_mut(mailbox).and_then(|b| b.rows.remove(u)))));
        self.notify.notify_one();
    }

    pub fn set_flags(&self, mailbox: &str, uid: u32, unread: bool, starred: bool) {
        self.with(|i| {
            if let Some(r) = i.boxes.get_mut(mailbox).and_then(|b| b.rows.get_mut(&uid)) {
                (r.unread, r.starred) = (unread, starred);
            }
        });
        self.notify.notify_one();
    }

    /// The server renumbers: a new UIDVALIDITY and `keep` fresh messages from UID 1.
    pub fn bump_validity(&self, mailbox: &str, keep: usize) {
        self.with(|i| {
            let b = i.boxes.get_mut(mailbox).expect("known mailbox");
            *b = FakeBox { validity: b.validity + 1, next: 1, rows: BTreeMap::new() };
        });
        self.add(mailbox, keep);
    }

    pub fn uids(&self, mailbox: &str) -> Vec<u32> {
        self.with(|i| i.boxes.get(mailbox).map(|b| b.rows.keys().rev().copied().collect()).unwrap_or_default())
    }

    pub fn set_offline(&self, offline: bool) {
        self.with(|i| i.offline = offline);
    }

    /// The next `n` fetches work, the ones after fail (a dropped connection).
    pub fn fail_fetches_after(&self, n: Option<usize>) {
        self.with(|i| i.fetches_left = n);
    }

    /// The next `n` whole-message fetches work, the ones after fail.
    pub fn fail_messages_after(&self, n: Option<usize>) {
        self.with(|i| i.messages_left = n);
    }

    /// The order the server was asked in, by operation name.
    pub fn calls(&self) -> Vec<&'static str> {
        self.with(|i| i.log.clone())
    }

    pub fn count<T>(&self, f: impl FnOnce(&Counters) -> T) -> T {
        self.with(|i| f(&i.counters))
    }

    pub fn row(&self, mailbox: &str, uid: u32) -> Option<RemoteRow> {
        self.with(|i| i.boxes.get(mailbox).and_then(|b| b.rows.get(&uid).cloned()))
    }
}
