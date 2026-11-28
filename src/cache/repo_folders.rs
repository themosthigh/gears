// DUMMY
//! The sidebar: folder rows and their unread counts.

use std::collections::HashMap;

use super::models::FolderRow;
use super::sql::columns;
use super::store::Store;

impl Store {
    /// Replaces the whole folder list (a label may have been removed).
    pub async fn save_folders(&self, rows: &[FolderRow]) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        let mut db = self.db();
        let mut tx = db.transaction().await?;

        toasty::sql::statement("DELETE FROM folders").exec(&mut tx).await?;
        for r in rows {
            toasty::sql::statement(
                "INSERT INTO folders (id, name, icon, mailbox, position, unread) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(r.id.clone())
            .bind(r.name.clone())
            .bind(r.icon.clone())
            .bind(r.mailbox.clone())
            .bind(r.position)
            .bind(r.unread)
            .exec(&mut tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Folders in sidebar order; empty when never listed.
    pub async fn folders(&self) -> anyhow::Result<Vec<FolderRow>> {
        let rows = FolderRow::all().order_by(FolderRow::fields().position().asc()).exec(&mut self.db()).await?;
        Ok(rows)
    }

    /// Sets the unread badge of the listed folder ids.
    pub async fn save_counts(&self, counts: &HashMap<String, u32>) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        let mut db = self.db();
        let mut tx = db.transaction().await?;
        for (id, n) in counts {
            toasty::sql::statement("UPDATE folders SET unread = ?1 WHERE id = ?2").bind(*n).bind(id.clone()).exec(&mut tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Sets the badge of every sidebar entry that shows `mailbox` (Today and
    /// Starred keep an empty mailbox, so they are left alone).
    pub async fn set_folder_unread(&self, mailbox: &str, unread: u32) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        toasty::sql::statement("UPDATE folders SET unread = ?1 WHERE mailbox = ?2")
            .bind(unread)
            .bind(mailbox)
            .exec(&mut self.db())
            .await?;
        Ok(())
    }

    /// The raw mailbox behind a sidebar id.
    pub async fn mailbox_of(&self, id: &str) -> anyhow::Result<Option<String>> {
        let rows = toasty::sql::query("SELECT mailbox FROM folders WHERE id = ?1").bind(id).exec(&mut self.db()).await?;
        Ok(rows.first().map(|r| super::sql::text(&columns(r)[0])))
    }
}
