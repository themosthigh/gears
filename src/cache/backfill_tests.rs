// DUMMY
//! Gaps and the backfill against the fake server.

use std::time::Duration;

use super::fake_remote::{INBOX, account};
use super::sync_tests::{assert_window, setup, sync};
use super::backfill;

#[tokio::test]
async fn a_gap_keeps_only_the_newest_and_the_backfill_fills_it() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 100);
    sync(&store, &remote).await.unwrap();

    remote.add(INBOX, 700);
    sync(&store, &remote).await.unwrap();
    let st = store.state(INBOX).await.unwrap().unwrap();
    assert_eq!((st.floor_uid, st.complete), (301, false));
    assert_eq!(store.count_from(INBOX, 0).await.unwrap(), 500, "the old window was cut off");
    assert_window(&store, &remote).await;

    backfill::run(&store, remote.as_ref(), &account(), INBOX, Duration::ZERO).await.unwrap();
    assert_eq!(store.count_from(INBOX, 0).await.unwrap(), 800);
    assert!(store.state(INBOX).await.unwrap().unwrap().complete);
}

#[tokio::test]
async fn the_backfill_stops_on_a_network_error_and_resumes() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 1500);
    sync(&store, &remote).await.unwrap();

    remote.fail_fetches_after(Some(2));
    assert!(backfill::run(&store, remote.as_ref(), &account(), INBOX, Duration::ZERO).await.is_err());
    let floor = store.state(INBOX).await.unwrap().unwrap().floor_uid;
    // Two chunks (200, then up to 400 as the fake answers instantly) came after the head of 100.
    assert!((801..=1201).contains(&floor), "chunks were committed: floor {floor}");
    assert_window(&store, &remote).await;

    remote.fail_fetches_after(None);
    backfill::run(&store, remote.as_ref(), &account(), INBOX, Duration::ZERO).await.unwrap();
    // The target is 2000 rows, the mailbox has 1500.
    assert_eq!(store.count_from(INBOX, 0).await.unwrap(), 1500);
    assert!(store.state(INBOX).await.unwrap().unwrap().complete);
}
