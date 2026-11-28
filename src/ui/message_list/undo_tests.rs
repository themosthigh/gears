use fake::Fake;

use super::*;
use crate::mail::{MessageSummary, message_id};

const ALL: &str = "[Gmail]/All Mail";

/// A generated move result: the message was `from_mailbox#old` and is `to_mailbox#new` now.
fn generate_sample_moved(from_mailbox: &str, to_mailbox: &str) -> Moved {
    let (old, new): (u32, u32) = ((1u32..5_000).fake(), (5_001u32..9_000).fake());
    Moved { from: message_id(from_mailbox, old), to: Some(message_id(to_mailbox, new)), stays: false }
}

#[test]
fn undo_uses_the_new_uids_and_the_origin_folder() {
    let moved = generate_sample_moved("INBOX", ALL);
    let call = reversals(&BulkAction::Archive, "inbox", std::slice::from_ref(&moved));

    // Not the old id (UIDs change after a move): the id in All Mail, sent back to INBOX.
    assert_eq!(call, vec![Reversal { action: BulkAction::MoveTo("INBOX".into()), ids: vec![moved.to.clone().unwrap()] }]);
    assert_ne!(call[0].ids[0], moved.from);
}

#[test]
fn each_message_goes_back_to_its_own_origin() {
    let (a, b, c) = (generate_sample_moved("INBOX", "[Gmail]/Trash"), generate_sample_moved("Work", "[Gmail]/Trash"), generate_sample_moved("INBOX", "[Gmail]/Trash"));
    let calls = reversals(&BulkAction::Trash, "all", &[a.clone(), b.clone(), c.clone()]);

    // From All Mail the labels are lost with the trashing; the way back is All Mail.
    assert_eq!(calls, vec![Reversal { action: BulkAction::MoveTo("all".into()), ids: vec![a.to.unwrap(), b.to.unwrap(), c.to.unwrap()] }]);

    let calls = reversals(&BulkAction::Trash, "mb:Work", &[generate_sample_moved("Work", "[Gmail]/Trash"), generate_sample_moved("Other", "[Gmail]/Trash")]);
    let targets: Vec<&BulkAction> = calls.iter().map(|c| &c.action).collect();
    assert_eq!(targets, [&BulkAction::MoveTo("Other".into()), &BulkAction::MoveTo("Work".into())]);
}

#[test]
fn archiving_in_all_mail_undoes_by_adding_the_inbox_label_back() {
    let same = Moved { from: message_id(ALL, 12), to: Some(message_id(ALL, 12)), stays: true };
    assert_eq!(reversals(&BulkAction::Archive, "all", &[same.clone()]), vec![Reversal { action: BulkAction::MoveTo("inbox".into()), ids: vec![same.from] }]);
}

#[test]
fn spam_and_not_spam_and_the_rest() {
    let m = generate_sample_moved("Spam", "INBOX");
    assert_eq!(reversals(&BulkAction::NotSpam, "spam", std::slice::from_ref(&m)), vec![Reversal { action: BulkAction::Spam, ids: vec![m.to.clone().unwrap()] }]);

    // A message the server could not map is addressed by its old id.
    let unknown = Moved { from: message_id("INBOX", 3), to: None, stays: false };
    let back = reversals(&BulkAction::Spam, "inbox", &[unknown.clone()]);
    assert_eq!(back, vec![Reversal { action: BulkAction::MoveTo("INBOX".into()), ids: vec![unknown.from] }]);

    assert!(reversals(&BulkAction::MarkRead, "inbox", &[m.clone()]).is_empty());
    assert!(reversals(&BulkAction::DeleteForever, "trash", &[m]).is_empty());
}

#[test]
fn only_the_failed_rows_are_taken_back() {
    use super::super::actions::{apply_local, restore};

    let mut rows: Vec<MessageSummary> = (0..4).map(|i| MessageSummary { id: format!("INBOX#{}", i + 1), unread: i % 2 == 0, ..Default::default() }).collect();
    let before = rows.clone();
    let all_ids: Vec<String> = rows.iter().map(|m| m.id.clone()).collect();

    let mut undo = apply_local(&mut rows, &all_ids, &BulkAction::Trash);
    assert!(rows.is_empty());

    let failed: HashSet<String> = ["INBOX#2".to_string(), "INBOX#4".to_string()].into();
    restore(&mut rows, undo.take_failed(&failed));
    assert_eq!(rows.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["INBOX#2", "INBOX#4"], "only the refused rows come back");

    // The accepted ones are still undoable afterwards.
    restore(&mut rows, undo);
    assert_eq!(rows.len(), 4);
    assert_eq!(rows.iter().map(|m| &m.id).collect::<std::collections::BTreeSet<_>>(), before.iter().map(|m| &m.id).collect());
}
