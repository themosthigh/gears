// DUMMY
//! Thread counts and participants worked out from what is cached, no server.
//!
//! A thread's size is exact when the membership index knows it; otherwise it
//! is the number of distinct messages cached for the thread (a lower bound),
//! and the row says so (`exact = false`).

use std::collections::{HashMap, HashSet};

use super::models::ThreadRow;
use super::repo_threads::upsert_threads;
use super::sql::{CHUNK, columns, int, text};
use super::store::Store;
use super::now;

/// One cached message of a thread, in the order the thread reads.
pub struct Sender {
    /// Gmail message id; the copies of a message under two labels share it.
    pub msgid: Option<i64>,
    pub key: (String, u32),
    pub name: String,
    pub addr: String,
}

/// First word of a display name, "me" for the account itself.
fn short_name(name: &str, addr: &str, me: &str) -> String {
    if addr.eq_ignore_ascii_case(me) {
        return "me".into();
    }
    name.split_whitespace().next().unwrap_or(name).to_string()
}

/// The thread row for `senders` (oldest first); `indexed` is the exact size.
pub fn local_thread(thrid: i64, senders: &[Sender], indexed: Option<u32>, me: &str, at: i64) -> ThreadRow {
    // One message under two labels counts once.
    let mut seen = HashSet::new();
    let distinct: Vec<&Sender> = senders.iter().filter(|s| seen.insert(s.msgid.map_or_else(|| format!("{}#{}", s.key.0, s.key.1), |m| m.to_string()))).collect();

    let count = indexed.unwrap_or(distinct.len() as u32).max(1);
    let mut names: Vec<String> = Vec::new();
    for s in &distinct {
        let n = short_name(&s.name, &s.addr, me);
        if !n.is_empty() && !names.contains(&n) {
            names.push(n);
        }
    }
    let participants = if count > 1 { names.join(", ") } else { String::new() };
    ThreadRow { thrid, count, participants, updated_at: at, exact: indexed.is_some() }
}

impl Store {
    /// Recomputes the thread rows of `thrids` from the cached messages and the
    /// membership index. Local SQL only.
    pub async fn refresh_threads(&self, thrids: &[i64], me: &str) -> anyhow::Result<usize> {
        let at = now();
        let mut done = 0;
        for chunk in thrids.chunks(CHUNK) {
            let sizes = self.thread_sizes(chunk).await?;
            let list: Vec<String> = chunk.iter().map(i64::to_string).collect();
            let sql = format!(
                "SELECT thrid, msgid, mailbox, uid, sender_name, sender_addr FROM messages WHERE thrid IN ({}) ORDER BY internal_ts, uid",
                list.join(",")
            );
            let mut by_thread: HashMap<i64, Vec<Sender>> = HashMap::new();
            for r in toasty::sql::query(sql).exec(&mut self.db()).await? {
                let c = columns(&r);
                let msgid = match &c[1] {
                    toasty::stmt::Value::Null => None,
                    v => Some(int(v)),
                };
                by_thread.entry(int(&c[0])).or_default().push(Sender {
                    msgid,
                    key: (text(&c[2]), int(&c[3]) as u32),
                    name: text(&c[4]),
                    addr: text(&c[5]),
                });
            }

            let rows: Vec<ThreadRow> = by_thread.iter().map(|(t, s)| local_thread(*t, s, sizes.get(t).copied(), me, at)).collect();
            let _w = self.writer.lock().await;
            upsert_threads(&mut self.db(), &rows).await?;
            done += rows.len();
        }
        Ok(done)
    }
}
