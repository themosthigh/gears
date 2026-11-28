// DUMMY
//! What a sync costs a real server: commands, searches and simulated time,
//! on a mailbox of 30,000 generated messages. Run with
//! `cargo test cost_ -- --nocapture` to see the numbers.

use std::time::Duration;

use super::fake_cost::Latency;
use super::fake_remote::{ALL, FakeRemote, INBOX, account};
use super::sync::{Freshness, light_sync};
use super::sync_tests::setup;
use super::{backfill, index, snippets};

/// What Gmail plausibly charges: a round trip, a thread search over All Mail, a message read.
const GMAIL: Latency = Latency { per_command: 40, per_search: 120, per_row: 3 };

async fn big() -> (tempfile::TempDir, std::sync::Arc<super::Store>, std::sync::Arc<FakeRemote>) {
    let (d, store, remote) = setup().await;
    remote.set_latency(GMAIL);
    // Conversations of three messages, in the inbox and under All Mail.
    remote.add_threaded(INBOX, 30_000, 3);
    remote.add_threaded(ALL, 30_000, 3);
    (d, store, remote)
}

fn show(what: &str, c: super::fake_cost::Cost) {
    println!(
        "COST {what:<28} commands {:>5}  trips {:>5}  searches {:>5} (thread {:>5})  rows {:>6}  KB {:>6}  sim {:>7} ms",
        c.commands, c.trips, c.searches, c.thread_searches, c.rows, c.bytes / 1024, c.sim_ms
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn cost_of_the_first_sync_the_window_and_the_next_sync() {
    let (_d, store, remote) = big().await;
    let a = account();

    let t0 = remote.cost();
    light_sync(&store, remote.as_ref(), &a, INBOX, Freshness::Refresh).await.unwrap();
    let first = remote.cost().since(t0);
    show("first sync (to synced_at)", first);
    assert!(store.state(INBOX).await.unwrap().unwrap().synced_at > 0);

    let t1 = remote.cost();
    backfill::run(&store, remote.as_ref(), &a, INBOX, Duration::ZERO).await.unwrap();
    let window = remote.cost().since(t1);
    show("backfill to 2000 rows", window);
    println!("COST rows cached: {}", store.count_from(INBOX, 0).await.unwrap());

    store.locks.slot(INBOX).lock().await.finished = None;
    let t2 = remote.cost();
    light_sync(&store, remote.as_ref(), &a, INBOX, Freshness::Refresh).await.unwrap();
    let second = remote.cost().since(t2);
    show("second sync, no change", second);

    // What follows in the background once the window stands.
    let t3 = remote.cost();
    index::run(&store, remote.as_ref(), &a).await.unwrap();
    let membership = remote.cost().since(t3);
    show("membership index (30k)", membership);
    let t4 = remote.cost();
    snippets::run(&store, remote.as_ref(), &a, INBOX).await.unwrap();
    show("late snippets (1900)", remote.cost().since(t4));

    // The first page waits for 3 commands and no thread search, whatever the mailbox size.
    assert!(first.commands <= 5 && first.thread_searches == 0 && first.rows == 100, "{first:?}");
    // A small constant number of commands per 200 rows, and not one per thread.
    assert!(window.commands <= 1900 / 200 + 3 && window.thread_searches == 0, "{window:?}");
    assert!(second.commands <= 5 && second.rows == 0, "{second:?}");
    // 30,000 UIDs in chunks of 5,000 (plus the examine), about 1.4 MB of index text at most.
    assert!(membership.commands <= 8 && membership.bytes < 2_000_000, "{membership:?}");
    let thread = store.threads(&[i64::from(29_999 / 3 + 1_000)]).await.unwrap();
    assert!(thread.values().all(|t| t.exact && t.count == 3));
}

#[tokio::test]
async fn the_first_sync_is_done_without_the_listing_the_flags_or_the_index() {
    let (_d, store, remote) = setup().await;
    remote.add_threaded(INBOX, 5_000, 3);
    // Nothing but the head may be asked for: every other operation would hang.
    remote.hang(&["all_uids", "flag_sets", "members", "fetch_snippets", "unseen", "fetch_message"]);

    tokio::time::timeout(Duration::from_secs(5), light_sync(&store, remote.as_ref(), &account(), INBOX, Freshness::Refresh)).await.unwrap().unwrap();
    let st = store.state(INBOX).await.unwrap().unwrap();
    assert!(st.synced_at > 0 && st.floor_uid == 4_901, "{st:?}");
    assert_eq!(remote.cost().commands, 3, "examine, one search, one fetch");
}
