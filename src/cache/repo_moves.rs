//! Store queries that moves need: copies of a message under other labels,
//! staleness marks and orphaned thread rows.

use super::models::MessageRow;
use super::sql::{columns, message_row};
use super::store::Store;

impl Store {
    /// Every cached row of the Gmail message `msgid`, across mailboxes.
    pub async fn rows_with_msgid(&self, msgid: i64) -> anyhow::Result<Vec<MessageRow>> {
        let rows = toasty::sql::query(
            "SELECT mailbox, uid, thrid, msgid, internal_ts, sender_name, sender_addr, subject, snippet, unread, starred \
             FROM messages WHERE msgid = ?1",
        )
        .bind(msgid)
        .exec(&mut self.db())
        .await?;
        Ok(rows.iter().map(|r| message_row(columns(r))).collect())
    }

    /// Makes the next read of `mailbox` ask the server again (its saved
    /// window no longer matches what a move put there).
    pub async fn mark_stale(&self, mailbox: &str) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        let mut db = self.db();
        toasty::sql::statement("UPDATE mailbox_states SET synced_at = 0, reconciled_at = 0 WHERE mailbox = ?1")
            .bind(mailbox)
            .exec(&mut db)
            .await?;
        toasty::sql::statement("UPDATE member_index SET reconciled_at = 0 WHERE mailbox = ?1").bind(mailbox).exec(&mut db).await?;
        Ok(())
    }

    /// Records the message count of a mailbox after rows left it.
    pub async fn set_exists(&self, mailbox: &str, n: u32) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        toasty::sql::statement("UPDATE mailbox_states SET exists_count = ?1 WHERE mailbox = ?2")
            .bind(n)
            .bind(mailbox)
            .exec(&mut self.db())
            .await?;
        Ok(())
    }

    /// Deletes thread rows no cached message belongs to any more.
    pub async fn drop_orphan_threads(&self) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        toasty::sql::statement("DELETE FROM threads WHERE thrid NOT IN (SELECT thrid FROM messages WHERE thrid IS NOT NULL)")
            .exec(&mut self.db())
            .await?;
        Ok(())
    }
}
