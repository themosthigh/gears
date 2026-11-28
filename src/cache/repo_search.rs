// DUMMY
//! Local text search over the window (the fallback while the server is away
//! and the provisional answer while it is asked).

use super::models::MessageRow;
use super::sql::{columns, like_pattern, message_row};
use super::store::Store;

impl Store {
    /// Rows at or above `floor` and below `before` whose sender, subject or
    /// snippet contain `text`, newest first.
    // NOTE: SQLite's LIKE only folds ASCII case; other scripts match exactly.
    pub async fn search_window(
        &self,
        mailbox: &str,
        floor: u32,
        before: Option<u32>,
        text: &str,
        limit: usize,
    ) -> anyhow::Result<Vec<MessageRow>> {
        let rows = toasty::sql::query(
            "SELECT mailbox, uid, thrid, msgid, internal_ts, sender_name, sender_addr, subject, snippet, unread, starred \
             FROM messages WHERE mailbox = ?1 AND uid >= ?2 AND uid < ?3 \
             AND (subject LIKE ?4 ESCAPE '\\' OR sender_name LIKE ?4 ESCAPE '\\' OR sender_addr LIKE ?4 ESCAPE '\\' \
                  OR snippet LIKE ?4 ESCAPE '\\') ORDER BY uid DESC LIMIT ?5",
        )
        .bind(mailbox)
        .bind(floor)
        .bind(before.unwrap_or(u32::MAX))
        .bind(like_pattern(text.trim()))
        .bind(limit as i64)
        .exec(&mut self.db())
        .await?;
        Ok(rows.iter().map(|r| message_row(columns(r))).collect())
    }
}
