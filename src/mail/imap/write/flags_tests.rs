// DUMMY
//! The commands as sent on the wire, through a recording fake session.

use super::flags::{commands, is_store_command, store_command};
use super::plan::{Flag, Step};
use super::*;
use crate::mail::{BulkAction, MailError, message_id};

/// Records what a real session would have sent, as text.
#[derive(Default)]
struct FakeWire {
    sent: Vec<String>,
    /// The mailbox whose SELECT is refused.
    refuse: Option<String>,
}

#[async_trait::async_trait]
impl super::flags::Wire for FakeWire {
    async fn select(&mut self, mailbox: &str) -> Result<(), MailError> {
        if self.refuse.as_deref() == Some(mailbox) {
            return Err(MailError::NotFound);
        }
        self.sent.push(format!("SELECT {mailbox}"));
        Ok(())
    }

    async fn uid_store(&mut self, commands: &[String]) -> Result<(), MailError> {
        self.sent.extend(commands.iter().cloned());
        Ok(())
    }
}

/// Generated UIDs in a generated mailbox, as the list would hold them.
fn generate_sample_ids(mailbox: &str, n: u32) -> Vec<String> {
    use fake::Fake;
    let start: u32 = (1u32..5_000).fake();
    (start..start + n).map(|u| message_id(mailbox, u)).collect()
}

#[test]
fn the_templates_are_exact() {
    assert_eq!(store_command(&[1, 2, 3], Flag::Seen, true), "UID STORE 1,2,3 +FLAGS.SILENT (\\Seen)");
    assert_eq!(store_command(&[9], Flag::Seen, false), "UID STORE 9 -FLAGS.SILENT (\\Seen)");
    assert_eq!(store_command(&[4, 8], Flag::Flagged, true), "UID STORE 4,8 +FLAGS.SILENT (\\Flagged)");
    assert_eq!(store_command(&[4], Flag::Flagged, false), "UID STORE 4 -FLAGS.SILENT (\\Flagged)");
}

#[test]
fn only_templates_pass_the_wire_check() {
    assert!(is_store_command(&store_command(&[1], Flag::Seen, true)));
    assert!(!is_store_command("UID FETCH 1 (FLAGS)"));
    assert!(!is_store_command("UID STORE 1 +FLAGS.SILENT (\\Seen)\r\nA2 LOGOUT"));
}

#[test]
fn big_selections_are_chunked() {
    let step = Step { mailbox: "INBOX".into(), uids: (1..=1_001).collect(), flag: Flag::Seen, add: true };
    let cmds = commands(&step);
    assert_eq!(cmds.len(), 3);
    assert!(cmds[2].starts_with("UID STORE 1001 +FLAGS.SILENT"));
}

#[tokio::test]
async fn a_step_selects_then_stores() {
    let ids = vec![message_id("INBOX", 12), message_id("INBOX", 5)];
    let mut wire = FakeWire::default();

    run_flags(&mut wire, &plan(&ids, &BulkAction::MarkRead).unwrap()).await.unwrap();
    assert_eq!(wire.sent, ["SELECT INBOX", "UID STORE 5,12 +FLAGS.SILENT (\\Seen)"]);
}

#[tokio::test]
async fn each_mailbox_gets_its_own_select_and_a_failure_stops_the_rest() {
    let mut ids = generate_sample_ids("INBOX", 2);
    ids.extend(generate_sample_ids("[Gmail]/All Mail", 1));
    let steps = plan(&ids, &BulkAction::Unstar).unwrap();

    let mut wire = FakeWire::default();
    run_flags(&mut wire, &steps).await.unwrap();
    assert_eq!(wire.sent.len(), 4);
    assert_eq!(wire.sent[0], "SELECT INBOX");
    assert!(wire.sent[1].starts_with("UID STORE ") && wire.sent[1].ends_with("-FLAGS.SILENT (\\Flagged)"));
    assert_eq!(wire.sent[2], "SELECT [Gmail]/All Mail");

    let mut refusing = FakeWire { refuse: Some("INBOX".into()), ..Default::default() };
    assert_eq!(run_flags(&mut refusing, &steps).await, Err(MailError::NotFound));
    assert!(refusing.sent.is_empty(), "nothing was sent after the refusal");
}
