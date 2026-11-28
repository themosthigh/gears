// DUMMY
//! Guards for the read-only promise from the cache's side: it never reaches
//! a mail server, and nothing outside it deletes rows.

use std::fs;
use std::path::{Path, PathBuf};

use fake::Fake;
use fake::faker::internet::en::SafeEmail;

use super::fake_remote::{FakeRemote, INBOX, account};
use super::{CacheHub, CachedSource};
use crate::mail::{BulkAction, MailSource};

/// IMAP / SMTP vocabulary and the transport crates. SQL words (SELECT,
/// DELETE, CREATE) are not here: the cache is SQL.
const FORBIDDEN: [&str; 17] = [
    "mail::imap", "async_imap", "ReadOnlySession", "async_native_tls", "EXAMINE", "EXPUNGE", "APPEND", "STORE",
    "COPY", "MOVE", "RENAME", "SUBSCRIBE", "AUTHENTICATE", "XOAUTH2", "PEEK", "SMTP", "run_command",
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).expect("readable dir").flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Code without comments and without `#[cfg(test)]` modules.
fn code(src: &str) -> String {
    let mut out = String::new();
    for line in src.lines() {
        if line.trim() == "#[cfg(test)]" {
            break;
        }
        let cut = line.match_indices("//").find(|(k, _)| *k == 0 || line[..*k].ends_with(char::is_whitespace));
        out.push_str(cut.map_or(line, |(k, _)| &line[..k]));
        out.push('\n');
    }
    out
}

fn sources(sub: &str) -> Vec<(String, String)> {
    let mut files = Vec::new();
    rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join(sub), &mut files);
    files
        .into_iter()
        .map(|p| (p.display().to_string(), fs::read_to_string(&p).expect("readable")))
        .collect()
}

/// Forbidden words and paths in `body`.
fn imap_words(body: &str) -> Vec<String> {
    let mut found: Vec<String> = body
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| FORBIDDEN.contains(w))
        .map(str::to_string)
        .collect();
    if body.contains("mail::imap") {
        found.push("mail::imap".into());
    }
    found
}

#[test]
fn the_scan_catches_what_it_should() {
    assert!(!imap_words("use crate::mail::imap::ImapSource;").is_empty());
    assert!(!imap_words("let c = \"EXAMINE x\";").is_empty());
    assert!(!imap_words("session.run_command(c)").is_empty());

    // Comments, SQL and look-alike names are fine.
    assert!(imap_words(&code("// EXAMINE is explained here\nlet moved = 1;")).is_empty());
    assert!(imap_words("let store = Store::open(); DELETE FROM messages").is_empty());
}

#[test]
fn cache_has_no_imap_access() {
    let files = sources("src/cache");
    assert!(files.len() > 20, "the scan found too few files");

    let mut found = Vec::new();
    for (name, src) in files.iter().filter(|(n, _)| !n.ends_with("_tests.rs")) {
        found.extend(imap_words(&code(src)).into_iter().map(|w| format!("{name}: {w}")));
    }
    assert!(found.is_empty(), "the cache touches the mail transport: {found:#?}");
}

#[test]
fn rows_are_only_ever_deleted_inside_the_cache() {
    let mut found = Vec::new();
    for (name, src) in sources("src").into_iter().filter(|(n, _)| !n.contains("src/cache/") && !n.ends_with("_tests.rs")) {
        let body = code(&src);
        if body.contains("DELETE FROM") || body.contains("toasty::") {
            found.push(name);
        }
    }
    assert!(found.is_empty(), "database access outside the cache: {found:?}");
}

#[tokio::test]
async fn a_refused_write_leaves_the_database_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let hub = std::sync::Arc::new(CacheHub::new(dir.path().join("cache")));
    let remote = FakeRemote::new();
    remote.add(INBOX, 5);
    let source = CachedSource::new(remote.clone(), remote.clone(), hub.clone());
    let acct = account();
    let _: String = SafeEmail().fake();

    let req = crate::mail::PageRequest { cursor: None, limit: 10, refresh: true };
    source.messages(&acct, "inbox", req, Default::default()).await.unwrap();
    let store = hub.store(&acct).await.unwrap();
    let before = (store.flags_from(INBOX, 1).await.unwrap(), store.state(INBOX).await.unwrap().unwrap().synced_at);

    let err = source.apply(&acct, &[format!("{INBOX}#1")], &BulkAction::DeleteForever).await.unwrap_err();
    assert!(crate::mail::MailError::is_read_only(&err));

    let after = (store.flags_from(INBOX, 1).await.unwrap(), store.state(INBOX).await.unwrap().unwrap().synced_at);
    assert_eq!(before, after);
}
