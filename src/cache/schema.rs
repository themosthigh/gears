// DUMMY
//! Checks that an existing cache file has the columns the models expect.
//!
//! WARN: `user_version` alone is not enough. A model that changes without a
//! `FORMAT_VERSION` bump leaves a file whose columns no longer match the SQL:
//! every window read and sync commit then fails (and was swallowed), so the
//! list stayed empty behind a spinner. A column mismatch rebuilds the file.

use std::collections::BTreeSet;

use toasty::Db;

use super::sql::{columns, text};

/// Tables and columns of the models (`models.rs`), kept in step by
/// `schema_tests::the_expected_columns_match_a_fresh_file`.
pub const EXPECTED: &[(&str, &[&str])] = &[
    ("meta", &["key", "value"]),
    ("folders", &["id", "name", "icon", "mailbox", "position", "unread"]),
    (
        "mailbox_states",
        &[
            "mailbox", "uid_validity", "uid_next", "highest_modseq", "exists_count", "floor_uid", "complete", "unseen",
            "synced_at", "reconciled_at", "touched_at",
        ],
    ),
    (
        "messages",
        &["mailbox", "uid", "thrid", "msgid", "internal_ts", "sender_name", "sender_addr", "subject", "snippet", "unread", "starred"],
    ),
    ("threads", &["thrid", "count", "participants", "updated_at", "exact"]),
    ("members", &["mailbox", "uid", "thrid"]),
    ("member_index", &["mailbox", "uid_validity", "floor", "next", "reconciled_at"]),
];

/// The columns of `table` as the file has them.
async fn columns_of(db: &mut Db, table: &str) -> anyhow::Result<BTreeSet<String>> {
    let rows = toasty::sql::query(format!("SELECT name FROM pragma_table_info('{table}')")).exec(db).await?;
    Ok(rows.iter().map(|r| text(&columns(r)[0])).collect())
}

/// True when every expected table has exactly the expected columns. The
/// `opened` table is checked by name only (its payload is opaque JSON).
pub async fn matches(db: &mut Db) -> anyhow::Result<bool> {
    for (table, want) in EXPECTED {
        let have = columns_of(db, table).await?;
        let want: BTreeSet<String> = want.iter().map(|c| (*c).to_string()).collect();
        if have != want {
            // NOTE: table name only, never data.
            tracing::warn!(target: "gears::cache", table, "cache columns differ from the models");
            return Ok(false);
        }
    }
    Ok(!columns_of(db, "opened").await?.is_empty())
}
