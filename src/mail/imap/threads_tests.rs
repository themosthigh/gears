// DUMMY
use super::*;

fn row(id: &str) -> MessageSummary {
    MessageSummary { id: id.into(), participants: "Ana".into(), thread_count: 1, ..Default::default() }
}

fn who(name: &str, addr: &str) -> (String, String) {
    (name.into(), addr.into())
}

#[test]
fn counts_and_names_come_from_the_conversation() {
    let mut rows = vec![row("a"), row("b"), row("c")];
    let thrids = [Some(10), Some(20), None];
    let members = HashMap::from([(10, vec![5, 7, 9]), (20, vec![6])]);
    let senders = HashMap::from([
        (5, who("Ana Silva", "ana@x.io")),
        (7, who("Me Myself", "me@gmail.com")),
        (9, who("Ana Silva", "ana@x.io")),
    ]);

    apply(&mut rows, &thrids, &members, &senders, "me@gmail.com");

    assert_eq!((rows[0].thread_count, rows[0].participants.as_str()), (3, "Ana, me"));
    // A single message keeps its own sender name.
    assert_eq!((rows[1].thread_count, rows[1].participants.as_str()), (1, "Ana"));
    assert_eq!(rows[2].thread_count, 1);
}

#[test]
fn unknown_senders_leave_the_row_name() {
    let mut rows = vec![row("a")];
    apply(&mut rows, &[Some(1)], &HashMap::from([(1, vec![1, 2])]), &HashMap::new(), "x@y.z");
    assert_eq!((rows[0].thread_count, rows[0].participants.as_str()), (2, "Ana"));
}

#[test]
fn only_conversations_with_replies_need_names() {
    let members = HashMap::from([(1, vec![9, 3]), (2, vec![4]), (3, vec![3, 8])]);
    assert_eq!(uids_to_name(&members), [3, 8, 9]);
}

fn msg(uid: u32, msgid: u64, at: i64) -> (RawFetch, String) {
    (RawFetch { uid, msgid: Some(msgid), internal: Some(at), ..Default::default() }, "All".into())
}

#[test]
fn the_opened_message_is_found_by_gmail_id_in_a_sorted_thread() {
    // INBOX uid 3 is All Mail uid 40 (same X-GM-MSGID).
    let opened = RawFetch { uid: 3, msgid: Some(777), ..Default::default() };
    let members = vec![msg(41, 888, 300), msg(40, 777, 200), msg(39, 666, 100)];

    let (ordered, at) = order(members, &opened);
    assert_eq!(ordered.iter().map(|m| m.0.uid).collect::<Vec<_>>(), [39, 40, 41]);
    assert_eq!(ordered[at].0.uid, 40);
}

#[test]
fn a_message_outside_all_mail_joins_the_thread_by_date() {
    let opened = RawFetch { uid: 5, msgid: Some(999), internal: Some(250), ..Default::default() };
    let mut mine = (opened.clone(), "Spam".to_string());
    mine.1 = "Spam".into();

    let (ordered, at) = order(vec![msg(1, 1, 100), mine, msg(2, 2, 300)], &opened);
    assert_eq!(ordered.iter().map(|m| m.0.uid).collect::<Vec<_>>(), [1, 5, 2]);
    assert_eq!((at, ordered[at].1.as_str()), (1, "Spam"));
}
