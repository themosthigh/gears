// DUMMY
use super::*;

fn e(name: &str, special: Special) -> ListEntry {
    ListEntry { name: name.into(), special, selectable: true }
}

fn gmail() -> Vec<ListEntry> {
    let mut parent = e("[Gmail]", Special::None);
    parent.selectable = false;
    vec![
        e("INBOX", Special::None),
        parent,
        e("[Gmail]/All Mail", Special::All),
        e("[Gmail]/Drafts", Special::Drafts),
        e("[Gmail]/Important", Special::Important),
        e("[Gmail]/Sent Mail", Special::Sent),
        e("[Gmail]/Spam", Special::Junk),
        e("[Gmail]/Starred", Special::Flagged),
        e("[Gmail]/Trash", Special::Trash),
        e("Work/Reports", Special::None),
        e("Alpha", Special::None),
    ]
}

#[test]
fn special_use_flags_become_the_ids_the_ui_knows() {
    let map = build(&gmail());
    let ids: Vec<&str> = map.entries.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(ids, ["sent", "drafts", "important", "spam", "trash", "mb:Alpha", "mb:Work/Reports"]);
    assert_eq!(map.all_mail, "[Gmail]/All Mail");
    assert_eq!(map.entries[0].mailbox, "[Gmail]/Sent Mail");
}

#[test]
fn folders_start_with_the_smart_views() {
    let folders = build(&gmail()).folders();
    let ids: Vec<&str> = folders.iter().take(6).map(|f| f.id.as_str()).collect();
    assert_eq!(ids, ["all", "inbox", "today", "starred", "archive", "sent"]);
    assert!(folders.iter().all(|f| f.unread == 0));
}

#[test]
fn smart_views_map_to_mailboxes_and_search_keys() {
    let map = build(&gmail());
    let t = |v| map.resolve(v, "28-Nov-2026").unwrap();

    assert_eq!(t("all"), Target { mailbox: "[Gmail]/All Mail".into(), criteria: vec![] });
    assert_eq!(t("inbox"), Target { mailbox: "INBOX".into(), criteria: vec![] });
    assert_eq!(t("today").criteria, ["SINCE 28-Nov-2026"]);
    assert_eq!(t("today").mailbox, "[Gmail]/All Mail");
    assert_eq!(t("starred").criteria, ["FLAGGED"]);
    assert_eq!(t("trash").mailbox, "[Gmail]/Trash");
    assert_eq!(t("mb:Work/Reports").mailbox, "Work/Reports");
    assert_eq!(map.resolve("nope", "x"), Err(MailError::NotFound));
}

#[test]
fn all_mail_falls_back_to_the_gmail_name() {
    let map = build(&[e("INBOX", Special::None)]);
    assert_eq!(map.all_mail, "[Gmail]/All Mail");
}

#[test]
fn a_label_named_like_a_folder_does_not_clash() {
    let map = build(&[e("trash", Special::None)]);
    assert_eq!(map.entries[0].id, "mb:trash");
    assert!(map.resolve("trash", "x").is_err());
}

#[test]
fn only_plain_folders_have_an_unread_mailbox() {
    let map = build(&gmail());
    assert_eq!(map.mailbox_of("inbox").as_deref(), Some("INBOX"));
    assert_eq!(map.mailbox_of("spam").as_deref(), Some("[Gmail]/Spam"));
    assert_eq!(map.mailbox_of("today"), None);
}

#[test]
fn decodes_modified_utf7() {
    assert_eq!(decode_utf7("Caf&AOk-"), "Café");
    assert_eq!(decode_utf7("R&-D"), "R&D");
    assert_eq!(decode_utf7("&ZeVnLIqe-"), "日本語");
    assert_eq!(decode_utf7("plain"), "plain");
    assert_eq!(decode_utf7("broken&AOk"), "broken&AOk");
}

#[test]
fn archive_is_all_mail_without_the_inbox() {
    let map = build(&gmail());
    let t = map.resolve("archive", "28-Nov-2026").unwrap();

    assert_eq!(t.mailbox, "[Gmail]/All Mail");
    assert_eq!(t.criteria, [r#"X-GM-RAW "-in:inbox -in:sent -in:drafts""#]);
    // Archiving still lands in All Mail, whichever view shows it.
    assert_eq!(map.target("archive").as_deref(), Some("[Gmail]/All Mail"));
}
