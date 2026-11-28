// DUMMY
//! Unit tests of the sibling module (faker data only).

use fake::Fake;
use fake::faker::internet::en::SafeEmail;
use futures::StreamExt;

use super::*;

/// A throwaway account: the overlay is global, so tests must not share one.
fn generate_sample_account() -> Account {
    Account { email: SafeEmail().fake(), name: None }
}

#[test]
fn a_live_message_is_an_unread_inbox_message_from_today() {
    let a = generate_sample_account();
    let g = generate_sample_live_message(&a, 3);

    assert_eq!(g.folder, "inbox");
    assert!(g.message.summary.unread);
    assert_eq!(g.message.summary.id, "live-3");
    assert_eq!(g.message.summary.day, calendar::heading(calendar::today()));
    assert_eq!(g.message.summary.thread_count, g.message.thread.len());
}

#[tokio::test]
async fn each_tick_delivers_one_message_on_top() {
    let a = generate_sample_account();
    assert!(overlay(&a).is_empty());

    let mut stream = ticks(a.clone(), Duration::from_millis(10));
    stream.next().await.expect("a tick");
    assert_eq!(overlay(&a).len(), 1);

    stream.next().await.expect("a tick");
    let ids: Vec<String> = overlay(&a).iter().map(|g| g.message.summary.id.clone()).collect();
    assert_eq!(ids, ["live-1", "live-0"], "newest first");
}
