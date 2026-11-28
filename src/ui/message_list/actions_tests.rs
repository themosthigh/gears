// DUMMY
//! Unit tests of the sibling module.

use super::*;

fn rows() -> Vec<MessageSummary> {
    (0..5)
        .map(|i| MessageSummary { id: i.to_string(), unread: i < 2, starred: i == 4, ..Default::default() })
        .collect()
}

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn availability_follows_the_view() {
    let r = rows();
    let refs: Vec<&MessageSummary> = r.iter().collect();

    let inbox = available("inbox", &refs);
    assert!(inbox.archive && inbox.spam && !inbox.not_spam && !inbox.delete_forever);
    assert!(!available("archive", &refs).archive);

    let spam = available("spam", &refs);
    assert!(!spam.spam && spam.not_spam);
    assert!(available("trash", &refs).delete_forever && available("spam", &refs).delete_forever);
    assert!(!available("inbox", &refs).delete_forever && !available("mb:Work", &refs).delete_forever);
}

#[test]
fn read_unread_and_star_depend_on_the_rows() {
    let r = rows();
    let unread: Vec<&MessageSummary> = r[..2].iter().collect();
    let read: Vec<&MessageSummary> = r[2..4].iter().collect();
    let starred: Vec<&MessageSummary> = r[4..].iter().collect();

    assert!(available("inbox", &unread).mark_read);
    assert!(available("inbox", &read).mark_unread && !available("inbox", &read).mark_read);
    assert!(!available("inbox", &starred).add_star);
}

#[test]
fn contextual_acts_resolve() {
    let r = rows();
    let refs: Vec<&MessageSummary> = r.iter().collect();
    assert_eq!(resolve(&Act::Delete, "inbox", &refs), BulkAction::Trash);
    assert_eq!(resolve(&Act::Delete, "trash", &refs), BulkAction::DeleteForever);
    assert_eq!(resolve(&Act::Spam, "spam", &refs), BulkAction::NotSpam);
    assert_eq!(resolve(&Act::Star, "inbox", &refs), BulkAction::Star);
    assert_eq!(resolve(&Act::Star, "inbox", &refs[4..]), BulkAction::Unstar);
}

#[test]
fn removal_and_rollback_restore_the_order() {
    let mut all = rows();
    let before = all.clone();
    let sel = ids(&["1", "3"]);

    assert_eq!(unread_delta(&all, &sel, &BulkAction::Archive), -1);
    let undo = apply_local(&mut all, &sel, &BulkAction::Archive);
    assert_eq!(all.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["0", "2", "4"]);

    restore(&mut all, undo);
    assert_eq!(all, before);
}

#[test]
fn flag_changes_roll_back() {
    let mut all = rows();
    let before = all.clone();
    let sel = ids(&["0", "2"]);

    assert_eq!(unread_delta(&all, &sel, &BulkAction::MarkRead), -1);
    assert_eq!(unread_delta(&all, &sel, &BulkAction::MarkUnread), 1);

    let undo = apply_local(&mut all, &sel, &BulkAction::MarkRead);
    assert!(!all[0].unread);
    restore(&mut all, undo);
    assert_eq!(all, before);

    let undo = apply_local(&mut all, &sel, &BulkAction::Star);
    assert!(all[0].starred && all[2].starred);
    restore(&mut all, undo);
    assert_eq!(all, before);
}

#[test]
fn move_targets_skip_smart_views_and_the_current_folder() {
    let f = |id: &str| Folder { id: id.into(), name: id.into(), icon: "", unread: 0 };
    let all: Vec<Folder> = ["all", "inbox", "today", "starred", "sent", "archive", "spam", "trash"].map(f).into();

    let ids = |v: &str| move_targets(&all, v).into_iter().map(|t| t.0).collect::<Vec<_>>();
    assert_eq!(ids("inbox"), ["archive", "spam", "trash"]);
    assert_eq!(ids("archive"), ["inbox", "spam", "trash"]);
}


#[test]
fn unarchive_and_untrash_move_to_the_inbox() {
    let r = rows();
    let refs: Vec<&MessageSummary> = r.iter().collect();
    for view in ["archive", "trash"] {
        assert_eq!(resolve(&Act::Inbox, view, &refs), BulkAction::MoveTo("inbox".into()));
    }
}
