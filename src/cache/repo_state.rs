// DUMMY
//! Per-mailbox sync state and the purge that follows a UIDVALIDITY change.

use toasty::Executor;

use super::models::MailboxState;
use super::sql::bind_opt;
use super::store::Store;

/// Inserts or replaces the state row, inside whatever transaction `ex` is.
pub(super) async fn put_state(ex: &mut dyn Executor, s: &MailboxState) -> anyhow::Result<()> {
    let q = toasty::sql::statement(
        "INSERT INTO mailbox_states (mailbox, uid_validity, uid_next, highest_modseq, exists_count, floor_uid, \
         complete, unseen, synced_at, reconciled_at, touched_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
         ON CONFLICT(mailbox) DO UPDATE SET uid_validity = excluded.uid_validity, uid_next = excluded.uid_next, \
         highest_modseq = excluded.highest_modseq, exists_count = excluded.exists_count, \
         floor_uid = excluded.floor_uid, complete = excluded.complete, unseen = excluded.unseen, \
         synced_at = excluded.synced_at, reconciled_at = excluded.reconciled_at, touched_at = excluded.touched_at",
    )
    .bind(s.mailbox.clone())
    .bind(s.uid_validity)
    .bind(s.uid_next);
    let q = bind_opt(q, s.highest_modseq).bind(s.exists_count).bind(s.floor_uid).bind(s.complete);
    let q = bind_opt(q, s.unseen.map(i64::from)).bind(s.synced_at).bind(s.reconciled_at).bind(s.touched_at);
    q.exec(ex).await?;
    Ok(())
}

impl Store {
    pub async fn state(&self, mailbox: &str) -> anyhow::Result<Option<MailboxState>> {
        let mut db = self.db();
        let found = MailboxState::filter(MailboxState::fields().mailbox().eq(mailbox)).exec(&mut db).await?;
        Ok(found.into_iter().next())
    }

    /// Records the unread count alone, so a late STATUS answer never overwrites a newer state row.
    pub async fn set_unseen(&self, mailbox: &str, unseen: u32) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        toasty::sql::statement("UPDATE mailbox_states SET unseen = ?1 WHERE mailbox = ?2").bind(unseen).bind(mailbox).exec(&mut self.db()).await?;
        Ok(())
    }

    /// Every mailbox's state.
    pub async fn states(&self) -> anyhow::Result<Vec<MailboxState>> {
        Ok(MailboxState::all().exec(&mut self.db()).await?)
    }

    pub async fn save_state(&self, s: &MailboxState) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        put_state(&mut self.db(), s).await
    }

    /// Forgets everything about a mailbox: its window, opened bodies and state.
    // WARN: the only way rows leave a mailbox wholesale; used when UIDVALIDITY changed.
    pub async fn purge_mailbox(&self, mailbox: &str) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        let mut db = self.db();
        let mut tx = db.transaction().await?;

        for table in ["messages", "opened", "mailbox_states", "members", "member_index"] {
            toasty::sql::statement(format!("DELETE FROM {table} WHERE mailbox = ?1")).bind(mailbox).exec(&mut tx).await?;
        }
        toasty::sql::statement("DELETE FROM threads WHERE thrid NOT IN (SELECT thrid FROM messages WHERE thrid IS NOT NULL)")
            .exec(&mut tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}
