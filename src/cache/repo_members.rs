// DUMMY
//! The membership index: rows of `members` and the coverage record.

use std::collections::HashMap;

use toasty::Executor;

use super::models::MemberIndex;
use super::sql::{CHUNK, columns, int, placeholders, uid_list};
use super::store::Store;

async fn put_index(ex: &mut dyn Executor, i: &MemberIndex) -> anyhow::Result<()> {
    toasty::sql::statement(
        "INSERT INTO member_index (mailbox, uid_validity, floor, next, reconciled_at) VALUES (?1, ?2, ?3, ?4, ?5) \
         ON CONFLICT(mailbox) DO UPDATE SET uid_validity = excluded.uid_validity, floor = excluded.floor, \
         next = excluded.next, reconciled_at = excluded.reconciled_at",
    )
    .bind(i.mailbox.clone())
    .bind(i.uid_validity)
    .bind(i.floor)
    .bind(i.next)
    .bind(i.reconciled_at)
    .exec(ex)
    .await?;
    Ok(())
}

impl Store {
    pub async fn member_index(&self, mailbox: &str) -> anyhow::Result<Option<MemberIndex>> {
        let found = MemberIndex::filter(MemberIndex::fields().mailbox().eq(mailbox)).exec(&mut self.db()).await?;
        Ok(found.into_iter().next())
    }

    /// Writes a slice of the index and the coverage it justifies as one
    /// transaction, so a sync that dies leaves a coverage that is true.
    pub async fn commit_members(&self, entries: &[(u32, i64)], index: &MemberIndex) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        let mut db = self.db();
        let mut tx = db.transaction().await?;

        for chunk in entries.chunks(CHUNK) {
            let sql = format!(
                "INSERT INTO members (mailbox, uid, thrid) VALUES {} ON CONFLICT(mailbox, uid) DO UPDATE SET thrid = excluded.thrid",
                placeholders(chunk.len(), 3)
            );
            let mut q = toasty::sql::statement(sql);
            for (uid, thrid) in chunk {
                q = q.bind(index.mailbox.clone()).bind(*uid).bind(*thrid);
            }
            q.exec(&mut tx).await?;
        }
        put_index(&mut tx, index).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Replaces the coverage record (and nothing else).
    pub async fn save_member_index(&self, index: &MemberIndex) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        put_index(&mut self.db(), index).await
    }

    /// Forgets the whole index of a mailbox (its UIDs were renumbered).
    pub async fn purge_members(&self, mailbox: &str) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        let mut db = self.db();
        let mut tx = db.transaction().await?;
        for table in ["members", "member_index"] {
            toasty::sql::statement(format!("DELETE FROM {table} WHERE mailbox = ?1")).bind(mailbox).exec(&mut tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Every indexed UID of the mailbox.
    pub async fn member_uids(&self, mailbox: &str) -> anyhow::Result<Vec<u32>> {
        let rows = toasty::sql::query("SELECT uid FROM members WHERE mailbox = ?1").bind(mailbox).exec(&mut self.db()).await?;
        Ok(rows.iter().map(|r| int(&columns(r)[0]) as u32).collect())
    }

    /// Drops index entries the server no longer has.
    pub async fn remove_members(&self, mailbox: &str, uids: &[u32]) -> anyhow::Result<()> {
        let _w = self.writer.lock().await;
        for chunk in uids.chunks(CHUNK) {
            let sql = format!("DELETE FROM members WHERE mailbox = ?1 AND uid IN ({})", uid_list(chunk));
            toasty::sql::statement(sql).bind(mailbox).exec(&mut self.db()).await?;
        }
        Ok(())
    }

    /// Messages indexed per thread, for the threads among `thrids` the index knows.
    pub async fn thread_sizes(&self, thrids: &[i64]) -> anyhow::Result<HashMap<i64, u32>> {
        let mut out = HashMap::new();
        for chunk in thrids.chunks(CHUNK) {
            let list: Vec<String> = chunk.iter().map(i64::to_string).collect();
            let sql = format!("SELECT thrid, count(*) FROM members WHERE thrid IN ({}) GROUP BY thrid", list.join(","));
            for r in toasty::sql::query(sql).exec(&mut self.db()).await? {
                let c = columns(&r);
                out.insert(int(&c[0]), int(&c[1]) as u32);
            }
        }
        Ok(out)
    }

    /// Threads of the cached messages among `thrids` (or all of them when `None`).
    pub async fn cached_thrids(&self, among: Option<&[i64]>) -> anyhow::Result<Vec<i64>> {
        let sql = match among {
            Some(t) => {
                let list: Vec<String> = t.iter().map(i64::to_string).collect();
                format!("SELECT DISTINCT thrid FROM messages WHERE thrid IN ({})", list.join(","))
            }
            None => "SELECT DISTINCT thrid FROM messages WHERE thrid IS NOT NULL".to_string(),
        };
        let rows = toasty::sql::query(sql).exec(&mut self.db()).await?;
        Ok(rows.iter().map(|r| int(&columns(r)[0])).collect())
    }
}
