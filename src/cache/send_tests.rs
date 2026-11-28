//! A sent message reaches the cache after the server took it, and only then.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;

use super::fake_remote::{FakeRemote, INBOX, account};
use super::{CacheHub, CachedSource};
use crate::auth::Account;
use crate::mail::compose_samples_tests::{generate_sample_outgoing, generate_sample_rng};
use crate::mail::{
    BulkAction, Caps, Folder, MailError, MailQuery, MailSource, Message, MessageSummary, Outgoing, Page, PageRequest, ThreadMessage, sent_message,
};

/// The fake server plus a scripted `send_message`; everything else is the fake's.
struct Sender {
    remote: Arc<FakeRemote>,
    fail: Mutex<bool>,
}

#[async_trait]
impl MailSource for Sender {
    async fn folders(&self, a: &Account) -> anyhow::Result<Vec<Folder>> {
        self.remote.folders(a).await
    }

    async fn messages(&self, a: &Account, f: &str, p: PageRequest, q: MailQuery) -> anyhow::Result<Page<MessageSummary>> {
        self.remote.messages(a, f, p, q).await
    }

    async fn apply(&self, a: &Account, ids: &[String], x: &BulkAction) -> anyhow::Result<()> {
        self.remote.apply(a, ids, x).await
    }

    async fn send(&self, a: &Account, id: &str, body: &str) -> anyhow::Result<ThreadMessage> {
        self.remote.send(a, id, body).await
    }

    async fn message(&self, a: &Account, id: &str) -> anyhow::Result<Message> {
        self.remote.message(a, id).await
    }

    async fn send_message(&self, _: &Account, out: Outgoing) -> anyhow::Result<ThreadMessage> {
        if *self.fail.lock().unwrap() {
            return Err(MailError::Network("down".into()).into());
        }
        Ok(sent_message(&out, "now".into()))
    }

    fn capabilities(&self) -> Caps {
        Caps { send: true, ..Caps::default() }
    }
}

struct Rig {
    _dir: tempfile::TempDir,
    source: CachedSource,
    inner: Arc<Sender>,
    id: String,
}

/// An opened message, saved in the cache, ready to be answered.
async fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let hub = Arc::new(CacheHub::new(dir.path().join("cache")));
    let remote = FakeRemote::new();
    let uid = remote.add(INBOX, 1)[0];

    let inner = Arc::new(Sender { remote: remote.clone(), fail: Mutex::new(false) });
    let source = CachedSource::new(inner.clone(), remote, hub.clone()).with_pace(Duration::ZERO);
    let a = account();
    hub.store(&a).await.unwrap().cancel.cancel();

    let id = format!("{INBOX}#{uid}");
    source.messages(&a, "inbox", PageRequest { cursor: None, limit: 30, refresh: true }, MailQuery::default()).await.unwrap();
    source.message(&a, &id).await.unwrap();
    assert!(source.cached_message(&a, &id).await.is_some(), "the opened message is saved");
    Rig { _dir: dir, source, inner, id }
}

fn answer(rig: &Rig, seed: u64) -> Outgoing {
    Outgoing { thread_of: Some(rig.id.clone()), ..generate_sample_outgoing(&mut generate_sample_rng(seed)) }
}

#[tokio::test]
async fn a_sent_message_joins_the_saved_conversation_once() {
    let rig = rig().await;
    let a = account();
    let out = answer(&rig, 30);

    let sent = rig.source.send_message(&a, out.clone()).await.unwrap();
    let saved = rig.source.cached_message(&a, &rig.id).await.unwrap();
    assert_eq!(saved.thread.last(), Some(&sent));
    assert_eq!((saved.thread.len(), saved.summary.thread_count), (2, 2));

    // The same message again (a retry that got through twice) appends nothing.
    rig.source.send_message(&a, out).await.unwrap();
    assert_eq!(rig.source.cached_message(&a, &rig.id).await.unwrap().thread.len(), 2);
}

#[tokio::test]
async fn a_failed_send_leaves_the_cache_untouched() {
    let rig = rig().await;
    let a = account();
    let before = rig.source.cached_message(&a, &rig.id).await.unwrap();
    *rig.inner.fail.lock().unwrap() = true;

    let err = rig.source.send_message(&a, answer(&rig, 31)).await.unwrap_err();
    assert_eq!(MailError::of(&err), Some(&MailError::Network("down".into())));
    assert_eq!(rig.source.cached_message(&a, &rig.id).await.unwrap(), before);
}

#[tokio::test]
async fn an_unopened_message_has_nothing_to_extend() {
    let rig = rig().await;
    let a = account();
    let mut out = answer(&rig, 32);
    out.thread_of = Some(format!("{INBOX}#999"));

    rig.source.send_message(&a, out).await.unwrap();
    assert!(rig.source.cached_message(&a, &format!("{INBOX}#999")).await.is_none());
}
