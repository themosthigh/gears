// DUMMY
//! The pure planner: which mailbox, which UIDs, which flag.

use fake::Fake;

use super::plan::{Flag, Step, plan};
use crate::mail::{BulkAction, MailError, message_id};

/// Generated UIDs, deliberately unsorted and with a repeat.
fn generate_sample_uids(n: usize) -> Vec<u32> {
    let mut uids: Vec<u32> = (0..n).map(|_| (1u32..9_000).fake()).collect();
    uids.push(uids[0]);
    uids
}

fn ids_in(mailbox: &str, uids: &[u32]) -> Vec<String> {
    uids.iter().map(|u| message_id(mailbox, *u)).collect()
}

#[test]
fn every_flag_action_has_its_flag_and_direction() {
    for (action, flag, add) in [
        (BulkAction::MarkRead, Flag::Seen, true),
        (BulkAction::MarkUnread, Flag::Seen, false),
        (BulkAction::Star, Flag::Flagged, true),
        (BulkAction::Unstar, Flag::Flagged, false),
    ] {
        let steps = plan(&ids_in("INBOX", &[4]), &action).unwrap();
        assert_eq!(steps, vec![Step { mailbox: "INBOX".into(), uids: vec![4], flag, add }], "{action:?}");
    }
}

#[test]
fn uids_are_sorted_and_deduplicated_per_mailbox() {
    let uids = generate_sample_uids(6);
    let mut want = uids.clone();
    want.sort_unstable();
    want.dedup();

    let steps = plan(&ids_in("INBOX", &uids), &BulkAction::MarkRead).unwrap();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].uids, want);
}

#[test]
fn mailboxes_stay_apart_and_come_out_in_name_order() {
    let mut ids = ids_in("[Gmail]/All Mail", &[7, 3]);
    ids.extend(ids_in("INBOX", &[9]));
    ids.extend(ids_in("Label #1", &[5]));

    let steps = plan(&ids, &BulkAction::Star).unwrap();
    let names: Vec<&str> = steps.iter().map(|s| s.mailbox.as_str()).collect();
    assert_eq!(names, ["INBOX", "Label #1", "[Gmail]/All Mail"]);
    assert_eq!(steps[2].uids, vec![3, 7]);
}

#[test]
fn other_actions_are_unsupported_even_without_ids() {
    for action in [BulkAction::Archive, BulkAction::Trash, BulkAction::DeleteForever, BulkAction::Spam, BulkAction::MoveTo("sent".into())] {
        assert_eq!(plan(&ids_in("INBOX", &[1]), &action), Err(MailError::Unsupported), "{action:?}");
        assert_eq!(plan(&[], &action), Err(MailError::Unsupported));
    }
}

#[test]
fn a_bad_id_rejects_the_whole_batch() {
    let mut ids = ids_in("INBOX", &[1, 2]);
    ids.push("not-an-id".into());
    assert_eq!(plan(&ids, &BulkAction::MarkRead), Err(MailError::NotFound));
    assert_eq!(plan(&[], &BulkAction::MarkRead), Ok(vec![]));
}
