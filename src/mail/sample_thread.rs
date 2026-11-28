// DUMMY
//! Sample conversations, generated with faker like the rest of the sample mail.

use fake::rand::rngs::StdRng;
use fake::rand::{RngExt, SeedableRng};

use super::calendar;
use super::sample_gen::{generate_sample_body, seed};
use super::sample_rich::generate_sample_rich;
use super::ThreadMessage;
use crate::auth::Account;

/// Short names of everyone in a thread, oldest first: "Ana, me".
pub fn participants(thread: &[ThreadMessage]) -> String {
    let mut names: Vec<String> = Vec::new();
    for m in thread {
        let name = if m.is_me { "me" } else { m.from.split_whitespace().next().unwrap_or(&m.from) };
        if !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    }
    names.join(", ")
}

/// A conversation of 1 to 8 messages, oldest first.
///
/// NOTE: seeded from the account and the message id only, so it never
/// depends on how much randomness the listing consumed; the list row and the
/// reader therefore always agree. `other` is the counterpart (sender, or the
/// recipient for sent mail); `age` is the newest message's age in days.
pub fn generate_sample_thread(
    acct: &Account,
    id: usize,
    other: &(String, String),
    age: i64,
    last_time: &str,
    mine_only: bool,
) -> Vec<ThreadMessage> {
    let mut rng = StdRng::seed_from_u64(seed(acct) ^ (id as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let today = calendar::today();
    let n = if rng.random_bool(0.5) { 1 } else { rng.random_range(2..=8usize) };

    // Days before the newest message, per message.
    let mut back = vec![0i64; n];
    for k in (0..n - 1).rev() {
        back[k] = back[k + 1] + rng.random_range(0..3);
    }

    let mut out = Vec::new();
    for (k, days_back) in back.iter().enumerate() {
        // The newest message is the counterpart's; replies alternate backwards.
        let me = mine_only || (n - 1 - k) % 2 == 1;
        let time = if k == n - 1 {
            last_time.to_string()
        } else {
            format!("{:02}:{:02}", rng.random_range(0..24), rng.random_range(0..60))
        };
        let (from, from_addr, to) = if me {
            ("Me".to_string(), acct.email.clone(), other.1.clone())
        } else {
            (other.0.clone(), other.1.clone(), acct.email.clone())
        };

        let body = generate_sample_body(&mut rng);
        // NOTE: its own seed, so HTML and files never shift what the draws above produce.
        let rich = generate_sample_rich(seed(acct) ^ ((id as u64) << 8 | k as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93), &body);
        out.push(ThreadMessage {
            id: format!("{id}.{k}"),
            from,
            from_addr,
            to,
            date: format!("{}, {time}", calendar::heading(today - age - days_back)),
            body,
            html: rich.html,
            attachments: rich.attachments,
            is_me: me,
            ..Default::default()
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::sample_gen::generate_sample_messages;

    fn acct(email: &str) -> Account {
        Account { email: email.into(), name: None }
    }

    #[test]
    fn threads_are_stable_and_bounded() {
        let a = acct("you@gmail.com");
        let (x, y) = (generate_sample_messages(&a), generate_sample_messages(&a));
        assert_eq!(x.len(), y.len());

        for (g, h) in x.iter().zip(&y) {
            assert_eq!(g.message, h.message);
            let t = &g.message.thread;
            assert!((1..=8).contains(&t.len()));
            assert_eq!(g.message.summary.thread_count, t.len());
            assert_eq!(g.message.body, t.last().unwrap().body);
        }
        assert!(x.iter().any(|g| g.message.thread.len() > 4));

        let b = generate_sample_messages(&acct("work@acme.corp"));
        assert_ne!(x[0].message.thread[0].body, b[0].message.thread[0].body);
    }

    #[test]
    fn participants_are_unique_first_names() {
        let m = |from: &str, me| ThreadMessage {
            id: String::new(),
            from: from.into(),
            from_addr: String::new(),
            to: String::new(),
            date: String::new(),
            body: String::new(),
            is_me: me,
            ..Default::default()
        };
        let t = [m("Ana Silva", false), m("Me", true), m("Ana Silva", false)];
        assert_eq!(participants(&t), "Ana, me");
    }
}
