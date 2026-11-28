// DUMMY
//! A file whose columns no longer match the models is rebuilt (the bug that
//! left the first page empty: a renamed column under an unchanged version).

use super::testing::remote_row;
use super::{Store, paths, schema};
use crate::cache::convert::row_from_remote;

const EMAIL: &str = "faker@example.com";

#[tokio::test]
async fn the_expected_columns_match_a_fresh_file() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&paths::db_path(dir.path(), EMAIL), EMAIL).await.unwrap();
    assert!(schema::matches(&mut store.db()).await.unwrap());
}

#[tokio::test]
async fn a_file_with_renamed_columns_is_rebuilt_and_works() {
    let dir = tempfile::tempdir().unwrap();
    let path = paths::db_path(dir.path(), EMAIL);

    // The file an older build wrote: same user_version, `from_*` columns.
    let old = Store::open(&path, EMAIL).await.unwrap();
    for (from, to) in [("sender_name", "from_name"), ("sender_addr", "from_addr")] {
        toasty::sql::statement(format!("ALTER TABLE messages RENAME COLUMN {from} TO {to}")).exec(&mut old.db()).await.unwrap();
    }
    assert!(!schema::matches(&mut old.db()).await.unwrap());
    drop(old);

    let store = Store::open(&path, EMAIL).await.unwrap();
    assert!(schema::matches(&mut store.db()).await.unwrap());

    // The paths that failed on the stale file: write a window, read a page.
    let rows = vec![row_from_remote("INBOX", &remote_row(7, true, false))];
    let st = super::models::MailboxState {
        mailbox: "INBOX".into(), uid_validity: 1, uid_next: 8, highest_modseq: None, exists_count: 1, floor_uid: 7,
        complete: true, unseen: None, synced_at: 1, reconciled_at: 1, touched_at: 1,
    };
    store.commit_window(&rows, &[], &st, None).await.unwrap();
    let q = super::repo_rows::PageQuery { floor: 7, limit: 10, ..Default::default() };
    assert_eq!(store.page("INBOX", &q).await.unwrap().len(), 1);
}
