//! Whole actions through the fake wire: guard, mapping and per-id results.

use fake::Fake;

use super::fake_wire::FakeWire;
use super::run::run;
use super::super::folders::{FolderMap, build};
use super::super::session::{ListEntry, Special};
use crate::mail::{BulkAction, MailError, Moved, Validity, message_id};

const ALL: &str = "[Gmail]/All Mail";

fn map() -> FolderMap {
    let e = |name: &str, special| ListEntry { name: name.into(), special, selectable: true };
    build(&[e("INBOX", Special::None), e(ALL, Special::All), e("[Gmail]/Spam", Special::Junk), e("[Gmail]/Trash", Special::Trash)])
}

fn generate_sample_ids(mailbox: &str, n: u32) -> Vec<String> {
    let start: u32 = (1u32..5_000).fake();
    (start..start + n).map(|u| message_id(mailbox, u)).collect()
}

/// Whether anything but SELECT, FETCH and SEARCH went out.
fn wrote(wire: &FakeWire) -> bool {
    wire.sent.iter().any(|c| c.starts_with("UID MOVE") || c.starts_with("UID COPY") || c.starts_with("UID STORE") || c.starts_with("UID EXPUNGE"))
}

#[tokio::test]
async fn an_archive_reports_where_each_message_went() {
    let ids = generate_sample_ids("INBOX", 2);
    let uids: Vec<u32> = ids.iter().map(|i| crate::mail::split_id(i).unwrap().1).collect();
    let mut wire = FakeWire { copyuid: vec![(uids[0], 7_001), (uids[1], 7_002)], ..Default::default() };

    let report = run(&mut wire, &ids, &BulkAction::Archive, &map(), &Validity::new()).await.unwrap();
    assert!(report.failed.is_empty());
    assert_eq!(
        report.done,
        [
            Moved { from: ids[0].clone(), to: Some(message_id(ALL, 7_001)), stays: false },
            Moved { from: ids[1].clone(), to: Some(message_id(ALL, 7_002)), stays: false },
        ]
    );
    assert_eq!(wire.sent[0], "SELECT INBOX");
    assert!(wire.sent.iter().any(|c| c.starts_with("UID MOVE ") && c.ends_with("\"[Gmail]/All Mail\"")));
}

#[tokio::test]
async fn without_copyuid_the_message_is_found_again_by_its_gmail_id() {
    let ids = generate_sample_ids("INBOX", 1);
    let uid = crate::mail::split_id(&ids[0]).unwrap().1;
    let msgid: u64 = (10_000u64..90_000).fake();
    let mut wire = FakeWire { msgids: [(uid, msgid)].into(), found: [(msgid, 4_444)].into(), ..Default::default() };

    let report = run(&mut wire, &ids, &BulkAction::Trash, &map(), &Validity::new()).await.unwrap();
    assert_eq!(report.done[0].to, Some(message_id("[Gmail]/Trash", 4_444)));
    assert!(wire.sent.contains(&format!("UID SEARCH X-GM-MSGID {msgid}")));
}

#[tokio::test]
async fn a_renumbered_mailbox_is_refused_before_any_write() {
    let ids = generate_sample_ids("INBOX", 3);
    let known = Validity::from([("INBOX".to_string(), 5)]);
    let mut wire = FakeWire { validity: [("INBOX".to_string(), 6)].into(), ..Default::default() };

    for action in [BulkAction::Archive, BulkAction::Trash, BulkAction::Spam, BulkAction::MoveTo("trash".into())] {
        let report = run(&mut wire, &ids, &action, &map(), &known).await.unwrap();
        assert_eq!(report.failed.len(), 3, "{action:?}");
        assert!(report.failed.iter().all(|(_, e)| *e == MailError::MailboxChanged));
        assert!(report.done.is_empty());
    }
    assert!(!wrote(&wire), "no MOVE, COPY, STORE or EXPUNGE: {:?}", wire.sent);
}

#[tokio::test]
async fn one_refused_chunk_fails_only_its_ids() {
    // 501 UIDs make two chunks; the second one (UID 501 alone) is refused.
    let ids: Vec<String> = (1..=501).map(|u| message_id("INBOX", u)).collect();
    let mut wire = FakeWire { fail_on: Some("UID MOVE 501 ".into()), ..Default::default() };

    let report = run(&mut wire, &ids, &BulkAction::Trash, &map(), &Validity::new()).await.unwrap();
    assert_eq!(report.done.len(), 500);
    assert_eq!(report.failed_ids(), [message_id("INBOX", 501)]);
}

#[tokio::test]
async fn delete_forever_flags_and_expunges_by_uid_in_trash_only() {
    let ids = generate_sample_ids("[Gmail]/Trash", 2);
    let mut wire = FakeWire::default();
    let report = run(&mut wire, &ids, &BulkAction::DeleteForever, &map(), &Validity::new()).await.unwrap();

    assert_eq!(report.done.len(), 2);
    assert!(wire.sent.iter().any(|c| c.starts_with("UID STORE ") && c.ends_with("+FLAGS.SILENT (\\Deleted)")));
    assert!(wire.sent.iter().any(|c| c.starts_with("UID EXPUNGE ")));
    assert!(wire.sent.iter().all(|c| c != "EXPUNGE"));

    let mut wire = FakeWire::default();
    let inbox = generate_sample_ids("INBOX", 1);
    assert_eq!(run(&mut wire, &inbox, &BulkAction::DeleteForever, &map(), &Validity::new()).await, Err(MailError::Unsupported));
    assert!(wire.sent.is_empty());
}

#[tokio::test]
async fn archive_in_all_mail_only_drops_the_inbox_label() {
    let ids = generate_sample_ids(ALL, 1);
    let mut wire = FakeWire::default();
    let report = run(&mut wire, &ids, &BulkAction::Archive, &map(), &Validity::new()).await.unwrap();

    assert!(wire.sent.iter().any(|c| c.ends_with("-X-GM-LABELS (\\Inbox)")));
    assert_eq!(report.done, [Moved { from: ids[0].clone(), to: Some(ids[0].clone()), stays: true }]);
}
