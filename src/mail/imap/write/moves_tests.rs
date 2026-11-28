//! The exact commands of a move, through the recording fake wire.

use fake::Fake;

use super::fake_wire::FakeWire;
use super::moves::*;
use super::wire::Server;
use crate::mail::MailError;

fn generate_sample_uids(n: usize) -> Vec<u32> {
    let start: u32 = (1u32..5_000).fake();
    (start..start + n as u32).collect()
}

#[test]
fn the_templates_are_exact() {
    assert_eq!(move_command(&[3, 9], "[Gmail]/Trash").unwrap(), "UID MOVE 3,9 \"[Gmail]/Trash\"");
    assert_eq!(copy_command(&[4], "Work").unwrap(), "UID COPY 4 \"Work\"");
    assert_eq!(deleted_command(&[4, 5]), "UID STORE 4,5 +FLAGS.SILENT (\\Deleted)");
    assert_eq!(expunge_command(&[4, 5]), "UID EXPUNGE 4,5");
    assert_eq!(drop_inbox_command(&[7]), "UID STORE 7 -X-GM-LABELS (\\Inbox)");
    assert_eq!(search_msgid_command(1_234), "UID SEARCH X-GM-MSGID 1234");
    assert_eq!(fetch_msgids_command(&[1, 2]), "UID FETCH 1,2 (UID X-GM-MSGID)");
}

#[test]
fn mailbox_names_are_quoted_and_line_breaks_refused() {
    assert_eq!(quote("a \"b\" \\c").unwrap(), "\"a \\\"b\\\" \\\\c\"");
    assert!(quote("x\r\nA2 LOGOUT").is_err());
    assert!(move_command(&[1], "x\ny").is_err());
}

#[test]
fn only_templates_pass_and_a_bare_expunge_never_does() {
    assert!(is_move_command(&move_command(&[1], "Work").unwrap()));
    assert!(is_move_command(&expunge_command(&[1])));
    assert!(!is_move_command("EXPUNGE"), "would remove other clients' deletions too");
    assert!(!is_move_command("UID MOVE 1 \"x\"\r\nA9 EXPUNGE"));
    assert!(!is_move_command("LOGOUT"));
}

#[tokio::test]
async fn move_uses_one_atomic_command_and_returns_copyuid() {
    let uids = generate_sample_uids(3);
    let mut wire = FakeWire { copyuid: vec![(uids[0], 901), (uids[1], 902)], ..Default::default() };

    let server = wire.server;
    let pairs = move_to(&mut wire, server, &uids, "[Gmail]/Trash").await.unwrap();
    assert_eq!(pairs, [(uids[0], 901), (uids[1], 902)]);
    let set = uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    assert_eq!(wire.sent, [format!("UID MOVE {set} \"[Gmail]/Trash\"")]);
}

#[tokio::test]
async fn without_move_it_copies_flags_deleted_then_expunges_only_its_uids() {
    let uids = generate_sample_uids(2);
    let mut wire = FakeWire { server: Server { move_: false, uidplus: true }, copyuid: vec![(uids[0], 50)], ..Default::default() };

    let server = wire.server;
    let pairs = move_to(&mut wire, server, &uids, "Work").await.unwrap();
    assert_eq!(pairs, [(uids[0], 50)]);

    let set = format!("{},{}", uids[0], uids[1]);
    assert_eq!(
        wire.sent,
        [format!("UID COPY {set} \"Work\""), format!("UID STORE {set} +FLAGS.SILENT (\\Deleted)"), format!("UID EXPUNGE {set}")]
    );
    assert!(wire.sent.iter().all(|c| c != "EXPUNGE" && c.starts_with("UID ")), "plain EXPUNGE is never issued");
}

#[tokio::test]
async fn a_refused_copy_deletes_nothing_and_no_uidplus_means_unsupported() {
    let uids = generate_sample_uids(2);
    let server = Server { move_: false, uidplus: true };
    let mut wire = FakeWire { server, fail_on: Some("UID COPY".into()), ..Default::default() };
    assert!(move_to(&mut wire, server, &uids, "Work").await.is_err());
    assert_eq!(wire.sent.len(), 1, "stopped after the COPY: nothing was flagged or expunged");

    let bare = Server { move_: false, uidplus: false };
    let mut wire = FakeWire { server: bare, ..Default::default() };
    assert_eq!(move_to(&mut wire, bare, &uids, "Work").await, Err(MailError::Unsupported));
    assert_eq!(delete(&mut wire, bare, &uids).await, Err(MailError::Unsupported));
    assert!(wire.sent.is_empty(), "never falls back to a plain EXPUNGE");
}
