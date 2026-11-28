// DUMMY
//! Small helpers for the raw SQL of the repo layer.
//!
//! NOTE: Toasty 0.11 cannot upsert in bulk or update by filter with a value
//! list, so those paths use `toasty::sql` through the same driver and pool.
//! Every user-derived value is bound; the only text spliced into a statement
//! is lists of integers (`u32` UIDs) and placeholder numbers.

use toasty::schema::db;
use toasty::sql::Statement;
use toasty::stmt::Value;

/// Rows per statement: 500 rows x ~12 columns stays far under SQLite's
/// parameter limit and keeps each statement short (the driver is synchronous).
pub const CHUNK: usize = 500;

/// A database integer (SQLite hands back i64, booleans as 0 or 1).
pub fn int(v: &Value) -> i64 {
    match v {
        Value::I64(n) => *n,
        Value::I32(n) => i64::from(*n),
        Value::U32(n) => i64::from(*n),
        Value::Bool(b) => i64::from(*b),
        _ => 0,
    }
}

pub fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        _ => String::new(),
    }
}

/// The columns of one row of a raw query answer.
pub fn columns(row: &Value) -> &[Value] {
    match row {
        Value::Record(r) => r.fields.as_slice(),
        _ => &[],
    }
}

/// Binds an optional integer; NULL needs its type spelled out.
pub fn bind_opt(s: Statement, v: Option<i64>) -> Statement {
    match v {
        Some(n) => s.bind(n),
        None => s.bind_typed(Value::Null, db::Type::Integer(8)),
    }
}

/// `UPDATE ... WHERE uid IN (1,2,3)` list; integers only.
pub fn uid_list(uids: &[u32]) -> String {
    uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
}

/// `(?1,?2),(?3,?4)` for `rows` rows of `cols` parameters.
pub fn placeholders(rows: usize, cols: usize) -> String {
    (0..rows)
        .map(|r| {
            let cells: Vec<String> = (1..=cols).map(|c| format!("?{}", r * cols + c)).collect();
            format!("({})", cells.join(","))
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// A `messages` row from the columns of `SELECT *`-style queries, in model order.
pub fn message_row(c: &[Value]) -> super::models::MessageRow {
    let opt = |v: &Value| match v {
        Value::Null => None,
        other => Some(int(other)),
    };
    super::models::MessageRow {
        mailbox: text(&c[0]),
        uid: int(&c[1]) as u32,
        thrid: opt(&c[2]),
        msgid: opt(&c[3]),
        internal_ts: opt(&c[4]),
        sender_name: text(&c[5]),
        sender_addr: text(&c[6]),
        subject: text(&c[7]),
        snippet: text(&c[8]),
        unread: int(&c[9]) != 0,
        starred: int(&c[10]) != 0,
    }
}

/// Escapes `%`, `_` and `\` for a `LIKE ... ESCAPE '\'` pattern.
pub fn like_pattern(text: &str) -> String {
    let mut out = String::from("%");
    for c in text.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    out
}
