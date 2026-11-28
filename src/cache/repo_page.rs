//! The page query behind the message list: one row per conversation.

use super::models::MessageRow;
use super::repo_rows::PageQuery;
use super::sql::{columns, message_row};
use super::store::Store;

/// The filters of `q` as SQL on the rows aliased `a`. Every value is a
/// number or a bool of ours, so inlining them cannot inject anything.
// NOTE: `before` is left out on purpose; it only limits which rows are shown,
// never which rows count as the newest of their conversation.
fn conditions(q: &PageQuery, a: &str) -> String {
    let mut out = String::new();
    if let Some(u) = q.unread {
        out.push_str(&format!(" AND {a}.unread = {}", u as i32));
    }
    if let Some(s) = q.starred {
        out.push_str(&format!(" AND {a}.starred = {}", s as i32));
    }
    if let Some(t) = q.since {
        out.push_str(&format!(" AND {a}.internal_ts >= {t}"));
    }
    out
}

impl Store {
    /// Rows matching `q`, newest first, keeping only the newest matching row
    /// of each Gmail conversation (replies fold into their thread, as in the
    /// reader). Rows without a thread id always stand alone.
    pub async fn page(&self, mailbox: &str, q: &PageQuery) -> anyhow::Result<Vec<MessageRow>> {
        let sql = format!(
            "SELECT m.mailbox, m.uid, m.thrid, m.msgid, m.internal_ts, m.sender_name, m.sender_addr, \
             m.subject, m.snippet, m.unread, m.starred FROM messages m \
             WHERE m.mailbox = ?1 AND m.uid >= ?2 AND m.uid < ?3{} \
             AND (m.thrid IS NULL OR NOT EXISTS (SELECT 1 FROM messages n WHERE n.mailbox = m.mailbox \
                  AND n.thrid = m.thrid AND n.uid > m.uid{})) \
             ORDER BY m.uid DESC LIMIT ?4",
            conditions(q, "m"),
            conditions(q, "n"),
        );
        let rows = toasty::sql::query(&sql)
            .bind(mailbox)
            .bind(q.floor)
            .bind(q.before.unwrap_or(u32::MAX))
            .bind(q.limit as i64)
            .exec(&mut self.db())
            .await?;
        Ok(rows.iter().map(|r| message_row(columns(r))).collect())
    }
}
