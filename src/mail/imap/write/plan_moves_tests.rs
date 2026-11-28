//! The planner, one table row per action and starting mailbox.

use fake::Fake;

use super::super::folders::{FolderMap, build};
use super::super::session::{ListEntry, Special};
use super::plan_moves::{MoveStep, Op, plan_moves};
use crate::mail::{BulkAction, MailError, message_id};

const ALL: &str = "[Gmail]/All Mail";
const TRASH: &str = "[Gmail]/Trash";
const SPAM: &str = "[Gmail]/Spam";

fn map() -> FolderMap {
    let e = |name: &str, special| ListEntry { name: name.into(), special, selectable: true };
    build(&[
        e("INBOX", Special::None),
        e(ALL, Special::All),
        e(SPAM, Special::Junk),
        e(TRASH, Special::Trash),
        e("Work", Special::None),
    ])
}

/// Generated UIDs, unsorted and with a repeat.
fn generate_sample_uids(n: usize) -> Vec<u32> {
    let mut uids: Vec<u32> = (0..n).map(|_| (1u32..9_000).fake()).collect();
    uids.push(uids[0]);
    uids
}

fn ids_in(mailbox: &str, uids: &[u32]) -> Vec<String> {
    uids.iter().map(|u| message_id(mailbox, *u)).collect()
}

fn mv(to: &str) -> Op {
    Op::Move { to: to.into() }
}

/// What `action` does to messages found in `from`: the op, `Ok(None)` when nothing is to be done.
fn op(action: &BulkAction, from: &str) -> Result<Option<Op>, MailError> {
    let uids = generate_sample_uids(3);
    plan_moves(&ids_in(from, &uids), action, &map()).map(|mut steps| steps.pop().map(|s| s.op))
}

#[test]
fn archive_leaves_the_inbox_and_in_all_mail_drops_the_label() {
    let a = BulkAction::Archive;
    assert_eq!(op(&a, "INBOX"), Ok(Some(mv(ALL))));
    assert_eq!(op(&a, "Work"), Ok(Some(mv(ALL))), "a label view: the label goes");
    assert_eq!(op(&a, TRASH), Ok(Some(mv(ALL))));
    assert_eq!(op(&a, ALL), Ok(Some(Op::DropInbox)), "All Mail view: remove the Inbox label");
}

#[test]
fn spam_and_not_spam() {
    assert_eq!(op(&BulkAction::Spam, "INBOX"), Ok(Some(mv(SPAM))));
    assert_eq!(op(&BulkAction::Spam, ALL), Ok(Some(mv(SPAM))));
    assert_eq!(op(&BulkAction::Spam, SPAM), Ok(None), "already there");

    assert_eq!(op(&BulkAction::NotSpam, SPAM), Ok(Some(mv("INBOX"))));
    assert_eq!(op(&BulkAction::NotSpam, "INBOX"), Err(MailError::Unsupported));
}

#[test]
fn trash_and_delete_forever() {
    assert_eq!(op(&BulkAction::Trash, "INBOX"), Ok(Some(mv(TRASH))));
    assert_eq!(op(&BulkAction::Trash, ALL), Ok(Some(mv(TRASH))));
    assert_eq!(op(&BulkAction::Trash, TRASH), Ok(None));

    let d = BulkAction::DeleteForever;
    assert_eq!(op(&d, TRASH), Ok(Some(Op::Delete)));
    assert_eq!(op(&d, SPAM), Ok(Some(Op::Delete)));
    for from in ["INBOX", ALL, "Work"] {
        assert_eq!(op(&d, from), Err(MailError::Unsupported), "only Trash and Spam: {from}");
    }
}

#[test]
fn move_to_a_label_moves_out_of_labels_and_copies_out_of_all_mail() {
    let to = |t: &str| BulkAction::MoveTo(t.into());
    assert_eq!(op(&to("mb:Work"), "INBOX"), Ok(Some(mv("Work"))));
    assert_eq!(op(&to("mb:Work"), ALL), Ok(Some(Op::Copy { to: "Work".into() })), "never removes from All Mail");
    assert_eq!(op(&to("mb:Work"), "Work"), Ok(None));

    assert_eq!(op(&to("inbox"), ALL), Ok(Some(Op::Copy { to: "INBOX".into() })));
    assert_eq!(op(&to("trash"), ALL), Ok(Some(mv(TRASH))));
    assert_eq!(op(&to("archive"), "INBOX"), Ok(Some(mv(ALL))));

    // An Undo names the raw mailbox it came from.
    assert_eq!(op(&to("INBOX"), TRASH), Ok(Some(mv("INBOX"))));
    assert_eq!(op(&to("nowhere"), "INBOX"), Err(MailError::NotFound));
}

#[test]
fn steps_group_by_mailbox_sorted_and_deduplicated() {
    let uids = generate_sample_uids(5);
    let mut want = uids.clone();
    want.sort_unstable();
    want.dedup();

    let mut ids = ids_in("INBOX", &uids);
    ids.extend(ids_in("Work", &[4]));
    let steps = plan_moves(&ids, &BulkAction::Trash, &map()).unwrap();
    assert_eq!(
        steps,
        vec![
            MoveStep { from: "INBOX".into(), uids: want, op: mv(TRASH) },
            MoveStep { from: "Work".into(), uids: vec![4], op: mv(TRASH) },
        ]
    );
}

#[test]
fn flag_actions_and_bad_ids_plan_nothing() {
    for a in [BulkAction::MarkRead, BulkAction::MarkUnread, BulkAction::Star, BulkAction::Unstar] {
        assert_eq!(plan_moves(&[], &a, &map()), Err(MailError::Unsupported));
    }
    assert_eq!(plan_moves(&["nope".into()], &BulkAction::Archive, &map()), Err(MailError::NotFound));
}
