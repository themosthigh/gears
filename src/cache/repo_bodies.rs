// DUMMY
//! Opened messages: the reader's rendered `Message`, kept as JSON text.

use super::convert::{message_from, payload_of};
use super::models::MessageRow;
use super::sql::{columns, int, message_row, text};
use super::store::Store;
use super::{BODY_MAX, now};
use crate::mail::Message;

/// Last-use stamp of a body nobody has opened yet: older than any real use,
/// so eviction drops prefetched bodies before the ones the user read.
const NEVER_USED: i64 = 0;

impl Store {
    /// Keeps an opened message. Bodies over [`BODY_MAX`] are not stored;
    /// returns whether it was.
    pub async fn save_message(&self, mailbox: &str, uid: u32, thrid: Option<i64>, m: &Message) -> anyhow::Result<bool> {
        self.put_body(mailbox, uid, thrid, m, now()).await
    }

    /// Keeps a message fetched ahead of time. It never outranks a body the
    /// user opened: an existing row keeps its (newer) last use.
    pub async fn save_prefetched(&self, mailbox: &str, uid: u32, thrid: Option<i64>, m: &Message) -> anyhow::Result<bool> {
        self.put_body(mailbox, uid, thrid, m, NEVER_USED).await
    }

    async fn put_body(&self, mailbox: &str, uid: u32, thrid: Option<i64>, m: &Message, used: i64) -> anyhow::Result<bool> {
        let payload = payload_of(m)?;
        if payload.len() > BODY_MAX {
            return Ok(false);
        }

        let _w = self.writer.lock().await;
        let q = toasty::sql::statement(
            "INSERT INTO opened (mailbox, uid, thrid, payload, size, fetched_at, last_access) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT(mailbox, uid) DO UPDATE SET thrid = excluded.thrid, \
             payload = excluded.payload, size = excluded.size, fetched_at = excluded.fetched_at, \
             last_access = MAX(opened.last_access, excluded.last_access)",
        )
        .bind(mailbox)
        .bind(uid);
        super::sql::bind_opt(q, thrid).bind(payload.clone()).bind(payload.len() as i64).bind(now()).bind(used).exec(&mut self.db()).await?;
        Ok(true)
    }

    /// A kept message, and marks it as used just now (for eviction order).
    pub async fn saved_message(&self, mailbox: &str, uid: u32) -> anyhow::Result<Option<Message>> {
        let rows = toasty::sql::query("SELECT payload FROM opened WHERE mailbox = ?1 AND uid = ?2")
            .bind(mailbox)
            .bind(uid)
            .exec(&mut self.db())
            .await?;
        let Some(first) = rows.first() else { return Ok(None) };

        self.touch_body(mailbox, uid).await?;
        Ok(Some(message_from(&text(&columns(first)[0]))?))
    }

    /// Any kept message of the conversation `thrid`, newest use first: the
    /// same conversation is reachable from every message id (INBOX and All
    /// Mail number the same message differently). Marks it as used.
    pub async fn saved_in_thread(&self, thrid: i64) -> anyhow::Result<Option<Message>> {
        let rows = toasty::sql::query("SELECT mailbox, uid, payload FROM opened WHERE thrid = ?1 ORDER BY last_access DESC, fetched_at DESC LIMIT 1")
            .bind(thrid)
            .exec(&mut self.db())
            .await?;
        let Some(first) = rows.first() else { return Ok(None) };

        let c = columns(first);
        self.touch_body(&text(&c[0]), int(&c[1]) as u32).await?;
        Ok(Some(message_from(&text(&c[2]))?))
    }

    async fn touch_body(&self, mailbox: &str, uid: u32) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        toasty::sql::statement("UPDATE opened SET last_access = ?1 WHERE mailbox = ?2 AND uid = ?3")
            .bind(now())
            .bind(mailbox)
            .bind(uid)
            .exec(&mut self.db())
            .await?;
        Ok(())
    }

    /// Whether a body is kept for this message or its conversation.
    pub async fn has_body(&self, mailbox: &str, uid: u32, thrid: Option<i64>) -> anyhow::Result<bool> {
        let mut rows = toasty::sql::query("SELECT 1 FROM opened WHERE mailbox = ?1 AND uid = ?2 LIMIT 1")
            .bind(mailbox)
            .bind(uid)
            .exec(&mut self.db())
            .await?;
        if rows.is_empty()
            && let Some(t) = thrid
        {
            rows = toasty::sql::query("SELECT 1 FROM opened WHERE thrid = ?1 LIMIT 1").bind(t).exec(&mut self.db()).await?;
        }
        Ok(!rows.is_empty())
    }

    /// Among the newest `count` rows of the window, those with no kept body
    /// (by id or conversation), newest first, with their conversation.
    pub async fn lacking_bodies(&self, mailbox: &str, floor: u32, count: usize) -> anyhow::Result<Vec<(u32, Option<i64>)>> {
        let rows = toasty::sql::query(
            "SELECT uid, thrid FROM (SELECT uid, thrid FROM messages WHERE mailbox = ?1 AND uid >= ?2 \
             ORDER BY uid DESC LIMIT ?3) m WHERE NOT EXISTS (SELECT 1 FROM opened o WHERE \
             (o.mailbox = ?1 AND o.uid = m.uid) OR (m.thrid IS NOT NULL AND o.thrid = m.thrid)) ORDER BY uid DESC",
        )
        .bind(mailbox)
        .bind(floor)
        .bind(count as i64)
        .exec(&mut self.db())
        .await?;
        Ok(rows
            .iter()
            .map(|r| {
                let c = columns(r);
                (int(&c[0]) as u32, (!matches!(c[1], toasty::stmt::Value::Null)).then(|| int(&c[1])))
            })
            .collect())
    }

    /// Kept messages.
    #[cfg(test)]
    pub async fn bodies_count(&self) -> anyhow::Result<u64> {
        let rows = toasty::sql::query("SELECT COUNT(*) FROM opened").exec(&mut self.db()).await?;
        Ok(rows.first().map_or(0, |r| int(&columns(r)[0]) as u64))
    }

    /// The summary row of a message, if the window holds it.
    pub async fn row(&self, mailbox: &str, uid: u32) -> anyhow::Result<Option<MessageRow>> {
        let rows = toasty::sql::query(
            "SELECT mailbox, uid, thrid, msgid, internal_ts, sender_name, sender_addr, subject, snippet, unread, starred \
             FROM messages WHERE mailbox = ?1 AND uid = ?2",
        )
        .bind(mailbox)
        .bind(uid)
        .exec(&mut self.db())
        .await?;
        Ok(rows.first().map(|r| message_row(columns(r))))
    }

    /// Bytes of kept messages.
    pub async fn bodies_size(&self) -> anyhow::Result<u64> {
        let rows = toasty::sql::query("SELECT COALESCE(SUM(size), 0) FROM opened").exec(&mut self.db()).await?;
        Ok(rows.first().map_or(0, |r| super::sql::int(&columns(r)[0]) as u64))
    }
}
