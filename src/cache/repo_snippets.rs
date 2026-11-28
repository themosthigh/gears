// DUMMY
//! Snippets that arrive after their rows.

use super::sql::{columns, int};
use super::store::Store;

impl Store {
    /// UIDs at or above `floor` listed without a snippet, newest first.
    pub async fn lacking_snippets(&self, mailbox: &str, floor: u32) -> anyhow::Result<Vec<u32>> {
        let rows = toasty::sql::query("SELECT uid FROM messages WHERE mailbox = ?1 AND uid >= ?2 AND snippet = '' ORDER BY uid DESC")
            .bind(mailbox)
            .bind(floor)
            .exec(&mut self.db())
            .await?;
        Ok(rows.iter().map(|r| int(&columns(r)[0]) as u32).collect())
    }

    /// Stores late snippets, one transaction.
    pub async fn set_snippets(&self, mailbox: &str, snippets: &[(u32, String)]) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        let mut db = self.db();
        let mut tx = db.transaction().await?;
        for (uid, text) in snippets {
            let short: String = text.chars().take(super::convert::SNIPPET_MAX).collect();
            toasty::sql::statement("UPDATE messages SET snippet = ?1 WHERE mailbox = ?2 AND uid = ?3").bind(short).bind(mailbox).bind(*uid).exec(&mut tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
