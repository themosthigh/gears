// DUMMY
//! What the fake server charges for each operation, so tests can compare how
//! many IMAP commands, expensive server-side searches and bytes a sync costs,
//! and how long they would take with a given latency. Nothing here sleeps:
//! the time is summed up (`sim_ms`), which keeps the tests fast.

use super::fake_remote::FakeRemote;

/// Simulated latency of a real server, in milliseconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Latency {
    /// Added once per command.
    pub per_command: u64,
    /// Added per server-side search over the mailbox (`X-GM-THRID`, `SEARCH ALL`).
    pub per_search: u64,
    /// Added per message summary sent (headers and snippet are read from storage).
    pub per_row: u64,
}

/// Running totals since the fake was created.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    /// IMAP commands sent (a pipelined batch counts each command).
    pub commands: usize,
    /// Round trips (a pipelined batch counts once).
    pub trips: usize,
    /// Expensive searches: one per thread looked up, one per `SEARCH ALL`.
    pub searches: usize,
    /// `UID SEARCH X-GM-THRID` among them.
    pub thread_searches: usize,
    /// Message summaries and index entries sent.
    pub rows: usize,
    /// Rough size of the answers, in bytes.
    pub bytes: usize,
    pub sim_ms: u64,
}

/// Approximate wire size of one summary (envelope, headers, 400 byte snippet).
pub const SUMMARY_BYTES: usize = 1_200;
/// ...of one summary without the snippet.
pub const LITE_BYTES: usize = 800;
/// ...of one `UID n (X-GM-THRID n)` index entry.
pub const INDEX_BYTES: usize = 48;

impl Cost {
    /// Adds one operation's charges.
    pub fn charge(&mut self, l: Latency, commands: usize, searches: usize, rows: usize, bytes: usize) {
        self.commands += commands;
        self.trips += 1;
        self.searches += searches;
        self.rows += rows;
        self.bytes += bytes;
        self.sim_ms += l.per_command * commands as u64 + l.per_search * searches as u64 + l.per_row * rows as u64;
    }

    /// The difference to an earlier reading.
    pub fn since(self, before: Cost) -> Cost {
        Cost {
            commands: self.commands - before.commands,
            trips: self.trips - before.trips,
            searches: self.searches - before.searches,
            thread_searches: self.thread_searches - before.thread_searches,
            rows: self.rows - before.rows,
            bytes: self.bytes - before.bytes,
            sim_ms: self.sim_ms - before.sim_ms,
        }
    }
}

impl FakeRemote {
    /// Simulated latency of every later operation.
    pub fn set_latency(&self, l: Latency) {
        self.with(|i| i.latency = l);
    }

    /// Totals charged so far.
    pub fn cost(&self) -> Cost {
        self.with(|i| i.cost)
    }

    /// Charges one operation (see `fake_cost`).
    pub(super) fn charge(&self, commands: usize, searches: usize, rows: usize, bytes: usize) {
        self.with(|i| {
            let l = i.latency;
            i.cost.charge(l, commands, searches, rows, bytes);
        });
    }

    /// Delivers `n` unread messages in conversations of `per` messages each
    /// (Gmail ids are shared by the copies under every label); returns their UIDs.
    pub fn add_threaded(&self, mailbox: &str, n: usize, per: usize) -> Vec<u32> {
        let uids = self.add(mailbox, n);
        self.with(|i| {
            let b = i.boxes.get_mut(mailbox).expect("known mailbox");
            for u in &uids {
                let r = b.rows.get_mut(u).expect("just added");
                r.thrid = Some(u64::from(*u) / per.max(1) as u64 + 1_000);
                r.msgid = Some(u64::from(*u) + 9_000);
            }
        });
        uids
    }
}
