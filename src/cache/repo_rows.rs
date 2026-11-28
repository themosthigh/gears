// DUMMY
//! Message rows: chunked upserts, pages, flag updates and removal.

use toasty::Executor;

use super::models::{MailboxState, MessageRow, ThreadRow};
use super::repo_state::put_state;
use super::repo_threads::upsert_threads;
use super::sql::{CHUNK, bind_opt, columns, int, placeholders, uid_list};
use super::store::Store;

const COLUMNS: usize = 11;

async fn upsert_rows(ex: &mut dyn Executor, rows: &[MessageRow]) -> anyhow::Result<()> {
    for chunk in rows.chunks(CHUNK) {
        let sql = format!(
            "INSERT INTO messages (mailbox, uid, thrid, msgid, internal_ts, sender_name, sender_addr, subject, snippet, \
             unread, starred) VALUES {} ON CONFLICT(mailbox, uid) DO UPDATE SET thrid = excluded.thrid, \
             msgid = excluded.msgid, internal_ts = excluded.internal_ts, sender_name = excluded.sender_name, \
             sender_addr = excluded.sender_addr, subject = excluded.subject, snippet = excluded.snippet, \
             unread = excluded.unread, starred = excluded.starred",
            placeholders(chunk.len(), COLUMNS)
        );
        let mut q = toasty::sql::statement(sql);
        for r in chunk {
            q = q.bind(r.mailbox.clone()).bind(r.uid);
            q = bind_opt(q, r.thrid);
            q = bind_opt(q, r.msgid);
            q = bind_opt(q, r.internal_ts);
            q = q.bind(r.sender_name.clone()).bind(r.sender_addr.clone()).bind(r.subject.clone());
            q = q.bind(r.snippet.clone()).bind(r.unread).bind(r.starred);
        }
        q.exec(ex).await?;
    }
    Ok(())
}

impl Store {
    /// Writes a chunk of rows, their threads and the new state as ONE
    /// transaction, so an interrupted sync never leaves a window whose
    /// `floor_uid` claims rows that are not there.
    /// `trim_below` drops older rows in the same transaction (a gap in the UIDs).
    pub async fn commit_window(
        &self,
        rows: &[MessageRow],
        threads: &[ThreadRow],
        state: &MailboxState,
        trim_below: Option<u32>,
    ) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        let mut db = self.db();
        let mut tx = db.transaction().await?;

        upsert_rows(&mut tx, rows).await?;
        upsert_threads(&mut tx, threads).await?;
        put_state(&mut tx, state).await?;
        if let Some(u) = trim_below {
            for table in ["messages", "opened"] {
                let sql = format!("DELETE FROM {table} WHERE mailbox = ?1 AND uid < ?2");
                toasty::sql::statement(sql).bind(state.mailbox.clone()).bind(u).exec(&mut tx).await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }

    /// Rows matching `q`, newest first.
    pub async fn page(&self, mailbox: &str, q: &PageQuery) -> anyhow::Result<Vec<MessageRow>> {
        let f = MessageRow::fields();
        let mut cond = f.mailbox().eq(mailbox).and(f.uid().ge(q.floor));
        if let Some(b) = q.before {
            cond = cond.and(f.uid().lt(b));
        }
        if let Some(u) = q.unread {
            cond = cond.and(f.unread().eq(u));
        }
        if let Some(s) = q.starred {
            cond = cond.and(f.starred().eq(s));
        }
        if let Some(t) = q.since {
            cond = cond.and(f.internal_ts().ge(t));
        }
        let rows = MessageRow::filter(cond).order_by(f.uid().desc()).limit(q.limit).exec(&mut self.db()).await?;
        Ok(rows)
    }

    /// (uid, unread, starred) of the rows at or above `floor`.
    pub async fn flags_from(&self, mailbox: &str, floor: u32) -> anyhow::Result<Vec<(u32, bool, bool)>> {
        let rows = toasty::sql::query("SELECT uid, unread, starred FROM messages WHERE mailbox = ?1 AND uid >= ?2")
            .bind(mailbox)
            .bind(floor)
            .exec(&mut self.db())
            .await?;
        Ok(rows
            .iter()
            .map(|r| {
                let c = columns(r);
                (int(&c[0]) as u32, int(&c[1]) != 0, int(&c[2]) != 0)
            })
            .collect())
    }

    /// Rows at or above `floor`.
    pub async fn count_from(&self, mailbox: &str, floor: u32) -> anyhow::Result<u32> {
        let f = MessageRow::fields();
        let n = MessageRow::filter(f.mailbox().eq(mailbox).and(f.uid().ge(floor))).count().exec(&mut self.db()).await?;
        Ok(n as u32)
    }

    /// Every cached UID at or above `floor`.
    pub async fn uids_from(&self, mailbox: &str, floor: u32) -> anyhow::Result<Vec<u32>> {
        Ok(self.flags_from(mailbox, floor).await?.into_iter().map(|(u, _, _)| u).collect())
    }

    /// Sets the flags of the listed UIDs, in chunks.
    pub async fn set_flags(&self, mailbox: &str, uids: &[u32], column: Flag, value: bool) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        for chunk in uids.chunks(CHUNK) {
            let sql = format!("UPDATE messages SET {} = ?1 WHERE mailbox = ?2 AND uid IN ({})", column.name(), uid_list(chunk));
            toasty::sql::statement(sql).bind(value).bind(mailbox).exec(&mut self.db()).await?;
        }
        Ok(())
    }

    /// Removes rows (and any opened copy) the server no longer has.
    pub async fn remove_uids(&self, mailbox: &str, uids: &[u32]) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        let mut db = self.db();
        let mut tx = db.transaction().await?;

        for chunk in uids.chunks(CHUNK) {
            for table in ["messages", "opened"] {
                let sql = format!("DELETE FROM {table} WHERE mailbox = ?1 AND uid IN ({})", uid_list(chunk));
                toasty::sql::statement(sql).bind(mailbox).exec(&mut tx).await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }

    /// Drops everything below `uid` (the old window left behind by a gap).
    #[cfg(test)]
    pub async fn remove_below(&self, mailbox: &str, uid: u32) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        let mut db = self.db();
        for table in ["messages", "opened"] {
            toasty::sql::statement(format!("DELETE FROM {table} WHERE mailbox = ?1 AND uid < ?2"))
                .bind(mailbox)
                .bind(uid)
                .exec(&mut db)
                .await?;
        }
        Ok(())
    }
}

/// Which flag column to change.
#[derive(Clone, Copy, Debug)]
pub enum Flag {
    Unread,
    Starred,
}

impl Flag {
    fn name(self) -> &'static str {
        match self {
            Flag::Unread => "unread",
            Flag::Starred => "starred",
        }
    }
}

/// What a page of the window is asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageQuery {
    /// Only rows at or above this UID: the window floor.
    pub floor: u32,
    /// Only rows below this UID (the cursor of the previous page).
    pub before: Option<u32>,
    pub unread: Option<bool>,
    pub starred: Option<bool>,
    /// Only messages received at or after this unix time.
    pub since: Option<i64>,
    pub limit: usize,
}
