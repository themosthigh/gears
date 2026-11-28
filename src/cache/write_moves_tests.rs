//! Moves reach the saved rows only after the server agreed.

use fake::Fake;

use super::fake_remote::{ALL, INBOX, account};
use super::models::{MessageRow, ThreadRow};
use super::write_through_tests::{ids, rig};
use crate::mail::{BulkAction, Filter, MailError, MailQuery, MailSource, PageRequest, split_id};

/// Loads the All Mail window too, so its copies of the Inbox messages are saved.
async fn cache_all_mail(r: &super::write_through_tests::Rig) {
    // NOTE: the fake numbers messages per mailbox and derives the Gmail id from the UID, so All Mail#n is Inbox#n.
    r.remote.add(ALL, 3);
    let page = PageRequest { cursor: None, limit: 30, refresh: true };
    r.source.messages(&account(), "all", page, MailQuery { filter: Filter::All, text: String::new() }).await.unwrap();
}

/// A generated row of `thrid`, as a cached message of the Inbox.
fn generate_sample_row(uid: u32, thrid: i64) -> MessageRow {
    MessageRow {
        mailbox: INBOX.into(),
        uid,
        thrid: Some(thrid),
        msgid: Some(i64::from(uid) + 500_000),
        internal_ts: Some(1_700_000_000 + i64::from(uid)),
        sender_name: fake::faker::name::en::Name().fake(),
        sender_addr: fake::faker::internet::en::SafeEmail().fake(),
        subject: fake::faker::lorem::en::Sentence(2..5).fake(),
        snippet: String::new(),
        unread: true,
        starred: false,
    }
}

#[tokio::test]
async fn an_archive_deletes_the_row_and_fixes_counts_and_marks_the_target_stale() {
    let r = rig(5).await;
    let a = account();
    let store = r.hub.store(&a).await.unwrap();
    cache_all_mail(&r).await;
    let all_before = store.state(ALL).await.unwrap().unwrap();
    assert!(all_before.synced_at > 0, "fresh before the move");

    let report = r.source.apply_report(&a, &ids(&[2, 3]), &BulkAction::Archive, &Default::default()).await.unwrap();
    assert!(report.failed.is_empty());

    let left: Vec<u32> = store.flags_from(INBOX, 1).await.unwrap().into_iter().map(|f| f.0).collect();
    assert!(!left.contains(&2) && !left.contains(&3) && left.len() == 3);
    assert_eq!(store.state(INBOX).await.unwrap().unwrap().unseen, Some(3), "two unread rows left");
    assert_eq!(store.folders().await.unwrap()[0].unread, 3);
    assert_eq!(store.state(ALL).await.unwrap().unwrap().synced_at, 0, "the target must be read again");
    assert_eq!(r.remote.uids(INBOX).len(), 3, "the fake server agrees");
}

#[tokio::test]
async fn members_and_thread_counts_follow() {
    let r = rig(1).await;
    let a = account();
    let store = r.hub.store(&a).await.unwrap();
    let thrid: i64 = (10_000i64..20_000).fake();
    let state = store.state(INBOX).await.unwrap().unwrap();

    // Two messages of one thread; the thread row claims two.
    let rows = [generate_sample_row(100, thrid), generate_sample_row(101, thrid)];
    let thread = ThreadRow { thrid, count: 2, participants: String::new(), updated_at: 1, exact: false };
    store.commit_window(&rows, &[thread], &state, None).await.unwrap();

    // NOTE: the fake server only knows its own UIDs, so the cache side is driven directly.
    let report = crate::mail::ApplyReport { done: vec![crate::mail::Moved { from: format!("{INBOX}#100"), to: None, stays: false }], failed: vec![] };
    super::write_through::applied(&store, &report, &BulkAction::Trash, &a.email).await.unwrap();

    assert!(store.row(INBOX, 100).await.unwrap().is_none() && store.row(INBOX, 101).await.unwrap().is_some());
    assert_eq!(store.threads(&[thrid]).await.unwrap()[&thrid].count, 1, "one message is left in the thread");

    let last = crate::mail::ApplyReport { done: vec![crate::mail::Moved { from: format!("{INBOX}#101"), to: None, stays: false }], failed: vec![] };
    super::write_through::applied(&store, &last, &BulkAction::Trash, &a.email).await.unwrap();
    assert!(store.threads(&[thrid]).await.unwrap().is_empty(), "an empty thread disappears");
}

#[tokio::test]
async fn trashing_takes_the_copies_under_other_labels_along() {
    let r = rig(3).await;
    let a = account();
    let store = r.hub.store(&a).await.unwrap();
    cache_all_mail(&r).await;
    // The fake gives equal UIDs equal message ids, so INBOX#1 and All Mail#1 are one message.
    assert!(store.row(ALL, 1).await.unwrap().is_some());

    r.source.apply(&a, &ids(&[1]), &BulkAction::Trash).await.unwrap();
    assert!(store.row(INBOX, 1).await.unwrap().is_none());
    assert!(store.row(ALL, 1).await.unwrap().is_none(), "the All Mail copy is gone with it");
    assert!(store.row(ALL, 2).await.unwrap().is_some());
}

#[tokio::test]
async fn flag_changes_reach_the_copies_under_other_labels() {
    let r = rig(3).await;
    let a = account();
    let store = r.hub.store(&a).await.unwrap();
    cache_all_mail(&r).await;
    assert!(store.row(ALL, 2).await.unwrap().unwrap().unread);

    r.source.apply(&a, &ids(&[2]), &BulkAction::MarkRead).await.unwrap();
    assert!(!store.row(ALL, 2).await.unwrap().unwrap().unread, "matched by message id");
    r.source.apply(&a, &ids(&[2]), &BulkAction::Star).await.unwrap();
    assert!(store.row(ALL, 2).await.unwrap().unwrap().starred);
    assert!(!store.row(ALL, 3).await.unwrap().unwrap().starred);
}

#[tokio::test]
async fn a_server_failure_leaves_the_cache_untouched() {
    let r = rig(4).await;
    let a = account();
    let store = r.hub.store(&a).await.unwrap();

    r.remote.set_offline(true);
    let err = r.source.apply(&a, &ids(&[1, 2]), &BulkAction::Trash).await.unwrap_err();
    assert!(matches!(MailError::of(&err), Some(MailError::Network(_))));

    assert_eq!(store.flags_from(INBOX, 1).await.unwrap().len(), 4);
    assert_eq!(store.folders().await.unwrap()[0].unread, 4);
}

#[tokio::test]
async fn a_renumbered_mailbox_is_refused_and_nothing_is_written() {
    let r = rig(3).await;
    let a = account();
    let store = r.hub.store(&a).await.unwrap();

    // The server renumbered INBOX after the cache saved it; the same UIDs now name other mail.
    r.remote.bump_validity(INBOX, 3);
    let before = r.remote.uids(INBOX);

    for action in [BulkAction::Archive, BulkAction::MarkRead] {
        let err = r.source.apply(&a, &ids(&[1, 2]), &action).await.unwrap_err();
        assert_eq!(MailError::of(&err), Some(&MailError::MailboxChanged), "{action:?}");
    }
    assert_eq!(r.remote.uids(INBOX), before, "the server was not written to");
    assert!(r.remote.row(INBOX, 1).unwrap().unread, "not marked read either");
    assert_eq!(store.flags_from(INBOX, 1).await.unwrap().len(), 3, "the cache kept its rows");
    assert!(split_id(&ids(&[1])[0]).is_some());
}
