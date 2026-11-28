// DUMMY
//! Conversation rows.

use std::collections::HashMap;

use toasty::Executor;

use super::models::ThreadRow;
use super::sql::{CHUNK, columns, int, placeholders, text};
use super::store::Store;

pub(super) async fn upsert_threads(ex: &mut dyn Executor, threads: &[ThreadRow]) -> anyhow::Result<()> {
    for chunk in threads.chunks(CHUNK) {
        let sql = format!(
            "INSERT INTO threads (thrid, count, participants, updated_at, exact) VALUES {} \
             ON CONFLICT(thrid) DO UPDATE SET count = excluded.count, participants = excluded.participants, \
             updated_at = excluded.updated_at, exact = excluded.exact",
            placeholders(chunk.len(), 5)
        );
        let mut q = toasty::sql::statement(sql);
        for t in chunk {
            q = q.bind(t.thrid).bind(t.count).bind(t.participants.clone()).bind(t.updated_at).bind(t.exact);
        }
        q.exec(ex).await?;
    }
    Ok(())
}

impl Store {
    /// The thread rows among `thrids`, keyed by id.
    pub async fn threads(&self, thrids: &[i64]) -> anyhow::Result<HashMap<i64, ThreadRow>> {
        let mut out = HashMap::new();
        for chunk in thrids.chunks(CHUNK) {
            let list: Vec<String> = chunk.iter().map(i64::to_string).collect();
            let sql = format!("SELECT thrid, count, participants, updated_at, exact FROM threads WHERE thrid IN ({})", list.join(","));
            for r in toasty::sql::query(sql).exec(&mut self.db()).await? {
                let c = columns(&r);
                let row = ThreadRow { thrid: int(&c[0]), count: int(&c[1]) as u32, participants: text(&c[2]), updated_at: int(&c[3]), exact: int(&c[4]) != 0 };
                out.insert(row.thrid, row);
            }
        }
        Ok(out)
    }
}
